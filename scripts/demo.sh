#!/usr/bin/env bash
# The demo of the MVP: the eleven acceptance points of brief §15, on the fixtures of this
# repository, with no credential of anyone (docs/demo.md).
#
#   scripts/demo.sh [--no-serve]        or: mise run demo [-- --no-serve]
#
# It builds the `target` binary, then ingests fixture catalogs from their files and runs
# `coverage`, `targets`, `dossier`, `whatif` and `diff` on them. It shows the start of what
# each command prints, checks the exit status and the shape of each output, and prints one
# line per point of §15.
#
# Then it starts `target serve` on the shared-database fixture and the Backstage test
# application of backstage/, whose proxy forwards to it, checks the proxy with curl, prints
# the URL to open and waits for Ctrl-C.
#
# With --no-serve (or DEMO_NO_SERVE=1) it stops before the service: it starts no process
# that stays, needs neither Node nor a free port, says which points it did not run, and
# exits. That is the mode CI runs.
#
# Every process started here is stopped on every exit, Ctrl-C and failure included.
# Everything it writes is in a temporary directory removed at the end (DEMO_KEEP=1 keeps
# it), the build directories of cargo and of the application apart. The two tokens of the
# service part are made for the run, live in memory and in the environment of the two
# processes that need them, and are never printed.
#
# Needs: cargo, jq, sha256sum; for the service part also curl, node, yarn, setsid, the
# install of `mise run backstage`, and 127.0.0.1:7007 and 127.0.0.1:${DEMO_TARGET_PORT:-8793}
# free.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(dirname "$here")"
backend="http://127.0.0.1:7007" # backend.listen of backstage/app-config.yaml
port="${DEMO_TARGET_PORT:-8793}"
service="http://127.0.0.1:$port"
start_timeout="${DEMO_START_TIMEOUT:-240}" # seconds, for the start of the backend

no_serve="${DEMO_NO_SERVE:-}"
for argument in "$@"; do
  case "$argument" in
    --no-serve) no_serve=1 ;;
    -h | --help)
      sed -n '2,29p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "demo: unknown argument $argument (--no-serve, --help)" >&2
      exit 2
      ;;
  esac
done

work="$(mktemp -d "${TMPDIR:-/tmp}/target-demo.XXXXXX")"
data="$work/data"
out="$work/out"
serve_pid=""
backend_pgid=""
started=""  # set once this script has started a process that listens
waiting=""  # set while the demo waits for Ctrl-C: the interruption is then the expected end
lines=()    # the lines of the summary, one per point

listening() {
  local refused=0
  curl --silent --output /dev/null --max-time 2 "$1/" 2>/dev/null || refused=$?
  # 7: the connection was refused. Any answer, and a timeout too, is a listener.
  [[ "$refused" -ne 7 ]]
}

