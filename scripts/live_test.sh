#!/usr/bin/env bash
# The live test of Slice 1: `target ingest` and `target coverage` against the Backstage
# test application of backstage/, a real catalog backend (risk R24 of docs/explanation/risks.md).
#
#   scripts/live_test.sh        or: mise run live-test
#
# It builds the `target` binary, starts the backend of backstage/ on 127.0.0.1:7007 with a
# throwaway token, and checks:
#
#   1. two ingests of the unchanged catalog print one snapshot id, and the second reports
#      the snapshot as already stored;
#   2. after a restart of the backend (SQLite in memory: every entity gets a new uid) a
#      third ingest prints the same id;
#   3. `target coverage --format json` states what backstage/catalog/*.yaml declares:
#      entities by kind, the excluded `library` component, the dangling relation, the API
#      with several declared providers. The expectations are computed from the YAML files;
#   4. without a token, and with a token the backend refuses, the ingest exits 1, says why
#      and writes no snapshot; the token occurs in no output and in no file of the data
#      directory.
#
# It prints one line per check and stops at the first that fails. The backend it started is
# always stopped, and everything it writes is in a temporary directory removed at the end
# (LIVE_TEST_KEEP=1 keeps it, to read the logs).
#
# Needs: the dependencies and the build of backstage/ (`mise run backstage`), cargo, node,
# jq, curl, setsid. Not part of `mise run check`.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(dirname "$here")"
url="http://127.0.0.1:7007"
by_query="$url/api/catalog/entities/by-query"
start_timeout="${LIVE_TEST_START_TIMEOUT:-240}" # seconds, for one start of the backend

work="$(mktemp -d "${TMPDIR:-/tmp}/target-live-test.XXXXXX")"
backend_pgid=""
checks=0

stop_backend() {
  [[ -n "$backend_pgid" ]] || return 0
  # `yarn start` is a chain of processes, the backend itself in a group of its own: the
  # signal goes to the group this script made, and backstage-cli passes it on.
  kill -TERM -- "-$backend_pgid" 2>/dev/null || true
  for _ in $(seq 30); do
    if ! listening; then
      backend_pgid=""
      return 0
    fi
    sleep 1
  done
  kill -KILL -- "-$backend_pgid" 2>/dev/null || true
  backend_pgid=""
  echo "live-test: the backend still answered on $url 30 s after SIGTERM" >&2
  return 1
}

