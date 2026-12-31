#!/usr/bin/env bash
# The end-to-end test of the tools for agents: a standard MCP client against the MCP Actions
# backend of the Backstage test application, the backend plugin of
# plugins/backstage-plugin-target-backend and a real `target serve` (spec agent-tools;
# docs/reference/harness.md, "End-to-end test of the tools for agents").
#
#   scripts/mcp_test.sh        or: mise run mcp-test
#
# It builds `target` and the mock catalog, starts the backend of backstage/ with tokens generated
# for the run, and runs the tests of mcp-test/, which start and stop the catalog and
# `target serve` themselves. After them it checks that no token is in a log or a data directory.
#
# The ports are its own, so that it runs beside `mise run e2e`: 127.0.0.1:${MCP_BACKEND_PORT:-7017}
# for the backend, 127.0.0.1:${MCP_TARGET_PORT:-8797} for `target serve`, and one the system gives
# for the catalog.
#
# Every process is stopped on every exit, and the script checks that none is left. Everything it
# writes is in a temporary directory removed at the end (MCP_KEEP=1 keeps it, to read the logs).
#
# Needs: the workspace installed and the application built (`mise run backstage` once), cargo,
# node, yarn, jq, curl, setsid, pgrep. Not part of `mise run check`.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(dirname "$here")"
backend_port="${MCP_BACKEND_PORT:-7017}"
backend="http://127.0.0.1:$backend_port"
service="127.0.0.1:${MCP_TARGET_PORT:-8797}"
start_timeout="${MCP_START_TIMEOUT:-120}" # seconds, for the start of the backend

work="$(mktemp -d "${TMPDIR:-/tmp}/target-mcp.XXXXXX")"
backend_pgid=""
tests_pgid=""

# Whether anything accepts connections at an address.
listening() {
  local refused=0
  curl --silent --output /dev/null --max-time 2 "http://$1/" 2>/dev/null || refused=$?
  # 7: the connection was refused. Any answer, and a timeout too, is a listener.
  [[ "$refused" -ne 7 ]]
}

# The processes whose command line names the temporary directory: `target serve` by its data
# directory, the mock catalog by its file of entities.
of_this_run() { pgrep -f -- "$work" || true; }

# Asks a process group to end, then kills what is left of it.
stop_group() {
  kill -TERM -- "-$1" 2>/dev/null || return 0
  for _ in $(seq 20); do
    kill -0 -- "-$1" 2>/dev/null || return 0
    sleep 0.5
  done
  kill -KILL -- "-$1" 2>/dev/null || true
}

cleanup() {
  status=$?
  trap - EXIT INT TERM
  [[ -z "$tests_pgid" ]] || stop_group "$tests_pgid"
  # shellcheck disable=SC2046 # a list of process ids
  kill -KILL $(of_this_run) 2>/dev/null || true
  if [[ -n "$backend_pgid" ]]; then
    stop_group "$backend_pgid"
    # The process that serves has a group of its own, and ends with its parent.
    for _ in $(seq 20); do
      listening "127.0.0.1:$backend_port" || break
      sleep 0.5
    done
    for address in "127.0.0.1:$backend_port" "$service"; do
      if listening "$address"; then
        echo "mcp-test: something still listens on $address" >&2
        status=1
      fi
    done
  fi
  if [[ -n "$(of_this_run)" ]]; then
    echo "mcp-test: processes of this run are still alive" >&2
    status=1
  fi
  if [[ "${MCP_KEEP:-}" == 1 ]]; then
    echo "mcp-test: kept $work" >&2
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
  # What was seen, for the reader of the log. Never a token.
  for line in "$@"; do echo "       $line" >&2; done
  exit 1
}

# --- Preparation ---------------------------------------------------------------------------

for tool in cargo node yarn jq curl setsid pgrep; do
  command -v "$tool" >/dev/null || fail "$tool is not on PATH"
done
[[ -d "$repo/node_modules/@modelcontextprotocol/sdk" && -d "$repo/backstage/packages/app/dist" ]] ||
  fail "the workspace is not installed and built: run \`mise run backstage\` first"
