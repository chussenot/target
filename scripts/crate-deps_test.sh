#!/usr/bin/env bash
# Self-test of crate-deps.sh: breaks the rule in the eleven ways of the study
# (docs/explanation/studies/proposal-contract-mechanics.md, question 12) and one more, each on
# a copy of the manifests of this workspace, and requires the script to fail and to name what
# is wrong. Nothing is built.
set -euo pipefail
cd "$(dirname "$0")/.."
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

fail() {
  echo "crate-deps_test: $1" >&2
  exit 1
}

# copy DIR: the manifests of the workspace, and the empty sources Cargo asks a crate to have.
copy() {
  local manifest crate
  mkdir -p "$1"
  cp Cargo.toml "$1/"
  for manifest in crates/*/Cargo.toml; do
    crate="$1/$(dirname "$manifest")"
    mkdir -p "$crate/src/bin"
    cp "$manifest" "$crate/"
    touch "$crate/src/lib.rs" "$crate/src/main.rs" "$crate/src/bin/generated_large.rs"
  done
}

# caught DIR TEXT: the script fails on the workspace of DIR, and one of its lines is TEXT.
caught() {
  if scripts/crate-deps.sh "$1/Cargo.toml" >"$1/output" 2>&1; then
    fail "$(basename "$1"): not caught"
  fi
  grep -qxF "crate-deps: $2" "$1/output" || { cat "$1/output" >&2; fail "$(basename "$1"): expected \"$2\""; }
}

# breaks NAME CRATE TOML TEXT: TOML added to the manifest of CRATE is caught, with TEXT.
breaks() {
  copy "$scratch/$1"
  printf '\n%b\n' "$3" >>"$scratch/$1/crates/$2/Cargo.toml"
  caught "$scratch/$1" "$4"
}

# The copy as it is passes: what fails below fails for the line added.
copy "$scratch/as-designed"
scripts/crate-deps.sh "$scratch/as-designed/Cargo.toml" >/dev/null || fail "the workspace as it is does not pass"

core='path = "../target-core"'
adapter="target-litmus must not depend on target-core"
breaks adapter-on-core target-litmus "[dependencies.target-core]\n$core" "$adapter (normal dependency)"
breaks adapter-dev-on-core target-litmus "[dev-dependencies.target-core]\n$core" "$adapter (dev dependency)"
breaks adapter-build-on-core target-litmus "[build-dependencies.target-core]\n$core" "$adapter (build dependency)"
breaks adapter-optional-on-core target-litmus "[dependencies.target-core]\n$core\noptional = true" "$adapter (normal dependency)"
breaks adapter-renamed-core target-litmus "[dependencies.graph]\npackage = \"target-core\"\n$core" "$adapter (normal dependency)"
breaks adapter-target-specific target-litmus "[target.'cfg(windows)'.dependencies.target-core]\n$core" "$adapter (normal dependency)"
breaks contract-on-core target-proposal "[dependencies.target-core]\n$core" "target-proposal must not depend on target-core (normal dependency)"
breaks contract-dev-on-core target-proposal "[dev-dependencies.target-core]\n$core" "target-proposal must not depend on target-core (dev dependency)"
breaks contract-on-cli target-proposal '[dependencies.target-cli]\npath = "../target-cli"' "target-proposal must not depend on target-cli (normal dependency)"
breaks contract-on-adapter target-proposal '[dependencies.target-litmus]\npath = "../target-litmus"' "target-proposal must not depend on target-litmus (normal dependency)"

# A ruled crate that no longer exists under its name.
copy "$scratch/adapter-renamed-away"
sed -i 's/^name = "target-litmus"$/name = "target-adapter"/' "$scratch/adapter-renamed-away/crates/target-litmus/Cargo.toml"
caught "$scratch/adapter-renamed-away" "no crate is named target-litmus: its rule checks nothing"

# Not in the study: generation knows the contract and not the platform (ADR 0018).
breaks core-on-adapter target-core '[dependencies.target-litmus]\npath = "../target-litmus"' "target-core must not depend on target-litmus (normal dependency)"

echo "crate-deps_test: ok"
