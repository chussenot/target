#!/usr/bin/env bash
# The end-to-end browser test: Chromium drives the plugin of
# plugins/backstage-plugin-target in the Backstage test application, which reaches a real
# `target serve` through its proxy (spec topology-visualization; docs/reference/harness.md, "End-to-end
# browser test").
#
#   scripts/e2e.sh [arguments of `playwright test`]        or: mise run e2e
#
# It builds the `target` binary and the application, ingests the catalogs the tests serve
# into a temporary directory, starts the backend of backstage/ on 127.0.0.1:7007 with tokens
# generated for the run, and runs the Playwright tests of e2e/. The tests start and stop
# `target serve` themselves, on 127.0.0.1:${E2E_TARGET_PORT:-8792}: one of them needs it
# down, one with a token the proxy does not send, two on a snapshot it no longer holds, and
# those of the Experiments section with a proposals directory.
#
# After the tests it reads the logs: `target serve` and the proxy saw GET only, and the
# TARGET token is in no log and no output of the run. It also compares the proposals directory
# with what it was before the first test.
#
# Every process started here or by the tests is stopped on every exit, and the script checks
# that none is left and that both ports are free. Everything it writes is in a temporary
# directory removed at the end (E2E_KEEP=1 keeps it, to read the logs).
#
# Needs: the dependencies of the workspace (`mise run backstage` once), Chromium for the
# pinned Playwright (`yarn playwright install --with-deps chromium` where it is not
# installed), cargo, node, yarn, jq, curl, setsid, pgrep. Not part of `mise run check`.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(dirname "$here")"
backend="http://127.0.0.1:7007" # backend.listen of backstage/app-config.yaml
port="${E2E_TARGET_PORT:-8792}"
service="http://127.0.0.1:$port"
start_timeout="${E2E_START_TIMEOUT:-240}" # seconds, for the start of the backend

work="$(mktemp -d "${TMPDIR:-/tmp}/target-e2e.XXXXXX")"
backend_pgid=""
tests_pgid=""
checks=0

# Whether anything accepts connections at an address.
listening() {
  local refused=0
  curl --silent --output /dev/null --max-time 2 "$1/" 2>/dev/null || refused=$?
  # 7: the connection was refused. Any answer, and a timeout too, is a listener.
  [[ "$refused" -ne 7 ]]
}

# Sends a signal to a process group this script made, and waits until `$3` says it is gone.
stop_group() {
  local pgid="$1" what="$2" gone="$3"
  kill -TERM -- "-$pgid" 2>/dev/null || true
  for _ in $(seq 30); do
    if "$gone"; then return 0; fi
    sleep 1
  done
  kill -KILL -- "-$pgid" 2>/dev/null || true
  echo "e2e: $what was still there 30 s after SIGTERM" >&2
  return 1
}

backend_gone() { ! listening "$backend"; }
tests_gone() { ! kill -0 -- "-$tests_pgid" 2>/dev/null; }

# The processes whose command line names the temporary directory: `target serve` by its data
# directory, Chromium by its profile, which Playwright makes under the TMPDIR it is given.
of_this_run() { pgrep -f -- "$work" || true; }

cleanup() {
  status=$?
  trap - EXIT INT TERM
  if [[ -n "$tests_pgid" ]]; then stop_group "$tests_pgid" "the test runner" tests_gone || status=1; fi
  # `target serve` is a child of the test runner, which stops it; one that outlived the
  # runner is stopped here.
  if [[ -f "$work/serve.pids" ]]; then
    while read -r pid; do kill -TERM "$pid" 2>/dev/null || true; done <"$work/serve.pids"
  fi
  if [[ -n "$backend_pgid" ]]; then stop_group "$backend_pgid" "the backend" backend_gone || status=1; fi
  for _ in $(seq 10); do
    [[ -z "$(of_this_run)" ]] && break
    sleep 1
  done
  left="$(of_this_run)"
  if [[ -n "$left" ]]; then
    echo "e2e: processes of this run were still alive and were killed:" >&2
    # shellcheck disable=SC2086 # a list of process ids
    ps -o pid=,comm= -p $left >&2 || true
    # shellcheck disable=SC2086
    kill -KILL $left 2>/dev/null || true
    status=1
  fi
  for address in "$backend" "$service"; do
    if [[ -n "$started" ]] && listening "$address"; then
      echo "e2e: something still listens on $address" >&2
      status=1
    fi
  done
  if [[ -n "$started" && "$status" == 0 ]]; then
    echo "e2e: every process of the run is stopped; $backend and $service are free"
  fi
  if [[ "${E2E_KEEP:-}" == 1 ]]; then
    echo "e2e: kept $work" >&2
  else
    rm -rf "$work"
  fi
  exit "$status"
}
# Set once this script has started a process: before that, a listener is someone else's.
started=""
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

