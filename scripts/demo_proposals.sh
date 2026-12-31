#!/usr/bin/env bash
# The demo of the experiment proposals: the eleven acceptance points of the change brief, §14
# (docs/explanation/brief-experiment-proposals.md), on the fixtures of this repository, one line
# per point.
#
#   scripts/demo_proposals.sh [--plugin] [--kind]        or: mise run demo-proposals [-- ...]
#
# Points 1 to 9 always run: `target` and cargo on files, no service, no Docker, no cluster. That is
# the form CI runs. The two others start something and run when asked:
#
#   --plugin   point 10: the component tests of the Experiments section, then the browser test
#              (`mise run e2e`); needs `mise run backstage` done once, Chromium, and two ports
#   --kind     point 11: the full run of a package under the pinned Litmus on a kind cluster made
#              for it and deleted (`mise run litmus-run`); needs Docker; about six minutes
#
# Each point ends as `ok`, as `FAIL` or as `not run`. A point that was not asked for is `not run`,
# never `ok`. A point that fails does not stop the others: the summary has eleven lines, and the
# exit status is 1 when one of them is `FAIL`.
#
# Everything it writes is in a temporary directory removed at the end (DEMO_KEEP=1 keeps it),
# build directories apart.
#
# Needs: cargo, jq, sha256sum. `scripts/demo_proposals_test.sh` holds the exit status and the
# lines, without a build.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
repo="$(dirname "$here")"
proposals="$repo/fixtures/proposals"
hub="component:default/hub-selector"
stored_result="tgt-hub-selector-97126965a5.ca051a205c4e.result.yaml" # the golden result of fixtures/litmus/pass.yaml

work=""
said=""       # the file where the point being run says what it saw
with_plugin=""
with_kind=""
target_bin=""

fail() {
  echo "    FAIL - $1" >&2
  shift
  # What was seen, for the reader.
  for line in "$@"; do echo "           $line" >&2; done
  exit 1
}

# What the line of the point says when it is `ok`; the last thing a point does.
seen() { echo "$1" >"$said"; }

# target ...: the command, its two outputs in $work/out and $work/err. Fails unless it exits 0.
target() {
  "$target_bin" "$@" >"$work/out" 2>"$work/err" || fail "target $* exits 0" "$(cat "$work/err")"
}

# has WHAT FILTER [FILE]: the JSON has the shape the filter asks for; of the last command, or of FILE.
has() { jq -e "$2" "${3:-$work/out}" >/dev/null 2>&1 || fail "$1" "not so: $2"; }

ingest() { target ingest --from-file "$repo/fixtures/backstage/$1/entities.yaml" --data-dir "$work/data/$1"; }

# Every file of a directory with its digest, and the directories.
listing() { (cd "$1" && find . -type d | LC_ALL=C sort && find . -type f -exec sha256sum {} + | LC_ALL=C sort -k2); }

# refused REASON TEXT ARGUMENTS...: an export exits 1 with the reason and names the text, and the
# directory it was given is as before: no package, no file.
refused() {
  local reason="$1" text="$2" status=0 before
  shift 2
  mkdir -p "$work/refused"
  before="$(listing "$work/refused")"
  "$target_bin" proposal export "$@" --to litmus --output "$work/refused/package" >"$work/out" 2>"$work/err" || status=$?
  [[ "$status" == 1 ]] || fail "the export is refused with the status 1" "status $status" "$(cat "$work/err")"
  [[ "$(cat "$work/err")" == *"no package was written: $reason: "*"$text"* ]] ||
    fail "the refusal is $reason and names $text" "$(cat "$work/err")"
  [[ "$(listing "$work/refused")" == "$before" ]] || fail "a refused export writes nothing" "$(ls -A "$work/refused")"
}

# --- The points -------------------------------------------------------------------------------

point_1() {
  local draft="$work/draft-1.yaml"
  ingest workload-hints
  target proposal draft "$hub" --data-dir "$work/data/workload-hints"
  cp "$work/out" "$draft"
  # A second data directory: nothing of the first run is there to be read again.
  target ingest --from-file "$repo/fixtures/backstage/workload-hints/entities.yaml" --data-dir "$work/data/again"
  target proposal draft "$hub" --data-dir "$work/data/again"
  cmp -s "$draft" "$work/out" || fail "two runs draft the same bytes"
  cmp -s "$draft" "$proposals/drafts/workload-hints/component-default-hub-selector.yaml" || fail "the draft is the golden one"
  target proposal draft "$hub" --data-dir "$work/data/again" --format json
  local fields='["workload.environment","workload.namespace","workload.kind","workload.selector","workload.serviceAccount","validation.probes[0].url"]'
  has "each of the six workload facts has one of the sources" \
    "[.. | objects | .resolution? | arrays][0] | map(.field) == $fields and all(.[]; .source | IN(\"declared\", \"supplied\", \"inferred\", \"missing\"))"
  has "the namespace and the selector are declared, by the annotation each names" \
    '[.. | objects | .resolution? | arrays][0] | map(select(.source == "declared") | "\(.field) \(.evidence.annotation.text)") == ["workload.namespace shop", "workload.selector app=hub-selector"]'
  awk '/^- field: /{field = $3} /^  source: /{printf "    %-26s %s\n", field, $2}' "$draft"
  seen "the draft of hub-selector, a Potential SPOF: each of its 6 workload facts carries its source (2 declared by annotations, 4 missing), byte-identical in two runs"
}

