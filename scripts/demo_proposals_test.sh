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
echo "demo_proposals_test: ok"