ok() {
  checks=$((checks + 1))
  echo "ok   $checks - $1"
}

fail() {
  echo "FAIL - $1" >&2
  shift
  # What was seen, for the reader of the log. Never a token.
  for line in "$@"; do echo "       $line" >&2; done
  exit 1
}

# --- Preparation ---------------------------------------------------------------------------

for tool in cargo node yarn jq curl setsid pgrep; do
  command -v "$tool" >/dev/null || {
    echo "e2e: $tool is not on PATH" >&2
    exit 1
  }
done
if [[ ! -d "$repo/node_modules/@playwright/test" ]]; then
  echo "e2e: the workspace is not installed: run \`mise run backstage\` first" >&2
  exit 1
fi
for address in "$backend" "$service"; do
  if listening "$address"; then
    echo "e2e: something already listens on $address: stop it first" >&2
    exit 1
  fi
done

mkdir -p "$work/logs" "$work/data" "$work/tmp"

# Throwaway tokens, new at every run, in memory and in the environment of the processes that
# need them: in no file, and never printed.
api_token="e2e-api-$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"
catalog_token="e2e-catalog-$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"

# The tests are type-checked before anything is started.
(cd "$repo/backstage" && yarn tsc --project ../e2e/tsconfig.json)

(cd "$repo" && cargo build --locked --quiet -p target-cli)
target_bin="$(cd "$repo" && cargo metadata --locked --format-version 1 --no-deps | jq -r '.target_directory')/debug/target"
[[ -x "$target_bin" ]] || fail "no binary at $target_bin"

# The backend serves the application as it is built when it starts: build it from the
# plugin as it is now, so that the browser never runs an older plugin.
(cd "$repo/backstage" && yarn build) >"$work/logs/build.log" 2>&1 ||
  fail "the application builds" "$(tail -n 20 "$work/logs/build.log")"

# The catalogs the tests serve, one data directory each:
#   shared-database        the fixture, as it is;
#   shared-database-next   the same catalog one entity later, as a refresh would find it;
#   generated              200 generated entities (fixtures/README.md), more targets than a page;
#   workload-hints         the fixture, for the Experiments section.
ingest() {
  "$target_bin" ingest --from-file "$2" --data-dir "$work/data/$1" >"$work/logs/ingest-$1.log" 2>&1 ||
    fail "the catalog of $1 is ingested" "$(cat "$work/logs/ingest-$1.log")"
}
ingest shared-database "$repo/fixtures/backstage/shared-database"
mkdir "$work/shared-database-next"
cp "$repo/fixtures/backstage/shared-database/entities.yaml" "$work/shared-database-next/entities.yaml"
cat >>"$work/shared-database-next/entities.yaml" <<'YAML'
---
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: e2e-added
  namespace: default
spec:
  type: service
YAML
ingest shared-database-next "$work/shared-database-next"
(cd "$repo" && cargo run --locked --quiet -p target-fixtures --bin generated-large -- \
  --entities 200 "$work/generated-catalog") >/dev/null
ingest generated "$work/generated-catalog"
ingest workload-hints "$repo/fixtures/backstage/workload-hints"
ok "four catalogs are ingested, one data directory each"

# The proposals directory the Experiments section is read from: a copy, so that a write would
# never reach the fixture. What it holds is written down before the tests, and compared after.
cp -R "$repo/fixtures/directories/stored" "$work/stored"
# Every entry with its type and its times, the directory itself included: a file made and
# removed again leaves its mark there. Then the bytes of every file.
listing() {
  (cd "$work/stored" &&
    find . -printf '%y %s %T@ %p\n' | LC_ALL=C sort -k 4 &&
    find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum)
}
listing >"$work/stored.before"

# --- The backend ---------------------------------------------------------------------------

# What the example catalog declares, to know when the backend holds all of it.
expected="$(cd "$repo/backstage" && node "$here/live_test_expected.js" app-config.yaml catalog/*.yaml |
  jq -r '.entities + .locations')"

started=1
(cd "$repo/backstage" &&
  TARGET_CATALOG_TOKEN="$catalog_token" TARGET_API_TOKEN="$api_token" TARGET_URL="$service" \
    exec setsid yarn start) >"$work/logs/backend.log" 2>&1 &
backend_pgid=$!

# The entities of the catalog, as the ingest token reads them; nothing while it cannot.
catalog_entities() {
  curl --silent --fail --max-time 10 --header @- \
    "$backend/api/catalog/entities/by-query?limit=500&fields=kind,metadata.name,relations" \
    <<<"Authorization: Bearer $catalog_token" 2>/dev/null || true
}