point_2() {
  ingest proposal-rows
  local ref reason edge="component:default/web api-consumption api:default/pay-api"
  while IFS='|' read -r ref reason; do
    target proposal draft "$ref" --data-dir "$work/data/proposal-rows"
    if ! grep -qx "outcome: refusal" "$work/out" || ! grep -qx "reason: $reason" "$work/out" || ! grep -q '^explanation: .' "$work/out"; then
      fail "$ref is refused as $reason, with an explanation" "$(cat "$work/out")"
    fi
    echo "    $reason: $(sed -n 's/^explanation: //p' "$work/out")"
  done <<<"resource:default/ledger|resource-without-hints
api:default/pay-api|multi-provider-api
$edge|edge-target"
  seen "no draft, and why: the resource ledger (resource-without-hints), the API pay-api of two providers (multi-provider-api), the edge from web to it (edge-target)"
}

point_3() {
  refused incomplete '`workload.environment` is `missing`' "$proposals/draft-as-generated.yaml" --allow-environment kind-test
  local missing
  missing="$(grep -o '`[^`]*` is `missing`' "$work/err" | wc -l)"
  [[ "$missing" == 4 ]] || fail "the refusal names the four missing facts" "$(cat "$work/err")"
  seen "the export of a draft is refused as incomplete, names its 4 missing facts, and writes nothing"
}

point_4() {
  refused incomplete '`workload.selector` is `inferred`' "$proposals/one-inferred.yaml" --allow-environment kind-test
  # What a person does: write the value, and say it is supplied.
  awk '
    $0 == "  serviceAccount: litmus-runner" { print "  selector: app=hub-name" }
    /^- / { skip = 0 }
    !skip { print }
    $0 == "- field: workload.selector" { print "  source: supplied"; skip = 1 }
  ' "$proposals/one-inferred.yaml" >"$work/supplied.yaml"
  target proposal export "$work/supplied.yaml" --to litmus --allow-environment kind-test --output "$work/supplied"
  grep -qF 'applabel: "app=hub-name"' "$work/supplied/manifests/chaosengine.yaml" || fail "the package has the selector supplied"
  seen "one inferred selector blocks the export (incomplete); once a person supplies it, the package is written"
}

point_5() {
  target proposal export "$proposals/complete.yaml" --to litmus --allow-environment kind-test --output "$work/package"
  diff -r "$proposals/complete/golden" "$work/package" >&2 || fail "the package is the golden one"
  local state
  state="$(grep -h 'engineState' "$work/package/manifests/"*)"
  [[ "$state" == "  engineState: stop" ]] || fail "the one engine of the package is stopped" "$state"
  # The offline validation of the golden packages, the bytes just compared, against the CRDs.
  (cd "$repo" && cargo test --locked --quiet -p target-litmus --test crd) >"$work/crd" 2>&1 ||
    fail "the golden packages validate against the CRDs of Litmus 3.33.0" "$(tail -n 20 "$work/crd")"
  grep -qE '^test result: ok\. [1-9][0-9]* passed' "$work/crd" || fail "the validation ran" "$(cat "$work/crd")"
  seen "the package of the complete proposal is its golden one byte for byte, both manifests validate against the pinned CRDs of Litmus 3.33.0, and its engine is written with engineState: stop"
}

point_6() {
  refused environment-not-allowed 'kind-test' "$proposals/complete.yaml"
  refused environment-not-allowed 'kind-test' "$proposals/complete.yaml" --allow-environment staging
  refused incomplete '`safety.allowedEnvironments`' "$proposals/environment-unlisted.yaml" --allow-environment prd-eu
  seen "kind-test is refused when whoever exports allows nothing, or another environment (environment-not-allowed); so is an environment the proposal itself does not list"
}