cleanup() {
  status=$?
  trap - EXIT INT TERM
  stop_backend || status=1
  if [[ "${LIVE_TEST_KEEP:-}" == 1 ]]; then
    echo "live-test: kept $work" >&2
  else
    rm -rf "$work"
  fi
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

ok() {
  checks=$((checks + 1))
  echo "ok   $checks - $1"
}

fail() {
  echo "FAIL $((checks + 1)) - $1" >&2
  shift
  # What was seen, for the reader of the log. Never the token.
  for line in "$@"; do echo "       $line" >&2; done
  exit 1
}

# Whether anything accepts connections on the backend's port.
listening() {
  local refused=0
  curl --silent --output /dev/null --max-time 2 "$url/" 2>/dev/null || refused=$?
  # 7: the connection was refused. Any answer, and a timeout too, is a listener.
  [[ "$refused" -ne 7 ]]
}

# The catalog as the token sees it: one JSON document, or nothing while it cannot be read.
catalog() {
  curl --silent --fail --max-time 10 --header @"$work/auth-header" \
    "$by_query?limit=500&fields=kind,metadata.name,metadata.namespace,metadata.uid,metadata.etag,relations" \
    2>/dev/null || true
}

# Starts the backend and waits until the catalog holds every entity of the example files
# and has stopped changing: the entities of a location arrive one by one, and their
# relations after them.
start_backend() {
  local log="$work/backend-$1.log" expected seen previous="" stable=0 deadline
  expected="$(jq -r '.entities + .locations' "$work/expected.json")"
  if listening; then
    fail "nothing else listens on $url" "a process this script did not start answers there: stop it first"
  fi
  (cd "$repo/backstage" && TARGET_CATALOG_TOKEN="$token" exec setsid yarn start) >"$log" 2>&1 &
  backend_pgid=$!
  deadline=$((SECONDS + start_timeout))
  while ((SECONDS < deadline)); do
    if ! kill -0 "$backend_pgid" 2>/dev/null; then
      backend_pgid=""
      fail "the backend starts ($1)" "it exited; the end of its log:" "$(tail -n 20 "$log" | grep -vF -- "$token")"
    fi
    seen="$(catalog | jq -c '[.items[] | {kind, name: .metadata.name, etag: .metadata.etag, relations: (.relations // [] | length)}] | sort_by(.kind, .name)' 2>/dev/null || true)"
    if [[ -n "$seen" && "$(jq 'length' <<<"$seen")" == "$expected" && "$seen" == "$previous" ]]; then
      stable=$((stable + 1))
      # Unchanged over five seconds.
      if ((stable >= 5)); then return 0; fi
    else
      stable=0
    fi
    previous="$seen"
    sleep 1
  done
  fail "the backend starts ($1)" \
    "after ${start_timeout} s the catalog did not hold $expected stable entities; the end of its log:" \
    "$(tail -n 20 "$log" | grep -vF -- "$token")"
}

# The uid the catalog gives one entity: new at every start of an in-memory backend.
uid_of() {
  catalog | jq -r --arg name "$1" '.items[] | select(.metadata.name == $name) | .metadata.uid'
}

# Runs `target` with the given name for its output files; the exit status is in $status.
run_target() {
  local name="$1"
  shift
  status=0
  "$target_bin" "$@" >"$work/out/$name.stdout" 2>"$work/out/$name.stderr" || status=$?
}

snapshot_id() {
  sed -n '1s/^snapshot \([0-9a-f]\{64\}\)$/\1/p' "$work/out/$1.stdout"
}

# How many snapshot files a data directory holds.
snapshots_in() {
  if [[ -d "$1/snapshots" ]]; then
    find "$1/snapshots" -type f | wc -l | tr -d ' '
  else
    echo 0
  fi
}

# --- Preparation ---------------------------------------------------------------------------

for tool in cargo node yarn jq curl setsid; do
  command -v "$tool" >/dev/null || {
    echo "live-test: $tool is not on PATH" >&2
    exit 1
  }
done
if [[ ! -d "$repo/node_modules" || ! -d "$repo/backstage/packages/app/dist" ]]; then
  echo "live-test: backstage/ is not installed and built: run \`mise run backstage\` first" >&2
  exit 1
fi

mkdir -p "$work/out"
data="$work/data"

# A throwaway token, new at every run, kept in memory and in the temporary directory only.
token="live-$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"
(umask 077 && printf 'Authorization: Bearer %s\n' "$token" >"$work/auth-header")

# What the example catalog declares, read from its files and from nothing else.
(cd "$repo/backstage" && node "$here/live_test_expected.js" app-config.yaml catalog/*.yaml) \
  >"$work/expected.json"

(cd "$repo" && cargo build --locked --quiet -p target-cli)
target_bin="$(cd "$repo" && cargo metadata --locked --format-version 1 --no-deps | jq -r '.target_directory')/debug/target"
[[ -x "$target_bin" ]] || {
  echo "live-test: no binary at $target_bin" >&2
  exit 1
}

# --- 1. Two ingests, one id ----------------------------------------------------------------

start_backend first
uid_before="$(uid_of orders-service)"
ok "the backend serves the $(jq -r '.entities' "$work/expected.json") entities of backstage/catalog and $(jq -r '.locations' "$work/expected.json") locations"

export TARGET_CATALOG_TOKEN="$token"

run_target ingest-1 ingest --catalog-url "$url" --data-dir "$data" --verbose
id1="$(snapshot_id ingest-1)"
if [[ "$status" != 0 || -z "$id1" ]]; then
  fail "the first ingest stores a snapshot" "exit status $status" "$(cat "$work/out/ingest-1.stderr")"
fi
grep -qx 'status: stored' "$work/out/ingest-1.stdout" ||
  fail "the first ingest stores a snapshot" "$(sed -n 2p "$work/out/ingest-1.stdout")"
grep -qx 'drift: none seen' "$work/out/ingest-1.stdout" ||
  fail "the first ingest stores a snapshot" "$(grep '^drift' "$work/out/ingest-1.stdout")"
ok "the first ingest stores snapshot $id1"

run_target ingest-2 ingest --catalog-url "$url" --data-dir "$data" --verbose
id2="$(snapshot_id ingest-2)"
if [[ "$status" != 0 || "$id2" != "$id1" ]]; then
  fail "the second ingest prints the same id" "exit status $status, id ${id2:-none}" "$(cat "$work/out/ingest-2.stderr")"
fi
ok "the second ingest prints the same id"
grep -q '^status: already stored' "$work/out/ingest-2.stdout" ||
  fail "the second ingest reports the snapshot as already stored" "$(sed -n 2p "$work/out/ingest-2.stdout")"
ok "the second ingest reports the snapshot as already stored"

# --- 2. Restart, same id -------------------------------------------------------------------

stop_backend
start_backend second
uid_after="$(uid_of orders-service)"
if [[ -z "$uid_before" || -z "$uid_after" || "$uid_before" == "$uid_after" ]]; then
  fail "the restarted backend gives the entities new uids" "before: ${uid_before:-none}" "after: ${uid_after:-none}"
fi
ok "the restarted backend gives the entities new uids"

run_target ingest-3 ingest --catalog-url "$url" --data-dir "$data" --verbose
id3="$(snapshot_id ingest-3)"
if [[ "$status" != 0 || "$id3" != "$id1" ]]; then
  fail "the ingest after the restart prints the same id" "exit status $status, id ${id3:-none}" "$(cat "$work/out/ingest-3.stderr")"
fi
ok "the ingest after the restart prints the same id"
[[ "$(snapshots_in "$data")" == 1 ]] ||
  fail "the data directory holds one snapshot after three ingests" "it holds $(snapshots_in "$data")"
ok "the data directory holds one snapshot after three ingests"

# --- 3. Coverage states what the files declare ---------------------------------------------

run_target coverage coverage --data-dir "$data" --format json
[[ "$status" == 0 ]] || fail "target coverage --format json succeeds" "exit status $status" "$(cat "$work/out/coverage.stderr")"
coverage="$work/out/coverage.stdout"

# Compares one value of the coverage report with one value computed from the files.
same() {
  local what="$1" from_report="$2" from_files="$3" got want
  got="$(jq -cS "$from_report" "$coverage")"
  want="$(jq -cS "$from_files" "$work/expected.json")"
  [[ "$got" == "$want" ]] || fail "coverage: $what" "report: $got" "files:  $want"
  ok "coverage: $what"
}

same "the report is of the ingested snapshot" '.snapshot.id' "\"$id1\""
same "entities declared, by kind" \
  '[.data.entities.kinds[] | {(.kind): .declared}] | add' \
  '.byKind + {location: .locations}'
same "entities in the snapshot, by kind" \
  '[.data.entities.kinds[] | select(.ingested) | {(.kind): .inSnapshot}] | add' \
  '.byKind'
same "the location entities are counted and not ingested" \
  '[.data.entities.kinds[] | select(.ingested | not) | .kind]' '["location"]'
same "the library component is excluded and named" \
  '[.data.typeFilter[] | select(.type == "library") | .entities[].ref]' '.libraries'
same "the excluded types and their counts are stated" \
  '.analysis | {excludedTypes, excludedCounts}' \
  '{excludedTypes: ["library"], excludedCounts: {library: (.libraries | length)}}'
same "the dangling relation is a finding" \
  '[.data.findings[] | select(.kind == "dangling") | .findings[] | "\(.subject) \(.detail | split(":")[0:2] | join(":"))"]' \
  '[.dangling[] | "\(.source) \(.relation) \(.target)"]'
same "no other relation is dangling" \
  '.data.findings[] | select(.kind == "dangling") | .count' '.dangling | length'
same "the API with several declared providers is reported with them" \
  '[.data.apis.withSeveralProviders.apis[] | {ref, providers}]' '.severalProviders'
same "it is a multi-provider-api finding" \
  '[.data.findings[] | select(.kind == "multi-provider-api") | .findings[].subject]' \
  '[.severalProviders[].ref]'

# --- 4. The token ---------------------------------------------------------------------------

no_token="$work/data-no-token"
status=0
env -u TARGET_CATALOG_TOKEN "$target_bin" ingest --catalog-url "$url" --data-dir "$no_token" \
  >"$work/out/no-token.stdout" 2>"$work/out/no-token.stderr" || status=$?
[[ "$status" == 1 ]] || fail "without a token the ingest exits 1" "exit status $status"
grep -q 'TARGET_CATALOG_TOKEN' "$work/out/no-token.stderr" ||
  fail "without a token the ingest names TARGET_CATALOG_TOKEN" "$(cat "$work/out/no-token.stderr")"
[[ "$(snapshots_in "$no_token")" == 0 && ! -e "$no_token/latest" ]] ||
  fail "without a token the ingest writes no snapshot" "$(find "$no_token" -type f)"
ok "without a token the ingest exits 1, names TARGET_CATALOG_TOKEN and writes no snapshot"

refused="$work/data-refused"
status=0
TARGET_CATALOG_TOKEN="refused-$token" "$target_bin" ingest --catalog-url "$url" --data-dir "$refused" --verbose \
  >"$work/out/refused.stdout" 2>"$work/out/refused.stderr" || status=$?
[[ "$status" == 1 ]] || fail "with a token the backend refuses the ingest exits 1" "exit status $status"
grep -q 'answered 401' "$work/out/refused.stderr" ||
  fail "with a token the backend refuses the ingest states the 401" "$(grep -vF "$token" "$work/out/refused.stderr" || true)"
[[ "$(snapshots_in "$refused")" == 0 && ! -e "$refused/latest" ]] ||
  fail "with a token the backend refuses the ingest writes no snapshot" "$(find "$refused" -type f)"
ok "with a token the backend refuses the ingest exits 1, states the 401 and writes no snapshot"

# The token of the successful runs, and the refused one that contains it: in no output
# stream of any run above, and in no byte of any data directory.
leaks="$(grep -rlF -- "$token" "$work/out" "$data" "$no_token" "$refused" 2>/dev/null || true)"
[[ -z "$leaks" ]] || fail "the token occurs in no output and in no file of the data directory" "found in:" "$leaks"
ok "the token occurs in no output and in no file of the data directory"

stop_backend
ok "the backend is stopped"
echo "live-test: $checks checks passed against Backstage at $url, snapshot $id1"