cleanup() {
  status=$?
  trap - EXIT INT TERM
  if [[ -n "$waiting" && ("$status" == 130 || "$status" == 143) ]]; then status=0; fi
  if [[ -n "$backend_pgid" ]]; then
    kill -TERM -- "-$backend_pgid" 2>/dev/null || true
    for _ in $(seq 30); do
      listening "$backend" || break
      sleep 1
    done
    if listening "$backend"; then
      kill -KILL -- "-$backend_pgid" 2>/dev/null || true
      echo "demo: the backend was still there 30 s after SIGTERM and was killed" >&2
      status=1
    fi
  fi
  if [[ -n "$serve_pid" ]]; then
    kill -TERM "$serve_pid" 2>/dev/null || true
    wait "$serve_pid" 2>/dev/null || true
  fi
  if [[ -n "$started" ]]; then
    for address in "$backend" "$service"; do
      if listening "$address"; then
        echo "demo: something still listens on $address" >&2
        status=1
      fi
    done
    if [[ "$status" == 0 ]]; then
      echo "demo: every process of the demo is stopped; $backend and $service are free"
    fi
  fi
  if [[ "${DEMO_KEEP:-}" == 1 ]]; then
    echo "demo: kept $work" >&2
  else
    rm -rf "$work"
  fi
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

fail() {
  echo "FAIL - $1" >&2
  shift
  # What was seen, for the reader. Never a token.
  for line in "$@"; do echo "       $line" >&2; done
  exit 1
}

section() {
  echo
  echo "== $1"
}

# point <number> <ok|not run> <what>: one line of the summary, also printed now.
point() {
  local line
  line="$(printf 'point %2s of 11  %-7s  %s' "$1" "$2" "$3")"
  lines+=("$line")
  echo "$line"
}

# run <name> <arguments of target>: runs the command on the data directory of the demo,
# keeps standard output in $out/<name> and fails the demo unless the command exits 0.
run() {
  local name="$1" status=0
  shift
  "$target_bin" "$@" --data-dir "$data" >"$out/$name" 2>"$out/$name.stderr" || status=$?
  [[ "$status" == 0 ]] ||
    fail "target $* exits 0" "exit status $status" "$(cat "$out/$name.stderr")"
}

# show <name> <lines> <arguments of target>: `run`, and the first lines of what it printed.
show() {
  local name="$1" count="$2"
  shift 2
  run "$name" "$@"
  echo "\$ target $*"
  if [[ "$count" -gt 0 ]]; then
    sed -n "1,${count}p" "$out/$name" | sed 's/^/    /'
    if [[ "$(wc -l <"$out/$name")" -gt "$count" ]]; then echo "    ..."; fi
  fi
}

# has <name> <what> <jq filter>: the JSON in $out/<name> has the shape the filter asks for.
has() {
  jq -e "$3" "$out/$1" >/dev/null 2>&1 || fail "$2" "not so in the output of the step $1"
}

# rows <file>: the targets of a `targets --format json` document, one line each: the ref, the
# blast radius and the labels.
rows() {
  jq -r '.data.targets[] | [.ref, "blast radius \(.blastRadius.count)", ([.labels[].displayText] | join(", "))] | @tsv' "$1" |
    awk -F '\t' '{ printf "    %-28s %-16s %s\n", $1, $2, $3 }'
}

# ingest <name> <fixture>: ingests a fixture and prints the id of its snapshot.
ingest() {
  run "ingest-$1" ingest --from-file "$repo/fixtures/$2"
  sed -n '1s/^snapshot //p' "$out/ingest-$1"
}

for tool in cargo jq sha256sum; do
  command -v "$tool" >/dev/null || {
    echo "demo: $tool is not on PATH" >&2
    exit 1
  }
done
mkdir -p "$data" "$out"

# --- Build ---------------------------------------------------------------------------------

section "Build"
(cd "$repo" && cargo build --locked --quiet -p target-cli)
target_bin="$(cd "$repo" && cargo metadata --locked --format-version 1 --no-deps | jq -r '.target_directory')/debug/target"
[[ -x "$target_bin" ]] || fail "the binary is built" "no binary at $target_bin"
echo "\$ target --version"
echo "    $("$target_bin" --version)"

# --- Point 1: ingestion ---------------------------------------------------------------------

section "Ingest a catalog, twice"
shared="$(ingest shared-1 shared-database)"
[[ "$shared" =~ ^[0-9a-f]{64}$ ]] || fail "an ingest prints the id of its snapshot" "${shared:-nothing}"
grep -qx 'status: stored' "$out/ingest-shared-1" ||
  fail "the first ingest stores a snapshot" "$(sed -n 2p "$out/ingest-shared-1")"
stored_before="$(sha256sum "$data/snapshots/$shared.json" | cut -d' ' -f1)"
echo "\$ target ingest --from-file fixtures/shared-database"
sed 's/^/    /' "$out/ingest-shared-1" | sed "s|$data|<data directory>|"
again="$(ingest shared-2 shared-database)"
[[ "$again" == "$shared" ]] || fail "the second ingest prints the same id" "$shared then $again"
grep -q '^status: already stored' "$out/ingest-shared-2" ||
  fail "the second ingest finds the snapshot stored" "$(sed -n 2p "$out/ingest-shared-2")"
[[ "$(find "$data/snapshots" -name '*.json' | wc -l)" == 1 ]] ||
  fail "two ingests of one catalog store one snapshot" "$(ls "$data/snapshots")"
echo "\$ target ingest --from-file fixtures/shared-database"
sed -n '1,2p' "$out/ingest-shared-2" | sed 's/^/    /'
if [[ -n "$no_serve" ]]; then
  point 1 ok "ingestion is idempotent: two runs of a fixture read from its file, one snapshot ${shared:0:12}; the pages of a real catalog API are read by \`mise run live-test\`, not here"
fi

# --- Point 2: coverage ----------------------------------------------------------------------

section "Coverage: what the catalog declares, and what it does not"
show coverage 14 coverage
run coverage.json coverage --format json
has coverage.json "coverage names the dangling relation" \
  '.data.findings[] | select(.kind == "dangling") | .findings[] | select(.subject == "component:default/extra-svc" and (.detail | contains("component:default/extra-missing")))'
has coverage.json "coverage names the API declared with two providers" \
  '.data.apis.withSeveralProviders.apis[] | select(.ref == "api:default/extra-api" and (.providers | length) == 2)'
has coverage.json "coverage names the excluded library" \
  '.data.typeFilter[] | select(.type == "library") | .entities[] | select(.ref == "component:default/extra-lib")'
point 2 ok "coverage finds the dangling relation (extra-svc to extra-missing), the API declared with two providers (extra-api) and the excluded library (extra-lib)"

# --- Point 3: the graph ---------------------------------------------------------------------

section "The graph: typed, directed, and ownership is an attribute"
snapshot_file="$data/snapshots/$shared.json"
jq -e '.content.edges | length > 0 and all(.[]; (.source | type) == "string" and (.target | type) == "string" and (.class | type) == "string")' \
  "$snapshot_file" >/dev/null || fail "every edge of the snapshot has a source, a target and a class"
classes="$(jq -r '[.content.edges[].class] | unique | join(", ")' "$snapshot_file")"
jq -e '.content.edges[] | select(.class == "ownership" and .source == "resource:default/db")' \
  "$snapshot_file" >/dev/null || fail "the snapshot holds the ownership edge of db"
run targets.json targets --format json
has targets.json "a target is a Component, an API or a Resource" \
  '.data.targets | length > 0 and all(.[]; .kind == "component" or .kind == "api" or .kind == "resource")'
# db is owned by a group and part of a system, and requires nothing: were ownership or
# containment a path, its exposure would not be empty.
has targets.json "ownership and containment give db no exposure" \
  '.data.targets[] | select(.ref == "resource:default/db") | .exposure.count == 0 and (.owner | startswith("group:"))'
echo "    edge classes of the snapshot: $classes"
echo "    resource:default/db: owner $(jq -r '.data.targets[] | select(.ref == "resource:default/db") | .owner' "$out/targets.json"), exposure 0"
point 3 ok "the snapshot is a typed directed graph ($classes); ownership and containment are attributes: db has an owner and a system and still requires nothing"

# --- Point 4: targets -----------------------------------------------------------------------

section "Targets: every dimension on its own, labels with their evidence"
show targets 12 targets --sort blast-radius
rows "$out/targets.json"
has targets.json "the targets are ranked by blast radius, db first" \
  '.data.targets | .[0].ref == "resource:default/db" and ([.[].blastRadius.count] | . == (sort | reverse))'
has targets.json "every label has a text, a rule and its evidence" \
  '[.data.targets[].labels[]] | length > 0 and all(.[]; (.displayText | length) > 0 and (.rule | length) > 0 and (.evidence | type) == "object")'
has targets.json "no combined score" '.data.targets[0] | has("score") | not'
labelled="$(jq -r '[.data.targets[] | select(.labels | length > 0)] | length' "$out/targets.json")"
point 4 ok "$(jq -r '.data.targets | length' "$out/targets.json") targets ranked by blast radius, no combined score; every label carries its rule and its evidence ($labelled labelled here)"

# --- Point 5: bridge and cycle ---------------------------------------------------------------

section "Cluster coupling on the bridge fixture, a cycle on the cycle fixture"
bridge="$(ingest bridge bridge)"
run bridge.json targets --snapshot "$bridge" --format json
has bridge.json "the two ends of the bridge carry Cluster coupling" \
  '[.data.targets[] | select(any(.labels[]; .id == "cluster-coupling")) | .ref] == ["component:default/r1", "component:default/l1"]'
echo "\$ target targets --snapshot ${bridge:0:12}... --format json    (fixtures/bridge)"
rows "$out/bridge.json"
cycle="$(ingest cycle cycle)"
run cycle.json targets --snapshot "$cycle" --format json
has cycle.json "the three members of the cycle carry Cycle member" \
  '[.data.targets[] | select(any(.labels[]; .id == "cycle-member")) | .ref] | sort == ["component:default/x", "component:default/y", "component:default/z"]'
echo "\$ target targets --snapshot ${cycle:0:12}... --format json    (fixtures/cycle)"
rows "$out/cycle.json"
point 5 ok "Cluster coupling on the two ends of the bridge (l1, r1); Cycle member on the three nodes of the cycle (x, y, z)"

# --- Point 6: the shared database ------------------------------------------------------------

section "Potential SPOF on the shared database"
run db.json dossier resource:default/db --snapshot "$shared" --format json
has targets.json "db is a Potential SPOF with a blast radius of 5, an upper bound" \
  '.data.targets[] | select(.ref == "resource:default/db") | .blastRadius.count == 5 and (.blastRadius.qualifier | startswith("upper bound")) and any(.labels[]; .id == "potential-spof" and .displayText == "Potential SPOF" and (.evidence.qualifier | startswith("upper bound")))'
has db.json "the blast radius of db is broken down by system and by owner" \
  '.impact | (.qualifier | startswith("upper bound")) and .transitive.count == 5 and ([.bySystem[]] | add) == 5 and ([.byOwner[]] | add) == 5 and (.bySystem | length) == 4 and (.byOwner | length) == 4'
echo "    blast radius of resource:default/db: 5, $(jq -r '.impact.qualifier' "$out/db.json")"
echo "    by system: $(jq -r '.impact.bySystem | to_entries | map("\(.key | sub("system:default/"; "")) \(.value)") | join(", ")' "$out/db.json")"
echo "    by owner:  $(jq -r '.impact.byOwner | to_entries | map("\(.key | sub("group:default/"; "")) \(.value)") | join(", ")' "$out/db.json")"
point 6 ok "db is a Potential SPOF: blast radius 5, an upper bound over declared dependencies, over 4 systems and 4 owners"

# --- Point 7: the dossier --------------------------------------------------------------------

section "A dossier, as Markdown and as JSON"
show db.md 24 dossier resource:default/db --snapshot "$shared" --format md
for heading in '## Why' '## Impact, upper bound over declared dependencies' '## Exposure' \
  '## Surfaces to probe' '## Investigation questions' '## Unknowns' '## Confidence'; do
  grep -qxF "$heading" "$out/db.md" || fail "the Markdown dossier has the section $heading"
done
has db.json "the dossier holds its sections" \
  '. as $dossier | (["why", "impact", "exposure", "surfaces", "questions", "unknowns", "confidence"] | all(.[]; . as $section | $dossier | has($section))) and (.questions | length) > 0 and (.unknowns | length) > 0 and (.confidence.level | type) == "string"'
has db.json "the dossier of db names it as a shared resource" \
  '.surfaces.resources[] | select(.resource == "resource:default/db") | .shared == true and .requiredBy.count == 4'
self="$(ingest self self-consumption)"
run api.json dossier api:default/own-api --snapshot "$self" --format json
has api.json "the dossier of an API lists its operations and its consumers" \
  '.surfaces.apis[] | select(.isTarget) | .operations.count == 1 and (.operations.operations[0] | has("method") and has("path")) and .consumers.count == 2'
point 7 ok "the dossier of db in Markdown and JSON: shared resource, $(jq -r '.questions | length' "$out/db.json") questions, $(jq -r '.unknowns | length' "$out/db.json") unknowns, confidence $(jq -r '.confidence.level' "$out/db.json"); the dossier of an API (own-api of self-consumption): its operation and its 2 consumers"

# --- Point 8: what-if ------------------------------------------------------------------------

section "What-if: the declared graph without db"
files_before="$(cd "$data/snapshots" && sha256sum -- *.json)"
show whatif 0 whatif --remove resource:default/db --snapshot "$shared"
sed -n '/^Removed$/,/^Islands$/p' "$out/whatif" | sed '$d' | cut -c1-110 | sed 's/^/    /'
run whatif.json whatif --remove resource:default/db --snapshot "$shared" --format json
has whatif.json "the what-if gives the nodes that lose a declared dependency, and the islands before and after" \
  '.data | .impact.count == 5 and (.impact.qualifier | startswith("upper bound")) and (.islands | has("before") and has("after")) and (.cycles | has("before") and has("after")) and .removed.nodes[0].ref == "resource:default/db"'
has whatif.json "the what-if answers from the snapshot it was asked about" ".snapshot.id == \"$shared\""
files_after="$(cd "$data/snapshots" && sha256sum -- *.json)"
[[ "$files_before" == "$files_after" ]] || fail "a what-if changes no snapshot file"
[[ "$(sha256sum "$snapshot_file" | cut -d' ' -f1)" == "$stored_before" ]] ||
  fail "the snapshot file is the bytes the first ingest stored"
point 8 ok "without db, 5 nodes lose a declared dependency (an upper bound); islands and cycles before and after; no snapshot file changed by a byte"

# --- Diff ------------------------------------------------------------------------------------

section "Diff of two snapshots"
chain="$(ingest chain linear-chain)"
diamond="$(ingest diamond diamond)"
show diff 0 diff "$chain" "$diamond"
sed -n '/^Records/,/^$/p' "$out/diff" | sed 's/^/    /'
run diff.json diff "$chain" "$diamond" --format json
has diff.json "the diff counts the nodes added and removed" \
  '.data | .sameSnapshot == false and (.nodes.added | length) > 0 and (.nodes.removed | length) > 0'
echo "also             ok       diff of linear-chain and diamond: $(jq -r '.data.nodes | "\(.added | length) nodes added, \(.removed | length) removed"' "$out/diff.json")"

# --- Point 9: determinism --------------------------------------------------------------------

section "The same bytes twice"
identical=0
same() {
  local name="$1"
  shift
  run "$name.1" "$@"
  run "$name.2" "$@"
  cmp -s "$out/$name.1" "$out/$name.2" || fail "target $* prints the same bytes twice"
  identical=$((identical + 1))
}
same twice-coverage coverage --snapshot "$shared" --format json
same twice-targets targets --snapshot "$shared" --format json
same twice-dossier-json dossier resource:default/db --snapshot "$shared" --format json
same twice-dossier-md dossier resource:default/db --snapshot "$shared" --format md
same twice-whatif whatif --remove resource:default/db --snapshot "$shared" --recompute-betweenness --format json
same twice-diff diff "$chain" "$diamond" --format json
run threads-1 targets --snapshot "$shared" --format json --threads 1
run threads-4 targets --snapshot "$shared" --format json --threads 4
cmp -s "$out/threads-1" "$out/threads-4" || fail "targets prints the same bytes on one thread and on four"
echo "    sha256 of \`target targets --format json\`: $(sha256sum "$out/twice-targets.1" | cut -c1-16)... twice, and on 1 and 4 threads"
point 9 ok "$identical commands run twice print the same bytes; targets prints the same bytes on 1 and on 4 threads"

# --- Point 11: the baseline (point 10 needs the service, below) -------------------------------

baseline="$repo/docs/studies/performance-baseline.md"
bench="$repo/docs/studies/performance-baseline/bench.txt"
baseline_point() {
  [[ -s "$baseline" && -s "$bench" ]] || fail "the performance baseline is recorded" "$baseline" "$bench"
  local wall
  wall="$(sed -n 's/^targets\.threads=1 wall_ms=\([0-9.]*\) .*/\1/p' "$bench")"
  [[ -n "$wall" ]] || fail "the recorded run of the benchmark has the measure targets.threads=1"
  point 11 ok "the performance baseline is recorded (docs/studies/performance-baseline.md): \`targets\` at 10,000 entities in $wall ms on one thread; read from the committed run, \`mise run bench\` measures again"
}

if [[ -n "$no_serve" ]]; then
  section "The service and the plugin"
  echo "    not started: --no-serve"
  point 10 "not run" "the Targets view and the Topology Explorer through the proxy: \`mise run demo\` without --no-serve opens them, \`mise run e2e\` drives them in Chromium"
  baseline_point
  section "Summary"
  printf '%s\n' "${lines[@]}" | sort -k2,2n
  exit 0
fi

# --- Point 10: the service, the proxy and the plugin ------------------------------------------

section "The service and the Backstage test application"
for tool in curl node yarn setsid; do
  command -v "$tool" >/dev/null || fail "$tool is on PATH" "needed for the service part; --no-serve stops before it"
done
[[ -d "$repo/node_modules/@backstage" ]] ||
  fail "the workspace is installed" "run \`mise run backstage\` first, or pass --no-serve"
for address in "$backend" "$service"; do
  if listening "$address"; then fail "$address is free" "something already listens there: stop it first"; fi
done

# Throwaway tokens, new at every run: in no file, and never printed.
api_token="demo-api-$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"
catalog_token="demo-catalog-$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"

# The service serves the latest snapshot of its data directory: one that holds the
# shared-database fixture only.
"$target_bin" ingest --from-file "$repo/fixtures/shared-database" --data-dir "$work/served" >/dev/null
started=1
TARGET_API_TOKEN="$api_token" "$target_bin" serve --listen "127.0.0.1:$port" --data-dir "$work/served" \
  2>"$work/serve.log" &
serve_pid=$!
for _ in $(seq 50); do
  curl --silent --fail --max-time 2 "$service/readyz" >/dev/null 2>&1 && break
  kill -0 "$serve_pid" 2>/dev/null || fail "target serve starts" "$(grep -vF -e "$api_token" "$work/serve.log" | tail -n 5)"
  sleep 0.2
done
curl --silent --fail --max-time 2 "$service/readyz" >/dev/null || fail "target serve is ready on $service"
echo "    target serve is ready on $service, on the shared-database fixture"

echo "    building the test application, then starting its backend: about a minute"
(cd "$repo/backstage" && yarn build) >"$work/build.log" 2>&1 ||
  fail "the application builds" "$(tail -n 20 "$work/build.log")"
(cd "$repo/backstage" &&
  TARGET_CATALOG_TOKEN="$catalog_token" TARGET_API_TOKEN="$api_token" TARGET_URL="$service" \
    exec setsid yarn start) >"$work/backend.log" 2>&1 &
backend_pgid=$!

backend_log() { tail -n 20 "$work/backend.log" | grep -vF -e "$api_token" -e "$catalog_token" || true; }
expected="$(cd "$repo/backstage" && node "$here/live_test_expected.js" app-config.yaml catalog/*.yaml |
  jq -r '.entities + .locations')"
