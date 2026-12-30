#!/bin/bash
# SessionStart hook for a Claude Code cloud session: turn a fresh container into
# the contributor machine docs/reference/harness.md describes, so `mise run check`,
# `openspec`, `bd`, `cog`, `kind` and `kubectl` work from the first command.
#
# Runs only in the cloud (CLAUDE_CODE_REMOTE=true); a laptop keeps its own setup.
# Idempotent: every step is skipped or a no-op when already done.
#
#   1. mise, pinned, from its GitHub release, checked against its sha256.
#   2. The tools mise.toml pins, installed from mise.lock (`locked = true`):
#      every download is a recorded URL with its checksum, so nothing asks
#      api.github.com, which the sandbox answers for this repository only.
#   3. The beads database, once the repository has one (.beads/, from Stage D):
#      `bd bootstrap` builds it from the committed export, never `bd init`,
#      which rewrites the instruction files.
#   4. A probe of the hosts the work depends on, handed to the session as
#      context, so a blocked host is known before a task needs it.
#   5. The Docker daemon, when the image ships one. Never fatal. Then the kind
#      cluster, only if the environment sets TARGET_KIND=up (scripts/kind.sh up).
set -euo pipefail

if [ "${CLAUDE_CODE_REMOTE:-}" != "true" ]; then
  exit 0
fi

# Stdout is the hook's answer to Claude Code and carries one JSON object; every
# step below writes to stderr, which is the hook's log.
exec 3>&1 1>&2

MISE_VERSION="2026.12.10"
# From the release's SHASUMS256.txt. A bump changes the version and both sums.
MISE_SHA256_X64="05e5e54d05d5babc491f7eae3173a55d73a17101c0391d0d9102b09578db1119"
MISE_SHA256_ARM64="a80d4acd501f0e48daee4d6575d77fbcc73148d6fbef2f95d2c4777e3f13cc57"

root="${CLAUDE_PROJECT_DIR:-$(cd "$(dirname "$0")/../.." && pwd)}"
cd "$root"

log() { printf '[session-start] %s\n' "$*" >&2; }

export MISE_YES=1 # never prompt (trust, install)
export PATH="$HOME/.local/bin:$HOME/.local/share/mise/shims:$PATH"

# Every later shell of the session sees the same environment. The single quotes
# are deliberate: $HOME and $PATH expand when the session sources the file.
# shellcheck disable=SC2016
if [ -n "${CLAUDE_ENV_FILE:-}" ]; then
  {
    echo 'export MISE_YES=1'
    echo 'export PATH="$HOME/.local/bin:$HOME/.local/share/mise/shims:$PATH"'
  } >>"$CLAUDE_ENV_FILE"
fi

# 1. mise, pinned and verified. A newer one is kept: min_version is a floor.
have="$(mise --version 2>/dev/null | cut -d' ' -f1 || true)"
if [ -z "$have" ] || [ "$(printf '%s\n%s\n' "$MISE_VERSION" "$have" | sort -V | head -1)" != "$MISE_VERSION" ]; then
  case "$(uname -m)" in
    x86_64) arch=x64 sum="$MISE_SHA256_X64" ;;
    aarch64 | arm64) arch=arm64 sum="$MISE_SHA256_ARM64" ;;
    *) log "no pinned mise for $(uname -m)"; exit 1 ;;
  esac
  log "installing mise $MISE_VERSION ($arch)"
  tmp=$(mktemp -d)
  curl -fsSL --retry 3 -o "$tmp/mise.tar.gz" \
    "https://github.com/jdx/mise/releases/download/v${MISE_VERSION}/mise-v${MISE_VERSION}-linux-${arch}.tar.gz"
  echo "$sum  $tmp/mise.tar.gz" | sha256sum --check --status \
    || { log "mise $MISE_VERSION: checksum mismatch, refusing to install"; exit 1; }
  tar -xzf "$tmp/mise.tar.gz" -C "$tmp"
  mkdir -p "$HOME/.local/bin"
  install -m 0755 "$tmp/mise/bin/mise" "$HOME/.local/bin/mise"
  rm -rf "$tmp"