deadline=$((SECONDS + start_timeout))
previous=""
stable=0
while :; do
  if ((SECONDS >= deadline)); then
    fail "the backend starts" "after ${start_timeout} s the catalog did not hold $expected stable entities; the end of its log:" \
      "$(tail -n 20 "$work/logs/backend.log" | grep -vF -e "$api_token" -e "$catalog_token")"
  fi
  if ! kill -0 "$backend_pgid" 2>/dev/null; then
    backend_pgid=""
    fail "the backend starts" "it exited; the end of its log:" \
      "$(tail -n 20 "$work/logs/backend.log" | grep -vF -e "$api_token" -e "$catalog_token")"
  fi
  seen="$(catalog_entities | jq -c '[.items[] | {kind, name: .metadata.name, relations: (.relations // [] | length)}] | sort_by(.kind, .name)' 2>/dev/null || true)"
  if [[ -n "$seen" && "$(jq 'length' <<<"$seen")" == "$expected" && "$seen" == "$previous" ]]; then
    stable=$((stable + 1))
    # Unchanged over three seconds.
    if ((stable >= 3)); then break; fi
  else
    stable=0
  fi
  previous="$seen"
  sleep 1
done
ok "the backend serves the application and the $expected entities of backstage/catalog"

# The catalog of the application itself, read as `target ingest` reads it: the snapshot whose
# entities have a page in this Backstage, for the links from a dossier to the catalog.
TARGET_CATALOG_TOKEN="$catalog_token" "$target_bin" ingest --catalog-url "$backend" \
  --data-dir "$work/data/backstage-catalog" >"$work/logs/ingest-backstage-catalog.log" 2>&1 ||
  fail "the catalog of the application is ingested" \
    "$(grep -vF -e "$catalog_token" "$work/logs/ingest-backstage-catalog.log")"
ok "the catalog of the application is ingested"

# --- The tests -----------------------------------------------------------------------------

# In a session of its own: one signal reaches the runner, `target serve` and the browser.
# TMPDIR puts the browser's profile under the temporary directory of the run.
(cd "$repo" &&
  TMPDIR="$work/tmp" \
    E2E_WORK="$work" E2E_TARGET_BIN="$target_bin" E2E_TARGET_PORT="$port" E2E_API_TOKEN="$api_token" \
    exec setsid yarn playwright test --config e2e/playwright.config.ts --trace off "$@") \
  > >(tee "$work/logs/playwright.log") 2>&1 &
tests_pgid=$!
tests_status=0
wait "$tests_pgid" || tests_status=$?
if tests_gone; then tests_pgid=""; fi
[[ "$tests_status" == 0 ]] || fail "the browser tests pass" "playwright exited with status $tests_status"
ok "the browser tests pass"

# --- The logs ------------------------------------------------------------------------------

# `target serve` writes one JSON record per request, with its method.
serve_logs=("$work"/logs/serve-*.log)
[[ -e "${serve_logs[0]}" ]] || fail "target serve was started by the tests" "no log of it in $work/logs"
methods="$(cat "${serve_logs[@]}" | jq -rR 'fromjson? | select(.message == "request") | .method' | sort | uniq -c | tr -s ' \n' ' ')"
[[ "$methods" =~ ^\ ?[0-9]+\ GET\ ?$ ]] ||
  fail "target serve saw GET requests only" "methods in its logs:${methods:- none}"
ok "target serve saw GET requests only:$methods"

# The proxy of the backend: one access-log line per request, with the method in it.
proxied="$(grep -o '"[A-Z]* /api/proxy/target[^ ]*' "$work/logs/backend.log" | cut -d' ' -f1 | tr -d '"' | sort | uniq -c | tr -s ' \n' ' ')"
[[ "$proxied" =~ ^\ ?[0-9]+\ GET\ ?$ ]] ||
  fail "the proxy saw GET requests only" "methods in the backend's log:${proxied:- none}"
ok "the proxy saw GET requests only:$proxied"

listing >"$work/stored.after"
diff "$work/stored.before" "$work/stored.after" >"$work/stored.diff" ||
  fail "the proposals directory holds the files and the bytes it held before" "$(cat "$work/stored.diff")"
ok "the proposals directory holds the files and the bytes it held before"

# In no log of `target serve`, of the backend, of an ingest or of the test runner, and in no
# file of a data directory.
leaks="$(grep -rlF -e "$api_token" -e "$catalog_token" "$work/logs" "$work/data" 2>/dev/null || true)"
[[ -z "$leaks" ]] || fail "the tokens occur in no log and no data directory" "found in:" "$leaks"
ok "the tokens occur in no log and no data directory"

echo "e2e: $checks checks passed, the browser through the proxy of $backend to target serve on $service"