catalog_entities() {
  curl --silent --fail --max-time 10 --header @- \
    "$backend/api/catalog/entities/by-query?limit=500&fields=kind,metadata.name,relations" \
    <<<"Authorization: Bearer $catalog_token" 2>/dev/null || true
}
deadline=$((SECONDS + start_timeout))
previous=""
stable=0
while :; do
  ((SECONDS < deadline)) ||
    fail "the backend starts" "after ${start_timeout} s its catalog did not hold $expected stable entities; the end of its log:" "$(backend_log)"
  if ! kill -0 "$backend_pgid" 2>/dev/null; then
    backend_pgid=""
    fail "the backend starts" "it exited; the end of its log:" "$(backend_log)"
  fi
  seen="$(catalog_entities | jq -c '[.items[] | {kind, name: .metadata.name, relations: (.relations // [] | length)}] | sort_by(.kind, .name)' 2>/dev/null || true)"
  if [[ -n "$seen" && "$(jq 'length' <<<"$seen")" == "$expected" && "$seen" == "$previous" ]]; then
    stable=$((stable + 1))
    if ((stable >= 3)); then break; fi
  else
    stable=0
  fi
  previous="$seen"
  sleep 1
done
echo "    the backend serves the application and the $expected entities of backstage/catalog"

# Point 1 again, from a catalog API: the catalog of the test application, read twice.
catalog_ingest() {
  TARGET_CATALOG_TOKEN="$catalog_token" "$target_bin" ingest --catalog-url "$backend" \
    --data-dir "$work/catalog-data" >"$out/$1" 2>"$out/$1.stderr" ||
    fail "the catalog of the application is ingested" "$(grep -vF -e "$catalog_token" "$out/$1.stderr")"
  sed -n '1s/^snapshot //p' "$out/$1"
}
live_1="$(catalog_ingest live-1)"
live_2="$(catalog_ingest live-2)"
[[ -n "$live_1" && "$live_1" == "$live_2" ]] ||
  fail "two ingests of the catalog of the application give one snapshot" "${live_1:-none} then ${live_2:-none}"
