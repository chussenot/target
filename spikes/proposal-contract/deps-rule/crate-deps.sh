#!/usr/bin/env bash
# The dependency rule of brief-experiment-proposals §5.1, as `mise run check` would run it:
#
#   target-proposal  depends on no crate of this workspace
#   target-litmus    depends on target-proposal and on no other crate of this workspace
#
# Read from `cargo metadata --no-deps`: the dependencies each manifest declares, of every
# kind (normal, dev, build), optional and target-specific ones included, under their real
# package name when renamed. No resolution, no network, no build. Declared dependencies are
# enough: a crate of the workspace can only be reached through a crate of the workspace, so
# "target-litmus declares target-proposal only" and "target-proposal declares none" give the
# whole tree. A path dependency outside the workspace counts as one of ours.
#
#   crate-deps.sh [MANIFEST]     default: the Cargo.toml beside scripts/
set -euo pipefail
manifest="${1:-$(dirname "$0")/Cargo.toml}"

rules='{
  "target-proposal": [],
  "target-litmus": ["target-proposal"]
}'

cargo metadata --format-version 1 --no-deps --locked --manifest-path "$manifest" \
  | jq -r --argjson rules "$rules" '
    (.packages | map(.name)) as $members
    | [ $rules | to_entries[] | . as $rule
        | ($members | index($rule.key)) as $present
        | if $present == null then "crate-deps: no crate named \($rule.key) in the workspace: the rule checks nothing"
          else empty end ]
      + [ .packages[] | . as $package | select($rules | has($package.name))
          | $package.dependencies[]
          | select(.path != null or (.name as $n | $members | index($n) != null))
          | select(.name as $n | $rules[$package.name] | index($n) == null)
          | "crate-deps: \($package.name) must not depend on \(.name) (\(.kind // "normal") dependency)" ]
    | unique | .[]' \
  | { ! grep . >&2; } || { echo "crate-deps: the crates of the contract and of the adapter may depend only on what docs/explanation/architecture.md allows" >&2; exit 1; }
echo "crate-deps: ok"
