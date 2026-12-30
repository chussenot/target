#!/usr/bin/env bash
# Runs cargo for the spike with the build directory outside the repository.
# mise.toml sets CARGO_TARGET_DIR for everything under `mise exec`, so an exported value is
# overridden: it has to be set again inside, with `env`.
#   ./run.sh test -p canonical-extract
#   ./run.sh run -q -p yaml-emit
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
export PATH="$HOME/.local/bin:$HOME/.local/share/mise/shims:$PATH"
T="${SPIKE_TARGET_DIR:-/tmp/claude-0/s/509736744181/scratchpad/repo-c/target}"
exec mise exec -- env CARGO_TARGET_DIR="$T" cargo "$1" --manifest-path "$here/Cargo.toml" "${@:2}"
