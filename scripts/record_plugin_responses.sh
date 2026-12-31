#!/usr/bin/env bash
# Records the answers of `target serve` that the component tests of the Backstage plugin
# replay: plugins/backstage-plugin-target/src/__testUtils__/recorded/<fixture>/<name>.json, each
# the body the service sent, indented by jq and otherwise untouched. One exception, said where
# it is made: the overview of generated-large is recorded with its long lists cut.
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
# What the services below are given is written below, and nowhere else.
unset TARGET_PROPOSALS_DIR TARGET_ALLOWED_ENVIRONMENTS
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

# serve <data-dir> [options of target serve]: the service on that directory, in the background.
serve() {
  local data="$1"
  shift
  stop
  "$target" serve --listen "127.0.0.1:$port" --data-dir "$data" "$@" 2>"$work/serve.log" &
  serve_pid=$!
  until curl -fsS "$api/healthz" >/dev/null 2>&1; do sleep 0.1; done
}

# serve_fixture <fixture> [options of target serve]: ingests one fixture into a directory of its
# own and serves it.
serve_fixture() {
  local data="$work/$1"
  if [[ ! -d "$data" ]]; then
    "$target" ingest --from-file "$repo/fixtures/backstage/$1" --data-dir "$data" >/dev/null
  fi
  serve "$data" "${@:2}"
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

# record_text <fixture> <file> <path-and-query>: one body that is not JSON, as it was sent. A
# Markdown body is named `.md.txt`, and a YAML one `.yaml.txt`: it is a recording, not a
# document of the repository.
record_text() {
  mkdir -p "$out/$1"
  curl -sS -H "$auth" "$api$3" >"$out/$1/$2"
  echo "recorded $1/$2"
}

serve_fixture shared-database
record shared-database targets "/api/v1/targets?limit=50"
record shared-database overview "/api/v1/graph/overview"
record shared-database neighborhood-db "/api/v1/graph/neighborhood?ref=resource:default/db"
record shared-database coverage "/api/v1/coverage"
record shared-database targets-kind-resource "/api/v1/targets?kind=resource&limit=50"
record shared-database targets-no-match "/api/v1/targets?kind=api&label=potential-spof&limit=50"
record shared-database dossier-db "/api/v1/dossier?ref=resource:default/db"
record_text shared-database dossier-db.md.txt "/api/v1/dossier?ref=resource:default/db&format=md"
record shared-database whatif-db "/api/v1/whatif?remove=resource:default/db"
# The Topology Explorer always names the depth and the direction, and the classes when one is
# deselected. `o1` requires the database and is required by the storefront, in three systems.
record shared-database neighborhood-o1 "/api/v1/graph/neighborhood?ref=component:default/o1&depth=1&direction=both"
record shared-database neighborhood-o1-no-infrastructure "/api/v1/graph/neighborhood?ref=component:default/o1&depth=1&direction=both&classes=technical&classes=api-consumption&classes=api-provision"
cursor="$(curl -sS -H "$auth" "$api/api/v1/targets?limit=4" | jq -r '.data.nextCursor')"

# The refusals. The first three need no particular snapshot; the cursor of another snapshot
# is the one a service no longer holds.
record problems unauthorized "/api/v1/targets" -H "Authorization: Bearer wrong"
record problems snapshot-not-held "/api/v1/targets?snapshot=$(printf '0%.0s' {1..64})"
record problems not-found "/api/v1/graph/neighborhood?ref=component:default/nope"
record problems not-in-projection "/api/v1/whatif?remove=resource:default/db&remove=group:default/team-data"

serve_fixture library-pass-through
record library-pass-through targets "/api/v1/targets?limit=50"
# svc requires lib requires db, and lib has an excluded type: without db, lib is still a member
# of the island, marked.
record library-pass-through whatif-db "/api/v1/whatif?remove=resource:default/db"
record problems cursor-gone "/api/v1/targets?limit=4&cursor=$cursor"

serve_fixture star
record star targets "/api/v1/targets?limit=50"
record star targets-by-fan-in "/api/v1/targets?sort=-fan-in&limit=50"
record star targets-by-fan-in-ascending "/api/v1/targets?sort=fan-in&limit=50"
# A leaf, then the hub as the explorer expands it.
record star neighborhood-s1 "/api/v1/graph/neighborhood?ref=component:default/s1&depth=1&direction=both"
record star neighborhood-h "/api/v1/graph/neighborhood?ref=resource:default/h&depth=1&direction=both"

# a requires b requires c requires d: the dependents of c, and the path from a to d.
serve_fixture linear-chain
record linear-chain neighborhood-a "/api/v1/graph/neighborhood?ref=component:default/a&depth=1&direction=both"
record linear-chain neighborhood-c "/api/v1/graph/neighborhood?ref=component:default/c&depth=1&direction=both"
record linear-chain neighborhood-c-dependents "/api/v1/graph/neighborhood?ref=component:default/c&depth=1&direction=dependents"
record linear-chain path-a-d "/api/v1/graph/path?from=component:default/a&to=component:default/d"

# Two islands: the overview, and no declared dependency path from one to the other.
serve_fixture disconnected
record disconnected overview "/api/v1/graph/overview"
record disconnected neighborhood-a1 "/api/v1/graph/neighborhood?ref=component:default/a1&depth=1&direction=both"
record disconnected path-a1-b2 "/api/v1/graph/path?from=component:default/a1&to=component:default/b2"
record disconnected targets-search-b2 "/api/v1/targets?q=b2&limit=10"

# Several declared chains from s to t: the API returns one path.
serve_fixture multi-path
record multi-path neighborhood-s "/api/v1/graph/neighborhood?ref=component:default/s&depth=1&direction=both"
record multi-path path-s-t "/api/v1/graph/path?from=component:default/s&to=component:default/t"

# The dossier of an API whose definition was parsed, with its operations.
serve_fixture api-definitions
record api-definitions targets "/api/v1/targets?limit=50"
record api-definitions dossier-orders-openapi "/api/v1/dossier?ref=api:default/orders-openapi"

# One end of the bridge, and the declared graph without it.
serve_fixture bridge
record bridge targets "/api/v1/targets?limit=50"
record bridge dossier-l1 "/api/v1/dossier?ref=component:default/l1"
record bridge whatif-l1 "/api/v1/whatif?remove=component:default/l1"
record bridge whatif-l1-r3-edge "/api/v1/whatif?remove=component:default/l1&remove=component:default/r3&removeEdge=component:default/r4%20technical%20component:default/r5"

serve_fixture diamond
record diamond dossier-d "/api/v1/dossier?ref=component:default/d"

# The drafts of an experiment proposal. A hub that declares its selector and its namespace,
# under its two labels and as the YAML to copy; a hub whose selector is guessed from its name;
# then two refusals, which are answers: an API with two providers and a resource with no hint.
serve_fixture workload-hints
record workload-hints targets "/api/v1/targets?limit=50"
record workload-hints dossier-hub-selector "/api/v1/dossier?ref=component:default/hub-selector"
record workload-hints proposal-hub-selector "/api/v1/proposal?ref=component:default/hub-selector"
record workload-hints proposal-hub-selector-fan-in-hub "/api/v1/proposal?ref=component:default/hub-selector&label=fan-in-hub"
record_text workload-hints proposal-hub-selector.yaml.txt "/api/v1/proposal?ref=component:default/hub-selector&label=potential-spof&format=yaml"
record workload-hints proposal-hub-name "/api/v1/proposal?ref=component:default/hub-name"

# No proposals directory: the lists are empty, and say why.
record no-directory proposals "/api/v1/proposals"
record no-directory results "/api/v1/results?proposal=tgt-hub-selector-97126965a5"

# The proposals directory `stored`, on the snapshot of workload-hints: a complete proposal with
# two results, an incomplete one with none, and a file that cannot be read. No environment is
# allowed at first, then `kind-test` is.
complete="tgt-hub-selector-97126965a5"
incomplete="tgt-hub-name-a041c74ddf"
serve_fixture workload-hints --proposals-dir "$repo/fixtures/directories/stored"
record stored package-environment-not-allowed "/api/v1/proposal/package?id=$complete"
serve_fixture workload-hints --proposals-dir "$repo/fixtures/directories/stored" --allow-environment kind-test
record stored proposals "/api/v1/proposals"
record stored proposals-hub-selector "/api/v1/proposals?ref=component:default/hub-selector"
record stored proposals-hub-both "/api/v1/proposals?ref=component:default/hub-both"
record stored proposal-complete "/api/v1/proposal?id=$complete"
record_text stored proposal-complete.yaml.txt "/api/v1/proposal?id=$complete&format=yaml"
record stored proposal-incomplete "/api/v1/proposal?id=$incomplete"
record stored results-complete "/api/v1/results?proposal=$complete"
record stored results-incomplete "/api/v1/results?proposal=$incomplete"
record stored package-complete "/api/v1/proposal/package?id=$complete"
record stored package-incomplete "/api/v1/proposal/package?id=$incomplete"
record problems proposal-not-stored "/api/v1/proposal?id=tgt-nope-0000000000"

# A proposals directory whose files say other things of the same target. A proposal with markup
# in its texts, which the export carries into its README.
directory="$repo/fixtures/directories"
mkdir "$work/stored-markup" "$work/stored-changed"
cp "$repo/fixtures/proposals/markup-title.yaml" "$work/stored-markup/"
serve_fixture workload-hints --proposals-dir "$work/stored-markup" --allow-environment kind-test
record stored-markup proposals-hub-selector "/api/v1/proposals?ref=component:default/hub-selector"
record_text stored-markup proposal.yaml.txt "/api/v1/proposal?id=$complete&format=yaml"
record stored-markup package "/api/v1/proposal/package?id=$complete"

# Two files with one id: neither is listed, and their results have no proposal.
cp -R "$directory/stored-duplicate" "$work/stored-duplicate"
cp "$directory/stored/"*.result.yaml "$work/stored-duplicate/"
serve_fixture workload-hints --proposals-dir "$work/stored-duplicate"
record stored-duplicate proposals-hub-selector "/api/v1/proposals?ref=component:default/hub-selector"

# The catalog has changed since: the draft of the fan-in label, stored as it is given, whose
# evidence holds the rank and the population. Beside it the complete proposal, whose origin still
# holds, with the result of a run that deleted nothing, its time read from the engine.
curl -sS -H "$auth" "$api/api/v1/proposal?ref=component:default/hub-selector&label=fan-in-hub&format=yaml" \
  >"$work/stored-changed/fan-in-hub.yaml"
cp "$directory/stored/complete.yaml" "$work/stored-changed/"
"$target" result attach "$work/stored-changed/complete.yaml" \
  --from "$repo/fixtures/litmus/stopped-precondition.yaml" \
  --engine "$repo/fixtures/litmus/engine-complete.yaml" >/dev/null
serve_fixture workload-hints-changed --proposals-dir "$work/stored-changed"
record stored-changed proposals-hub-selector "/api/v1/proposals?ref=component:default/hub-selector"
record stored-changed results-complete "/api/v1/results?proposal=$complete"

serve_fixture proposal-rows
record proposal-rows targets "/api/v1/targets?limit=50"
record proposal-rows dossier-pay-api "/api/v1/dossier?ref=api:default/pay-api"
record proposal-rows proposal-pay-api "/api/v1/proposal?ref=api:default/pay-api"
record proposal-rows dossier-ledger "/api/v1/dossier?ref=resource:default/ledger"
record proposal-rows proposal-ledger "/api/v1/proposal?ref=resource:default/ledger"
# What a service answers for a route it does not have, as one older than the plugin does.
record problems route-not-found "/api/v1/no-such-route"

# generated-large (fixtures/README.md): two pages of five targets, whole. A page holds the
# facets of its snapshot and the groups its rows cite, and nothing that grows with the
# number of dependency edges.
cargo run --locked --quiet -p target-fixtures --bin generated-large -- "$work/generated-large-catalog" >/dev/null
"$target" ingest --from-file "$work/generated-large-catalog" --data-dir "$work/generated-large" >/dev/null
serve "$work/generated-large"
until curl -fsS "$api/readyz" >/dev/null 2>&1; do sleep 0.2; done
record generated-large targets-page-1 "/api/v1/targets?limit=5"
next="$(jq -r '.data.nextCursor' "$out/generated-large/targets-page-1.json")"
record generated-large targets-page-2 "/api/v1/targets?limit=5&cursor=$next"
# The dossier of the first target, whose blast radius is thousands of entities: whole, as
# the service sends it, each list beside a count cut at the default `listLimit` and the
# counts exact.
first="$(jq -r '.data.targets[0].ref' "$out/generated-large/targets-page-1.json")"
record generated-large dossier-first "/api/v1/dossier?ref=$first"
# The overview the explorer opens on. The only recording that is not the body as it was
# sent: its thousands of edges between systems are cut to the first 30 of each list, which
# is more than the view shows of any of them.
mkdir -p "$out/generated-large"
curl -sS -H "$auth" "$api/api/v1/graph/overview" |
  jq 'walk(if type == "array" and length > 30 then .[0:30] else . end)' \
    >"$out/generated-large/overview.json"
echo "recorded generated-large/overview.json (reduced)"
# The search of the explorer, and the neighbourhood of the target with the highest fan-in,
# which the cap of 500 elements truncates.
record generated-large targets-search "/api/v1/targets?q=db-0000&limit=10"
hub="$(curl -sS -H "$auth" "$api/api/v1/targets?sort=-fan-in&limit=1" | jq -r '.data.targets[0].ref')"
record generated-large neighborhood-hub "/api/v1/graph/neighborhood?ref=$hub&depth=1&direction=both"

mkdir "$work/empty"
serve "$work/empty"
record problems no-snapshot "/api/v1/targets"
