#!/usr/bin/env bash
# The dependency rule between the crates of TARGET
# (docs/explanation/decisions/0018-contract-and-adapter-crates.md): for each ruled crate, the
# crates of TARGET it may depend on. The contract depends on none, the adapter on the contract
# alone, and generation, in target-core, never on the adapter.
#
# Read from `cargo metadata --no-deps`: what each manifest declares, of every kind (normal,
# development, build), optional and target-specific dependencies included, under their real
# name when renamed. No resolution, no network, no build. Declared dependencies are enough: a
# crate of the workspace is reached only through a crate of the workspace. A path dependency
# outside the workspace counts as one of ours.
#
# Fails when a ruled crate does not exist: its rule would check nothing.
#
#   scripts/crate-deps.sh [MANIFEST]     default: the Cargo.toml of the repository
set -euo pipefail
manifest="${1:-$(dirname "$0")/../Cargo.toml}"

rules='{
  "target-proposal": [],
  "target-litmus": ["target-proposal"],
  "target-core": ["target-proposal"],
  "target-fixtures": []
}'

metadata="$(cargo metadata --format-version 1 --no-deps --locked --manifest-path "$manifest")"
broken="$(jq -r --argjson rules "$rules" '
  (.packages | map(.name)) as $ours
  | [ $rules | keys[] | select(. as $crate | $ours | index($crate) == null)
      | "crate-deps: no crate is named \(.): its rule checks nothing" ]
    + [ .packages[] | .name as $crate | select($rules | has($crate))
        | .dependencies[]
        | .name as $dependency
        | select(.path != null or ($ours | index($dependency) != null))
        | select($rules[$crate] | index($dependency) == null)
        | "crate-deps: \($crate) must not depend on \($dependency) (\(.kind // "normal") dependency)" ]
  | unique | .[]' <<<"$metadata")"

if [ -n "$broken" ]; then
  printf '%s\n' "$broken" >&2
  echo "crate-deps: the rule is ADR 0018, docs/explanation/decisions/0018-contract-and-adapter-crates.md" >&2
  exit 1
fi
echo "crate-deps: ok"