grep -q '^status: already stored' "$out/live-2" ||
  fail "the second ingest of the catalog finds the snapshot stored" "$(sed -n 2p "$out/live-2")"
point 1 ok "ingestion is idempotent: two runs of a fixture read from its file, one snapshot ${shared:0:12}; two runs over the catalog API of the test application, one snapshot ${live_1:0:12} ($expected entities, less than one page: \`mise run live-test\` reads several)"

# The proxy, before the browser.
proxy="$backend/api/proxy/target"
status_of() { curl --silent --output /dev/null --max-time 10 --write-out '%{http_code}' "$@"; }
[[ "$(status_of "$proxy/api/v1/targets")" == 401 ]] ||
  fail "the proxy refuses a request without a Backstage credential"
guest="$(curl --silent --fail --max-time 10 -X POST "$backend/api/auth/guest/refresh" | jq -r '.backstageIdentity.token')"
[[ -n "$guest" && "$guest" != null ]] || fail "the backend gives a guest a credential"
first="$(curl --silent --fail --max-time 10 --header @- "$proxy/api/v1/targets?limit=1" <<<"Authorization: Bearer $guest" |
  jq -r '.data.targets[0] | "\(.ref) \(.blastRadius.count)"')"
[[ "$first" == "resource:default/db 5" ]] ||
  fail "the proxy forwards a GET to target serve" "first target: ${first:-none}"
