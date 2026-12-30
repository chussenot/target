#!/usr/bin/env bash
# Self-test of crate-deps.sh, and the same violations shown to the two other candidates:
# `cargo tree` and `cargo deny check bans`. Each case copies this workspace into a scratch
# directory, breaks the rule one way, and records who notices.
#   crate-deps_test.sh <scratch-dir>
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
scratch="${1:?a scratch directory}"
export CARGO_TARGET_DIR="$scratch/target"
fail=0

# case NAME EXPECTED(ok|caught) CRATE 'TOML LINES TO APPEND'
case_() {
  local name="$1" expected="$2" crate="$3" lines="$4" dir="$scratch/$1"
  rm -rf "$dir"; mkdir -p "$dir"; cp -R "$here/Cargo.toml" "$here/deny.toml" "$here/crates" "$dir/"
  [ -z "$lines" ] || printf '%b\n' "$lines" >> "$dir/crates/$crate/Cargo.toml"
  local script tree deny
  if "$here/crate-deps.sh" "$dir/Cargo.toml" >"$dir/script.out" 2>&1; then script=ok; else script=caught; fi
  # `cargo tree`: is target-core anywhere under target-litmus, whatever the kind of edge?
  local listing
  if ! listing="$(cargo tree --manifest-path "$dir/Cargo.toml" -p target-litmus -e all --prefix none 2>"$dir/tree.err")"; then
    # Cargo itself refuses the workspace: nothing builds, whatever the gate says.
    tree="cargo: $(grep -o -m1 'cyclic package dependency' "$dir/tree.err" || echo error)"
  elif grep -q '^target-core ' <<<"$listing"; then
    tree=caught
  else
    tree=ok
  fi
  if (cd "$dir" && cargo deny --offline check bans >"$dir/deny.out" 2>&1); then
    deny=ok
  elif grep -q 'explicitly banned' "$dir/deny.out"; then
    deny=caught
  else
    deny="cargo error"
  fi
  printf '%-26s | crate-deps.sh %-6s | cargo tree: %-33s | cargo deny: %-11s | %s\n' \
    "$name" "$script" "$tree" "$deny" "$(grep -m1 'must not\|checks nothing' "$dir/script.out" || true)"
  [ "$script" = "$expected" ] || fail=1
}

case_ as-designed ok target-litmus ''
case_ adapter-on-core caught target-litmus 'target-core.workspace = true'
case_ contract-on-core caught target-proposal 'target-core.workspace = true'
case_ adapter-dev-on-core caught target-litmus '\n[dev-dependencies]\ntarget-core.workspace = true'
case_ adapter-build-on-core caught target-litmus '\n[build-dependencies]\ntarget-core.workspace = true'
case_ adapter-optional-on-core caught target-litmus 'target-core = { workspace = true, optional = true }'
case_ adapter-renamed-core caught target-litmus 'graph = { package = "target-core", path = "../target-core" }'
case_ adapter-target-specific caught target-litmus '\n[target."cfg(windows)".dependencies]\ntarget-core.workspace = true'
case_ contract-dev-on-core caught target-proposal '\n[dev-dependencies]\ntarget-core.workspace = true'
case_ contract-on-cli caught target-proposal 'target-cli = { path = "../target-cli" }'
case_ contract-on-litmus caught target-proposal 'target-litmus.workspace = true'
# A rule about a crate that does not exist must not pass silently.
rm -rf "$scratch/renamed"; mkdir -p "$scratch/renamed"; cp -R "$here/Cargo.toml" "$here/crates" "$scratch/renamed/"
sed -i 's/^name = "target-litmus"/name = "target-adapter"/' "$scratch/renamed/crates/target-litmus/Cargo.toml"
sed -i '/^target-litmus/d' "$scratch/renamed/Cargo.toml" "$scratch/renamed/crates/target-cli/Cargo.toml"
if "$here/crate-deps.sh" "$scratch/renamed/Cargo.toml" >"$scratch/renamed/script.out" 2>&1; then
  echo "crate-renamed: NOT caught"; fail=1
else
  echo "crate-renamed                      caught: $(head -1 "$scratch/renamed/script.out")"
fi
[ "$fail" = 0 ] && echo "crate-deps_test: ok" || { echo "crate-deps_test: FAILED"; exit 1; }