point_7() {
  (cd "$repo" && cargo build --locked --quiet -p target-litmus) || fail "the adapter builds"
  # The rule of ADR 0018, on what every manifest declares; then the tree, for every platform and feature.
  "$here/crate-deps.sh" >"$work/crate-deps" 2>&1 || fail "the dependency rule between the crates holds" "$(cat "$work/crate-deps")"
  (cd "$repo" && cargo tree --locked -p target-litmus --edges normal,build,dev --target all --all-features --prefix none) >"$work/tree" || fail "cargo prints the dependency tree"
  grep -q '^target-proposal ' "$work/tree" || fail "the tree holds the contract" "$(cat "$work/tree")"
  if grep '^target-core ' "$work/tree" >&2; then fail "target-core is not in the dependency tree of the adapter"; fi
  seen "target-litmus builds, and target-core is not in its dependency tree, whatever the platform or the feature; target-proposal is"
}

# The structural outputs, one file each in $1, with a proposals directory in the environment.
structural() {
  mkdir "$1"
  local command
  for command in "dossier $hub --format json" "dossier $hub --format md" "targets --format json"; do
    # shellcheck disable=SC2086 # the words of a command
    TARGET_PROPOSALS_DIR="$work/stored" target $command --data-dir "$work/data/workload-hints"
    cp "$work/out" "$1/${command//[^a-z]/-}"
  done
}

point_8() {
  ingest workload-hints
  mkdir "$work/stored"
  cp "$proposals/complete.yaml" "$work/stored/"
  structural "$work/before"
  target result attach "$work/stored/complete.yaml" --from "$repo/fixtures/litmus/pass.yaml"
  [[ "$(ls "$work/stored")" == "$(printf 'complete.yaml\n%s' "$stored_result")" ]] || fail "one result stands beside the proposal" "$(ls "$work/stored")"
  cmp -s "$work/stored/complete.yaml" "$proposals/complete.yaml" || fail "the proposal keeps its bytes"
  structural "$work/after"
  diff -r "$work/before" "$work/after" >&2 || fail "the dossier and the targets are byte-identical with and without the result"
  target proposal status "$work/stored" --data-dir "$work/data/workload-hints"
  grep -E '^complete\.yaml  .* Potential SPOF .* supports$' "$work/out" | sed 's/^/    /' || fail "the status shows the result beside the label" "$(cat "$work/out")"
  seen "a result attached reads supports and is shown beside Potential SPOF, which stays; the dossier (JSON, Markdown) and the targets are byte-identical before and after"
}

point_9() {
  ingest workload-hints
  ingest workload-hints-changed
  mkdir "$work/kept"
  cp "$repo/fixtures/directories/stored/"* "$work/kept/"
  target proposal draft component:default/hub-id --data-dir "$work/data/workload-hints"
  cp "$work/out" "$work/kept/hub-id.yaml"
  local before origin='.data.proposals[] | select(.file == "hub-id.yaml") | .origin'
  before="$(listing "$work/kept")"
  target proposal status "$work/kept" --data-dir "$work/data/workload-hints" --format json
  has "the origin of hub-id is current on the snapshot it was drafted from" "$origin | .outcome == \"current\""
  target proposal status "$work/kept" --data-dir "$work/data/workload-hints-changed" --format json
  has "the origin of hub-id is changed on the next one, and says what differs" "$origin | .outcome == \"changed\" and (.differences | length) == 1"
  has "the origin of hub-selector, which keeps its label, is still current" '.data.proposals[] | select(.file == "complete.yaml") | .origin.outcome == "current"'
  [[ "$(listing "$work/kept")" == "$before" ]] || fail "no stored file changed"
  echo "    hub-id: $(jq -r "$origin | \"origin \(.outcome): \(.differences[0].explanation)\"" "$work/out")"
  seen "on the next snapshot the status of the stored draft of hub-id goes from current to changed and names the label it lost; no stored file changed by a byte"
}

point_10() {
  # The component tests of the section, among them the one that lists its controls and what each does.
  # Jest fails when no file matches.
  (cd "$repo" && yarn workspace @internal/backstage-plugin-target test views/TargetsView/Experiments --json --outputFile="$work/plugin.json") >"$work/plugin.log" 2>&1 ||
    fail "the component tests of the Experiments section pass" "$(tail -n 30 "$work/plugin.log")"
  local components
  components="$(sed -n 's/^Tests: *\([1-9][0-9]*\) passed, \1 total$/\1/p' "$work/plugin.log")"
  [[ -n "$components" ]] || fail "every component test of the Experiments section ran and passed" "$(tail -n 10 "$work/plugin.log")"
  # The point is about the controls: the test that lists them, by its name, ran and passed.
  has "the component tests of controls.test.tsx ran and passed, \`Controls of the section\` among them" \
    '[.testResults[] | select((.name | endswith("/controls.test.tsx")) and .status == "passed") | .assertionResults[] | select(.ancestorTitles | index("Controls of the section")) | .status] | length > 0 and all(.[]; . == "passed")' \
    "$work/plugin.json"
  (cd "$repo" && mise run e2e) >"$work/e2e.log" 2>&1 || fail "the browser test passes" "$(tail -n 30 "$work/e2e.log")"
  grep -E '^ok .* saw GET requests only' "$work/e2e.log" | sed 's/^/    /' || fail "the service saw GET only" "$(tail -n 20 "$work/e2e.log")"
  grep -qE '✓.*experiments\.spec\.ts.*Controls of the section' "$work/e2e.log" ||
    fail "the browser test \`Controls of the section\` ran and passed" "$(grep 'experiments\.spec\.ts' "$work/e2e.log" || echo "no test of experiments.spec.ts in the log")"
  local driven
  driven="$(grep -cE '✓.*experiments\.spec\.ts' "$work/e2e.log")"
  seen "the Experiments section in $driven browser tests and $components component tests, \`Controls of the section\` in both: none writes or executes; target serve and the proxy saw GET only"
}