refused="$(status_of -X POST --header @- "$proxy/api/v1/whatif?remove=resource:default/db" <<<"Authorization: Bearer $guest")"
[[ "$refused" == 404 ]] || fail "the proxy refuses a POST" "status $refused"
[[ "$(status_of "$backend/target")" == 200 ]] || fail "the application serves the page of the plugin"
methods="$(jq -rR 'fromjson? | select(.message == "request") | .method' "$work/serve.log" | sort -u | tr '\n' ' ')"
[[ "$methods" == "GET " ]] || fail "target serve saw GET requests only" "methods in its log: ${methods:-none}"
if grep -qF -e "$api_token" -e "$catalog_token" "$work/serve.log" "$work/backend.log" "$out"/*; then
  fail "the tokens are in no log and no output of the demo"
fi
echo "    through $proxy: 401 without a Backstage credential; with a guest's, db first, blast radius 5; a POST is 404"
point 10 ok "the proxy of Backstage forwards GET only to target serve (a POST is 404, the service saw GET only); the page of the plugin answers at http://localhost:7007/target, where the Targets view and the Topology Explorer are for the eye, and \`mise run e2e\` drives them in Chromium"
baseline_point

section "Summary"
printf '%s\n' "${lines[@]}" | sort -k2,2n

cat <<TEXT

Open  http://localhost:7007/target  and select Enter to come in as a guest.

  Targets            the navigation entry TARGET: the 10 targets of shared-database, db first
  A dossier          select the name db; "Run the what-if" is at its end
  Topology Explorer  "Open in the Topology Explorer" in the dossier, or the second tab

docs/demo.md, "Slice 4", says what to look at. Ctrl-C stops the service and the application.
TEXT

waiting=1
# The backend ends on Ctrl-C, or by itself: either way the demo is over.
wait "$backend_pgid" || true
backend_pgid=""
