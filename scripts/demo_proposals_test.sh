#!/usr/bin/env bash
# The exit status and the lines of scripts/demo_proposals.sh, without a build and without Docker:
# a point that fails makes the status 1 whichever it is, a point that was not asked for is
# `not run`, and no point is `ok` against commands that do nothing.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export TMPDIR="$work"

# demo SETUP [ARGUMENTS...]: main with what SETUP defines in place of the points and of the build,
# in a bash of its own: called in a condition of this one, `set -e` would be off in the points.
# Sets `output` and `status`.
demo() {
  local setup="$1"
  shift
  status=0
  output="$(DEMO="$here/demo_proposals.sh" BIN="$work/bin" bash -c '
    source "$DEMO"
    prepare() { target_bin="$BIN/target"; }
    '"$setup"'
    main "$@" 2>&1' demo "$@")" || status=$?
}
die() {
  echo "demo_proposals_test: $1" >&2
  echo "$output" >&2
  exit 1
}
# summary STATE: the numbers of the points in that state, in the summary.
summary() { sed -n '/^== Summary$/,$p' <<<"$output" | sed -n "s/^point *\([0-9]*\) of 11  $1 .*/\1/p" | tr '\n' ' '; }

every_point_passes="$(for n in $(seq 11); do echo "point_$n() { seen 'as it should'; }"; done)"
demo "$every_point_passes"
[[ "$status" == 0 && "$(summary ok)" == "1 2 3 4 5 6 7 8 9 " && "$(summary "not run")" == "10 11 " ]] || die "points 10 and 11 are not run unless asked for"
demo "$every_point_passes" --plugin
[[ "$status" == 0 && "$(summary ok)" == "1 2 3 4 5 6 7 8 9 10 " && "$(summary "not run")" == "11 " ]] || die "--plugin runs point 10 alone"
demo "$every_point_passes" --kind
[[ "$status" == 0 && "$(summary ok)" == "1 2 3 4 5 6 7 8 9 11 " && "$(summary "not run")" == "10 " ]] || die "--kind runs point 11 alone"

# One point fails, each in turn and in each way: it says so, a command fails on the way, it ends
# without having said what it saw.
for broken in $(seq 11); do
  for how in "fail 'not so'; seen x" "false; seen x" ":"; do
    demo "$every_point_passes
      point_$broken() { $how; }" --plugin --kind
    [[ "$status" == 1 && "$(summary FAIL)" == "$broken " && "$(summary ok | wc -w)" == 10 ]] || die "point $broken fails ($how): the status is 1 and its line says FAIL"
  done
done

# The points as they are, against commands that end with 0 and do nothing.
mkdir "$work/bin"
for tool in target cargo mise yarn; do
  printf '#!/bin/sh\nexit 0\n' >"$work/bin/$tool"
  chmod +x "$work/bin/$tool"
done
demo 'PATH="$BIN:$PATH"' --plugin --kind
[[ "$status" == 1 && "$(summary FAIL)" == "1 2 3 4 5 6 7 8 9 10 11 " ]] || die "no point is ok against commands that do nothing"

# Point 7 against a tree and a rule that each break in one place only: `target-core` reached by
# an optional or target-specific dependency, which `cargo tree` leaves out unless asked, and a
# dependency declared in a manifest, which scripts/crate-deps.sh reads.
cat >"$work/bin/cargo" <<'SH'
#!/bin/sh
case "$1" in
  metadata) echo "$METADATA" ;;
  tree)
    echo "target-proposal v0"
    case "$TREE $*" in "optional "*"--target all"*"--all-features"* | "optional "*"--all-features"*"--target all"*) echo "target-core v0" ;; esac
    ;;
esac
SH
as_ruled='{"packages":[{"name":"target-proposal","dependencies":[]},{"name":"target-litmus","dependencies":[]},{"name":"target-core","dependencies":[]},{"name":"target-fixtures","dependencies":[]}]}'
declared="${as_ruled/'"target-litmus","dependencies":[]'/'"target-litmus","dependencies":[{"name":"target-core","path":"x","kind":null}]'}"
[[ "$declared" != "$as_ruled" ]] || die "the manifests that break the rule are not written"
point_7_with() { TREE="$1" METADATA="$2" demo 'PATH="$BIN:$PATH"; for n in 1 2 3 4 5 6 8 9; do eval "point_$n() { seen x; }"; done'; }
point_7_with plain "$as_ruled"
[[ "$status" == 0 ]] || die "point 7 passes when the rule holds"
point_7_with optional "$as_ruled"
[[ "$(summary FAIL)" == "7 " ]] || die "point 7 fails on target-core behind a feature or a platform"
point_7_with plain "$declared"
[[ "$(summary FAIL)" == "7 " ]] || die "point 7 fails on a dependency scripts/crate-deps.sh refuses"

# Point 10 names what it stands on: without the file of the controls, or without the browser test
# of the controls, the rest passing is not enough.
cat >"$work/bin/yarn" <<'SH'
#!/bin/sh
for argument in "$@"; do case "$argument" in --outputFile=*) report="${argument#--outputFile=}" ;; esac; done
[ -z "$report" ] || echo "{\"success\":true,\"numTotalTests\":3,\"numPassedTests\":3,\"testResults\":[$JEST]}" >"$report"
printf 'Tests:       3 passed, 3 total\n'
SH
cat >"$work/bin/mise" <<'SH'
#!/bin/sh
echo "  ✓  1 [chromium] › e2e/experiments.spec.ts:109:7 › Experiments › Section for a labelled hub (1s)"
[ -z "$BROWSER" ] || echo "  $BROWSER  2 [chromium] › e2e/experiments.spec.ts:267:7 › Experiments › Controls of the section; The service saw GET only (1s)"
echo "ok   6 - the proxy saw GET requests only: 71 GET"
SH
controls='{"name":"/x/Experiments/controls.test.tsx","status":"passed","assertionResults":[{"status":"passed","ancestorTitles":["No control that writes or executes","Controls of the section"]}]}'
others='{"name":"/x/Experiments/StoredProposals.test.tsx","status":"passed","assertionResults":[]}'
point_10_with() { JEST="$1" BROWSER="$2" demo 'PATH="$BIN:$PATH"; for n in 1 2 3 4 5 6 7 8 9; do eval "point_$n() { seen x; }"; done' --plugin; }
point_10_with "$controls,$others" ✓
[[ "$status" == 0 && "$(summary ok | wc -w)" == 10 ]] || die "point 10 passes with both tests of the controls"
point_10_with "$others" ✓
[[ "$(summary FAIL)" == "10 " ]] || die "point 10 fails without controls.test.tsx"
point_10_with "${controls/'"assertionResults":[{"status":"passed"'/'"assertionResults":[{"status":"pending"'},$others" ✓
[[ "$(summary FAIL)" == "10 " ]] || die "point 10 fails when the tests of the controls are skipped"
point_10_with "$controls,$others" ""
[[ "$(summary FAIL)" == "10 " ]] || die "point 10 fails without the browser test of the controls"
point_10_with "$controls,$others" ✘
[[ "$(summary FAIL)" == "10 " ]] || die "point 10 fails when the browser test of the controls did not pass"
echo "demo_proposals_test: ok"