point_11() {
  local log="$work/litmus-run.log"
  (cd "$repo" && mise run litmus-run) >"$log" 2>&1 || fail "the full run passes" "$(tail -n 30 "$log")"
  grep -E '^ok .*(two replicas|one replica|second start): ' "$log" | sed 's/^/    /' || fail "the three runs ended" "$(tail -n 30 "$log")"
  grep -qF 'the cluster target-litmus it created is deleted' "$log" || fail "the cluster is deleted" "$(tail -n 5 "$log")"
  seen "on a kind cluster made for it and deleted, the exported package ran under Litmus 3.33.0, two replicas gave Pass, and its result, attached, reads supports"
}

# --- The run ------------------------------------------------------------------------------------

lines=()
failed=0

# line NUMBER STATE TEXT: one line of the summary, also printed now.
line() {
  local text
  text="$(printf 'point %2s of 11  %-7s  %s' "$1" "$2" "$3")"
  lines+=("$text")
  echo "$text"
}

# try NUMBER WHAT: runs the point in a shell of its own, where an error stops it and it alone.
# `ok` needs both: that shell ended with 0, and the point said what it saw.
try() {
  local status
  echo
  echo "== Point $1: $2"
  said="$work/said-$1"
  # Not in a condition: bash would then ignore `set -e` inside.
  set +e
  (
    set -e
    "point_$1"
  )
  status=$?
  set -e
  if [[ "$status" == 0 && -s "$said" ]]; then
    line "$1" ok "$(cat "$said")"
  else
    failed=1
    line "$1" FAIL "$2: see above"
  fi
}

prepare() {
  (cd "$repo" && cargo build --locked --quiet -p target-cli)
  target_bin="$(cd "$repo" && cargo metadata --locked --format-version 1 --no-deps | jq -r '.target_directory')/debug/target"
  [[ -x "$target_bin" ]] || { echo "demo-proposals: no binary at $target_bin" >&2; exit 1; }
}

cleanup() {
  status=$?
  trap - EXIT INT TERM
  if [[ "${DEMO_KEEP:-}" == 1 ]]; then echo "demo-proposals: kept $work" >&2; else rm -rf "$work"; fi
  exit "$status"
}

main() {
  local argument
  for argument in "$@"; do
    case "$argument" in
      --plugin) with_plugin=1 ;;
      --kind) with_kind=1 ;;
      *)
        [[ "$argument" == -h || "$argument" == --help ]] || echo "demo-proposals: unknown argument $argument" >&2
        sed -n '2,25p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
        [[ "$argument" == -h || "$argument" == --help ]] && exit 0
        exit 2
        ;;
    esac
  done
  work="$(mktemp -d "${TMPDIR:-/tmp}/target-demo-proposals.XXXXXX")"
  trap cleanup EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  # What the environment allows or names is not what the demo shows.
  unset TARGET_ALLOWED_ENVIRONMENTS TARGET_PROPOSALS_DIR TARGET_DATA_DIR
  prepare

  try 1 "a draft for a labelled component with declared hints"
  try 2 "a refusal with its reason"
  try 3 "an incomplete proposal is not exported"
  try 4 "one inferred field blocks the export"
  try 5 "the package of a complete proposal"
  try 6 "an environment off the allow-list"
  try 7 "the adapter without target-core"
  try 8 "a result beside the label"
  try 9 "a stored proposal when the snapshot changes"
  if [[ -n "$with_plugin" ]]; then
    try 10 "the Experiments section of the plugin"
  else
    line 10 "not run" "the Experiments section of the plugin, with no control that writes or executes: ask with --plugin"
  fi
  if [[ -n "$with_kind" ]]; then
    try 11 "an exported package under the pinned Litmus"
  else
    line 11 "not run" "an exported package under the pinned Litmus on kind, and its result attached: ask with --kind"
  fi

  echo
  echo "== Summary"
  printf '%s\n' "${lines[@]}"
  exit "$failed"
}

# Sourced by its test, which gives points of its own.
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then main "$@"; fi
