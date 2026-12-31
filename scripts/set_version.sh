#!/usr/bin/env bash
# Sets the version of the workspace, and every file that repeats it, to the one given.
# `cog bump` runs it before the checks (cog.toml), so the version commit and its tag hold a
# binary that prints the version of the tag.
#
# Usage: scripts/set_version.sh 0.3.0
# Needs: cargo, perl.
set -euo pipefail

new="${1:?usage: scripts/set_version.sh VERSION}"
[[ "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "set_version: '$new' is not MAJOR.MINOR.PATCH" >&2; exit 2; }
cd "$(dirname "${BASH_SOURCE[0]}")/.."

old="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
[[ -n "$old" ]] || { echo "set_version: no version in Cargo.toml" >&2; exit 1; }
[[ "$old" != "$new" ]] || { echo "set_version: already at $new"; exit 0; }

sed -i "s/^version = \"$old\"\$/version = \"$new\"/" Cargo.toml
cargo update --workspace --quiet

# The files that repeat the version by hand. Not `v$old` (a tag) nor a longer number.
# Three kinds of file keep the version they were written at:
# - records of their day: CHANGELOG.md, the reviews, the studies;
# - the hand-written proposals of fixtures/proposals: a proposal states the version of the tool
#   that made it, and its digest, which other fixtures and tests name, must not move;
# - the recordings of the plugin: they hold the checksums of what was recorded, and
#   scripts/record_plugin_responses.sh records them again.
# shellcheck disable=SC2016 # perl reads OLD and NEW from its environment
git ls-files -z -- \
  README.md Dockerfile deploy/kubernetes/deployment.yaml \
  docs/tutorials docs/how-to docs/reference |
  OLD="$old" NEW="$new" xargs -0 perl -pi -e 's/(?<![0-9.v])\Q$ENV{OLD}\E(?![0-9.])/$ENV{NEW}/g'

# The golden files (dossiers, proposal drafts, experiment packages) print the tool version:
# their tests rewrite them. A test that only compares may run before the one that writes and
# fail on this pass: the result is checked afterwards, by `mise run check`.
TARGET_UPDATE_GOLDEN=1 cargo test --locked --quiet --workspace --no-fail-fast golden >/dev/null 2>&1 || true

echo "set_version: $old -> $new; run \`mise run check\` (cog bump does)"
