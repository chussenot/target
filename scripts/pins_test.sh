#!/usr/bin/env bash
# Pins written in several files, which nothing else keeps in step: the mise
# version (mise.toml, the session hook, every workflow), the Rust toolchain
# (rust-toolchain.toml, docs/reference/status.md, the build image of the Dockerfile) and Backstage (backstage/backstage.json,
# docs/reference/status.md), once backstage/ exists. Fails when the copies disagree.
set -euo pipefail
cd "$(dirname "$0")/.."

# same WHAT PATTERN FILE...: the first match of PATTERN is the same in every FILE.
same() {
  local what="$1" pattern="$2" want="" got file
  shift 2
  for file in "$@"; do
    got="$(grep -oE -m1 "$pattern" "$file" | grep -oE '[0-9]+(\.[0-9]+)+' || true)"
    [ -n "$got" ] || { echo "pins_test: no $what in $file" >&2; exit 1; }
    want="${want:-$got}"
    [ "$got" = "$want" ] || { echo "pins_test: $what is $got in $file and $want in $1" >&2; exit 1; }
  done
}
mapfile -t with_mise < <(grep -l 'jdx/mise-action' .github/workflows/*.yml)
same "mise version" '(min_version|MISE_VERSION)[:= ]+"[0-9.]+"' \
  mise.toml .claude/hooks/session-start.sh "${with_mise[@]}"
same "Rust toolchain" '(channel = "|rustc / cargo \| |^FROM rust:)[0-9.]+' rust-toolchain.toml docs/reference/status.md Dockerfile
if [ -f backstage/backstage.json ]; then
  same "Backstage release" '("version": "|Backstage[^|]*\| )[0-9]+\.[0-9]+\.[0-9]+' backstage/backstage.json docs/reference/status.md
fi
echo "pins_test: ok"
