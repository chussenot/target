#!/usr/bin/env bash
# Records the answers of `target serve` that the component tests of the Backstage plugin
# replay: plugins/backstage-plugin-target/src/__testUtils__/recorded/<fixture>/<name>.json, each
# the body the service sent, indented by jq and otherwise untouched.
#
# The exception is `generated-large`, whose answers are a megabyte each: its recordings are
# reduced to what the plugin reads, by the jq filters written beside them below. A reduced
# recording is no longer a whole document of the API.
#
# Run by hand after a change of the response types, then read the diff: nothing runs it in
# `mise run check`. A recording holds the ingestion time of its run, so two runs differ in
# those fields and in nothing else.
#
# Usage: scripts/record_plugin_responses.sh
# Needs: cargo, curl, jq. Uses 127.0.0.1:${RECORD_PORT:-8791}.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="$repo/plugins/backstage-plugin-target/src/__testUtils__/recorded"
port="${RECORD_PORT:-8791}"
api="http://127.0.0.1:$port"
# Not a secret: the service of this script listens on loopback and stops with it.
export TARGET_API_TOKEN="record-token-not-a-secret"
auth="Authorization: Bearer $TARGET_API_TOKEN"

work="$(mktemp -d)"
serve_pid=""
stop() {
  if [[ -n "$serve_pid" ]]; then
    kill "$serve_pid" 2>/dev/null || true
    wait "$serve_pid" 2>/dev/null || true
    serve_pid=""
  fi
}
trap 'stop; rm -rf "$work"' EXIT

cargo build --locked --quiet -p target-cli
target_dir="$(cargo metadata --locked --format-version 1 --no-deps | jq -r '.target_directory')"
target="$target_dir/debug/target"

# serve <data-dir>: the service on that directory, in the background.
serve() {
  stop
  "$target" serve --listen "127.0.0.1:$port" --data-dir "$1" 2>"$work/serve.log" &
  serve_pid=$!
  until curl -fsS "$api/healthz" >/dev/null 2>&1; do sleep 0.1; done
}

# serve_fixture <fixture>: ingests one fixture into a directory of its own and serves it.
serve_fixture() {
  local data="$work/$1"
  if [[ ! -d "$data" ]]; then
    "$target" ingest --from-file "$repo/fixtures/$1" --data-dir "$data" >/dev/null
  fi
  serve "$data"
  until curl -fsS "$api/readyz" >/dev/null 2>&1; do sleep 0.1; done
}

# record <fixture> <name> <path-and-query> [curl options]: one body into its file.
record() {
  local fixture="$1" name="$2" request="$3"
  shift 3
  mkdir -p "$out/$fixture"
  curl -sS -H "$auth" "$@" "$api$request" | jq . >"$out/$fixture/$name.json"
  echo "recorded $fixture/$name.json"
}

# record_reduced <fixture> <name> <path-and-query> <jq filter>: one body, reduced by the filter.
record_reduced() {
  mkdir -p "$out/$1"
  curl -sS -H "$auth" "$api$3" | jq "$4" >"$out/$1/$2.json"
  echo "recorded $1/$2.json, reduced"
}

serve_fixture shared-database
record shared-database targets "/api/v1/targets?limit=50"
record shared-database overview "/api/v1/graph/overview"
record shared-database neighborhood-db "/api/v1/graph/neighborhood?ref=resource:default/db"
record shared-database coverage "/api/v1/coverage"
record shared-database targets-kind-resource "/api/v1/targets?kind=resource&limit=50"
record shared-database targets-no-match "/api/v1/targets?kind=resource&label=cycle-member&limit=50"
cursor="$(curl -sS -H "$auth" "$api/api/v1/targets?limit=4" | jq -r '.data.nextCursor')"

# The refusals. The first three need no particular snapshot; the cursor of another snapshot
# is the one a service no longer holds.
record problems unauthorized "/api/v1/targets" -H "Authorization: Bearer wrong"
record problems snapshot-not-held "/api/v1/targets?snapshot=$(printf '0%.0s' {1..64})"
record problems not-found "/api/v1/graph/neighborhood?ref=component:default/nope"

serve_fixture library-pass-through
record library-pass-through targets "/api/v1/targets?limit=50"
record problems cursor-gone "/api/v1/targets?limit=4&cursor=$cursor"

serve_fixture star
record star targets "/api/v1/targets?limit=50"
record star targets-by-fan-in "/api/v1/targets?sort=-fan-in&limit=50"
record star targets-by-fan-in-ascending "/api/v1/targets?sort=fan-in&limit=50"
record star overview "/api/v1/graph/overview"
record star coverage "/api/v1/coverage"

# generated-large (fixtures/README.md): two pages of five targets, and the two documents the
# facets read. Left out: the labelled edges and the groups, which every page of the targets
# repeats; the edges between groups of the overview; and all of the coverage report but the
# refs of its owners.
cargo run --locked --quiet -p target-fixtures --bin generated-large -- "$work/generated-large-catalog" >/dev/null
"$target" ingest --from-file "$work/generated-large-catalog" --data-dir "$work/generated-large" >/dev/null
serve "$work/generated-large"
until curl -fsS "$api/readyz" >/dev/null 2>&1; do sleep 0.2; done
targets_only='.data.edges = [] | .data.groups = []'
record_reduced generated-large targets-page-1 "/api/v1/targets?limit=5" "$targets_only"
next="$(jq -r '.data.nextCursor' "$out/generated-large/targets-page-1.json")"
record_reduced generated-large targets-page-2 "/api/v1/targets?limit=5&cursor=$next" "$targets_only"
record_reduced generated-large overview "/api/v1/graph/overview" \
  '.data.bySystem.edges = [] | .data.byDomain.edges = []'
record_reduced generated-large coverage "/api/v1/coverage" \
  '.data = {breakdown: {byOwner: [.data.breakdown.byOwner[] | {ref, membership, counts: {}}]}}'

mkdir "$work/empty"
serve "$work/empty"
record problems no-snapshot "/api/v1/targets"