fi
mise trust --quiet mise.toml
log "$(mise --version | head -1)"

# 2. The pinned tools, from mise.lock.
mise install
mise reshim
log "node $(node --version), openspec $(openspec --version), $(bd version 2>/dev/null | head -1), $(cog --version), $(rustc --version 2>/dev/null || echo 'no rustc')"

# 3. The beads database, when the repository has one.
prime=""
if [ -f .beads/config.yaml ]; then
  chmod 700 .beads
  git config beads.role >/dev/null 2>&1 || git config beads.role maintainer
  bd bootstrap --non-interactive 2>&1 | grep -v -e '^$' -e 'permissions 0755' | sed 's/^/[bd bootstrap] /' || true
  if [ -f .beads/issues.jsonl ]; then
    # BD_GIT_HOOK=1: no export back over the file the import is reading.
    BD_GIT_HOOK=1 bd import .beads/issues.jsonl 2>&1 | grep -v -e '^$' -e 'permissions 0755' | sed 's/^/[bd import] /' || true
  fi
  bd hooks install --beads >/dev/null 2>&1 || log "bd hooks install failed; git hooks are not active"
  prime="$(bd prime 2>/dev/null || true)"
fi

# 4. The network. The environment's egress policy decides which hosts answer.
blocked=""
for h in github.com static.rust-lang.org index.crates.io static.crates.io nodejs.org registry.npmjs.org repo.yarnpkg.com dl.k8s.io; do
  code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 6 "https://$h/" 2>/dev/null || true)
  case "$code" in 000 | "") blocked="$blocked $h" ;; esac
done
if [ -n "$blocked" ]; then
  network="blocked by the egress policy:$blocked. Rust needs static.rust-lang.org, index.crates.io and static.crates.io; the pinned tools github.com, nodejs.org, registry.npmjs.org, repo.yarnpkg.com and dl.k8s.io; the environment's allowed domains are the fix (docs/reference/harness.md)."
else
  network="every host the work depends on answers (GitHub releases, crates.io, npm)."
fi
log "network: $network"

# 5. The Docker daemon. It must trust the session's proxy CA to pull images.
if ! command -v dockerd >/dev/null 2>&1; then
  docker="not installed in this image."
else
  if ! docker info >/dev/null 2>&1; then
    log "starting dockerd (log: /tmp/dockerd.log)"
    ca=/root/.ccr/ca-bundle.crt
    if [ -f "$ca" ]; then export SSL_CERT_FILE="$ca"; fi
    # setsid and closed fds: the daemon must outlive the hook, and must not
    # hold the hook's stdout open.
    setsid nohup dockerd >/tmp/dockerd.log 2>&1 3>&- </dev/null &
    for _ in $(seq 30); do
      if docker info >/dev/null 2>&1; then break; fi
      sleep 1
    done
  fi
  if docker info >/dev/null 2>&1; then
    docker="the daemon is running. A process inside a container has no outbound network unless it is given the session proxy and CA (/root/.ccr/README.md); limits and kind: docs/reference/harness.md."
  else
    docker="dockerd did not start; see /tmp/dockerd.log."
  fi
fi
log "docker: $docker"

kind=""
if [ "${TARGET_KIND:-}" = up ]; then
  if out="$(timeout 600 scripts/kind.sh up 2>&1)"; then
    kind=" kind: the cluster target is ready (kubectl context kind-target); a pod's image must be loaded first (scripts/kind.sh load IMAGE)."
  else
    kind=" kind: scripts/kind.sh up failed: $(printf '%s' "$out" | tail -3 | tr '\n' ' ')"
  fi
  log "$kind"
fi

log "done"

context="[session-start] mise and every tool mise.toml pins (node, yarn, openspec, bd, cog, shellcheck, kind, kubectl, jq) are on PATH through mise's shims. network: $network docker: $docker$kind

$prime"
printf '{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":%s}}\n' \
  "$(printf '%s' "$context" | python3 -I -c 'import json,sys; print(json.dumps(sys.stdin.read()))')" >&3