for address in "127.0.0.1:$backend_port" "$service"; do
  if listening "$address"; then fail "something already listens on $address: stop it first"; fi
done

# Throwaway tokens, new at every run, in the environment of the processes that need them: in no
# file, and never printed.
token() { printf 'mcp-%s-%s' "$1" "$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"; }
TARGET_API_TOKEN="$(token api)"
TARGET_CATALOG_TOKEN="$(token catalog)"
TARGET_AGENT_TOKEN="$(token agent)"
TARGET_MCP_ONLY_TOKEN="$(token mcp-only)"
export TARGET_API_TOKEN TARGET_CATALOG_TOKEN TARGET_AGENT_TOKEN TARGET_MCP_ONLY_TOKEN
tokens=(-e "$TARGET_API_TOKEN" -e "$TARGET_CATALOG_TOKEN" -e "$TARGET_AGENT_TOKEN" -e "$TARGET_MCP_ONLY_TOKEN")

(cd "$repo/backstage" && yarn tsc --project ../mcp-test/tsconfig.json)
(cd "$repo" && cargo build --locked --quiet -p target-cli --bin target --example mock_catalog)
built="$(cd "$repo" && cargo metadata --locked --format-version 1 --no-deps | jq -r '.target_directory')/debug"

mkdir -p "$work/logs" "$work/data" "$work/catalogs" "$work/proposals"
for fixture in workload-hints workload-hints-changed star linear-chain shared-database bridge cycle real-catalog; do
  cp "$repo/fixtures/backstage/$fixture/entities.yaml" "$work/catalogs/$fixture.yaml"
done
# `complete` alone: beside the other files of fixtures/proposals its id would be a duplicate.
cp "$repo/fixtures/proposals/complete.yaml" "$work/proposals/complete.yaml"

# --- The backend ---------------------------------------------------------------------------

(cd "$repo/backstage" &&
  TARGET_URL="http://$service" \
    APP_CONFIG_app_baseUrl="$backend" APP_CONFIG_backend_baseUrl="$backend" \
    APP_CONFIG_backend_listen="127.0.0.1:$backend_port" \
    exec setsid yarn start --config ../../app-config.yaml --config ../../app-config.agents.yaml) \
  >"$work/logs/backend.log" 2>&1 &
backend_pgid=$!

end_of_log() { tail -n 20 "$work/logs/backend.log" | grep -vF "${tokens[@]}" || true; }
deadline=$((SECONDS + start_timeout))
until curl --silent --fail --output /dev/null --max-time 2 "$backend/.backstage/health/v1/readiness"; do
  kill -0 "$backend_pgid" 2>/dev/null || fail "the backend exited; the end of its log:" "$(end_of_log)"
  ((SECONDS < deadline)) || fail "the backend was not ready after ${start_timeout} s; the end of its log:" "$(end_of_log)"
  sleep 0.5
done
echo "mcp-test: the backend is ready on $backend"

# --- The tests -----------------------------------------------------------------------------

(cd "$repo" &&
  MCP_WORK="$work" MCP_BACKEND_URL="$backend" MCP_SERVICE_ADDRESS="$service" \
    MCP_TARGET_BIN="$built/target" MCP_CATALOG_BIN="$built/examples/mock_catalog" \
    exec setsid node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON \
    --test --test-reporter=spec mcp-test/tools.test.mts) &
tests_pgid=$!
wait "$tests_pgid" || fail "the tests pass" "the end of the log of the backend:" "$(end_of_log)"
tests_pgid=""

# Each call is in the log of the plugin, and no token is anywhere.
grep -q 'TARGET action answered' "$work/logs/backend.log" || fail "the log of the backend holds the record of a call"
leaks="$(grep -rlF "${tokens[@]}" "$work/logs" "$work/data" 2>/dev/null || true)"
[[ -z "$leaks" ]] || fail "the tokens occur in no log and no data directory" "found in:" "$leaks"

echo "mcp-test: passed; a standard client through $backend to target serve on $service"
