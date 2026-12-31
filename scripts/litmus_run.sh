#!/usr/bin/env bash
# The full run: a package `target` exports, run by the pinned Litmus on a kind cluster, and its
# results attached (spec litmus-export, "Package runs under the pinned Litmus"; spec
# execution-results, "Result attach command" and "Reading of a result"). Test only.
#
#   scripts/litmus_run.sh [--output DIR]        or: mise run litmus-run
#
# The harness executes; the product does not. This script creates the cluster `target-litmus`
# (scripts/litmus.sh up), applies the package, starts its engine and exports what Litmus wrote,
# with the commands of the README of the package, as a person would, the log followed and the
# clean-up included. `target` exports and attaches, each time in a network namespace of its own with
# an empty environment: it has no kubeconfig and no route to the cluster, which is checked with the
# address of the API server.
#
# Three runs of one package, the one of fixtures/proposals/complete.yaml:
#
#   1. two replicas: the result must read `supports`, or the script fails;
#   2. one replica, the package applied again: the reading is recorded, whatever it is;
#   3. the engine of run 2 started a second time, the workload no longer answering: the
#      precondition fails and nothing is deleted. The ChaosResult is the one of run 2, written
#      again: `status.history.targets` must not still name what run 2 deleted.
#
# It refuses to start when a cluster `target-litmus` is there already: it uses none but the one
# it creates, and deletes that one on success, failure and interruption. Every kubectl command
# names the kubeconfig of the harness and the context `kind-target-litmus`; the kubeconfig of
# the machine is neither read nor changed. With --output, the files of the three runs are kept
# in DIR, which must not exist.
#
# About six minutes. Needs: what scripts/litmus.sh needs, cargo, curl, unshare. Not part of `mise run check`.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(dirname "$here")"
cluster="target-litmus"
context="kind-$cluster"
proposal="$repo/fixtures/proposals/complete.yaml"
golden="$repo/fixtures/proposals/complete/golden"
fault_file="manifests/chaosexperiment-pod-delete.yaml"
engine="tgt-hub-selector-97126965a5-8d8cabb09eef"
timeout="${LITMUS_RUN_TIMEOUT:-300}" # seconds, for each run

output=""
case "${1:-}" in
  "") ;;
  --output)
    output="${2:-}"
    if [ -z "$output" ] || [ -e "$output" ]; then
      echo "litmus-run: --output takes a directory that does not exist" >&2
      exit 2
    fi
    ;;
  *)
    sed -n '2,29p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
    ;;
esac

if grep -qx "$cluster" <<<"$(kind get clusters 2>/dev/null)"; then
  echo "litmus-run: a kind cluster $cluster exists: this run uses none but the one it creates" >&2
  echo "litmus-run: nothing was sent to it, nor to any context; the context needed is $context" >&2
  echo "litmus-run: if it is the one of \`mise run litmus -- up\`, remove it: mise run litmus -- down" >&2
  exit 1
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/target-litmus-run.XXXXXX")"
mkdir -p "$work/empty-home" "$work/proposals" "$work/runs"
kubeconfig=""
creating="" # set once this script has asked for the cluster
checks=0
# No command below may reach a cluster by the configuration of the machine, not even by mistake.
export KUBECONFIG="$work/no-kubeconfig"

cleanup() {
  status=$?
  trap - EXIT INT TERM
  if [ "$status" != 0 ] && [ -n "$kubeconfig" ]; then
    {
      echo "litmus-run: the engine, the result and the pods when it failed:"
      k get chaosengines,chaosresults --output yaml 2>&1 | grep -A40 '^  status:' || true
      k get pods 2>&1 || true
    } >&2
  fi
  # `down` refuses a cluster scripts/litmus.sh did not create; `up` removes one it did not finish.
  if [ -n "$creating" ] && grep -qx "$cluster" <<<"$(kind get clusters 2>/dev/null)"; then
    "$here/litmus.sh" down >"$work/down.log" 2>&1 || {
      echo "litmus-run: the cluster $cluster could not be deleted: $(cat "$work/down.log")" >&2
      status=1
    }
  fi
  if [ -n "$creating" ] && ! grep -qx "$cluster" <<<"$(kind get clusters 2>/dev/null)"; then
    echo "litmus-run: the cluster $cluster it created is deleted"
  fi
  rm -rf "$work"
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
  echo "FAIL - $1" >&2
  shift
  for line in "$@"; do echo "       $line" >&2; done
  exit 1
}

# Every command sent to the cluster goes through here, those of the README of the package too.
kubectl() { command kubectl --kubeconfig "$kubeconfig" --context "$context" "$@"; }
k() { kubectl --namespace shop "$@"; }

# What runs as the product runs: no variable of this shell, a home with nothing in it, and a
# network namespace with no route.
unshare_bin="$(command -v unshare)"
curl_bin="$(command -v curl)"
alone() { env -i HOME="$work/empty-home" "$unshare_bin" --map-root-user --net -- "$@"; }
product() { alone "$target_bin" "$@"; }

# commands_of SECTION COUNT: sets `commands`, the kubectl commands the README of the package gives
# under a heading, and fails when it does not give COUNT of them.
commands=()
commands_of() {
  mapfile -t commands < <(awk -v heading="## $1" '/^## /{in_it = ($0 == heading)} in_it && /^kubectl /' "$work/package/README.md")
  [ "${#commands[@]}" = "$2" ] || fail "the README gives $2 commands under $1" "${commands[@]}"
}

# as_written COMMAND DIRECTORY: runs a command of the README as it is, in DIRECTORY: nothing but
# kubectl, one command, at most a file to write. What it prints is in $work/last-command.
as_written() {
  [[ "$1" =~ ^kubectl\ (get|apply|patch|logs|delete)\ [^\;\&\|\`\$\<]*$ ]] || fail "a command of the README is one kubectl command" "$1"
  (cd "$2" && eval "$1") >"$work/last-command" 2>"$work/last-error" || fail "a command of the README succeeds" "$1" "$(cat "$work/last-error")"
}

# readme SECTION COUNT DIRECTORY: runs the COUNT commands of a section, in DIRECTORY.
readme() {
  local command
  commands_of "$1" "$2"
  for command in "${commands[@]}"; do
    echo "     \$ $command"
    as_written "$command" "$3"
  done
}

# What a person looks for in what a command prints, as the README says it.
shows_a_running_pod() { as_written "$1" "$work" && [ "$(awk '$3 == "Running"' "$work/last-command" | wc -l)" = 1 ]; }
shows_the_end() { as_written "$1" "$work" && awk '/^(completed|stopped) ./ && $2 != "Awaited" { ended = 1 } END { exit !ended }' "$work/last-command"; }

# follow DIRECTORY: the section "Follow the run", the log written to DIRECTORY.
follow() {
  commands_of "Follow the run" 3
  printf '     $ %s\n' "${commands[@]}"
  wait_until "the list of the README shows one pod of the experiment running" shows_a_running_pod "${commands[0]}"
  as_written "${commands[1]}" "$1"
  wait_until "the status of the README says that the run has ended" shows_the_end "${commands[2]}"
}

# clean_up: that section, after which nothing of the package is left and the workload is.
nothing_left() {
  [ -z "$(k get chaosengines,chaosresults,chaosexperiments,jobs --output name)" ] &&
    [ -z "$(k get pods --selector '!pod-template-hash' --output name)" ]
}
clean_up() {
  local workload
  workload="$(pods)"
  readme "Clean up" 5 "$work"
  wait_until "nothing of the package is left" nothing_left
  [ "$(pods)" = "$workload" ] || fail "the pods of the workload are those of before the clean-up"
}

# wait_until WHAT COMMAND...: polls once a second, $timeout seconds at most.
wait_until() {
  local what="$1" deadline=$((SECONDS + timeout))
  shift
  until "$@"; do
    ((SECONDS < deadline)) || fail "$what" "not after $timeout s"
    sleep 1
  done
}

pods() { k get pods --selector app=hub-selector --output json | jq -r '[.items[] | select(.metadata.deletionTimestamp == null) | .metadata.uid] | sort | join(" ")'; }
replicas_are() { [ "$(pods | wc -w)" = "$1" ] && k rollout status deployment/hub-selector --timeout=1s >/dev/null 2>&1; }
# The pod of the last run the engine names; empty before the first.
last_run() { k get chaosengine "$engine" --output jsonpath='{.status.experiments[0].experimentPod}'; }
# A run after the one of the pod $1 has ended, and its result is written: what the exported files need.
ended_after() {
  k get chaosengine "$engine" --output json | jq -e --arg before "$1" '
    .status.engineStatus as $status | .status.experiments[0] as $run
    | ($status == "completed" or $status == "stopped") and $run.verdict != "Awaited" and $run.experimentPod != $before
    ' >/dev/null &&
    k get chaosresult "$engine-pod-delete" --output json | jq -e '.status.experimentStatus.verdict != "Awaited"' >/dev/null
}

# apply STATUS: the package as the README says, then the one change this cluster needs. The status
# of the engine after 10 s matches STATUS.
apply() {
  local status
  readme Apply 3 "$work/package"
  # The node has no network, and Kubernetes asks a registry at every start under `Always`. The
  # file of the package stays as it is: the object on this cluster is changed after the apply.
  k patch chaosexperiment pod-delete --type merge --patch '{"spec":{"definition":{"imagePullPolicy":"IfNotPresent"}}}' >/dev/null
  # `kubectl diff` exits 1 when there is a difference. The generation counts the change.
  (cd "$work/package" && k diff --filename "$fault_file" || true) | grep -E '^[-+] ' | grep -v ' generation: ' >"$work/changed" || true
  [ "$(sed 's/  */ /g' "$work/changed")" = "$(printf -- '- imagePullPolicy: IfNotPresent\n+ imagePullPolicy: Always')" ] ||
    fail "the cluster holds the fault file of the package but for the pull policy" "$(cat "$work/changed")"
  sleep 10
  status="$(k get chaosengine "$engine" --output jsonpath='{.status.engineStatus}')"
  [[ "$status" =~ ^($1)$ ]] || fail "the engine applied is not started, its status is one of: '$1'" "$status"
  [ -z "$(k get pods --selector chaosUID --output name)$(k get chaosresults --output name)" ] || fail "no experiment pod and no result after the apply"
}

# run NAME READY: counts the pods, fails unless READY are ready, starts the engine, waits for the
# end, exports and attaches, as the README and docs/how-to/attach-a-result.md say. Sets `reading` and `result`, the exported ChaosResult.
run() {
  local before after ready directory="$work/runs/$1"
  mkdir "$directory"
  before="$(last_run)"
  readme "Count the pods first" 1 "$work/package"
  ready="$(awk 'NR > 1 { split($2, of, "/"); if ($3 == "Running" && of[1] > 0 && of[1] == of[2]) n++ } END { print n + 0 }' "$work/last-command")"
  [ "$ready" = "$2" ] || fail "the README's list of pods shows $2 ready" "$(cat "$work/last-command")"
  readme Start 1 "$work/package"
  follow "$directory"
  ended_after "$before" || fail "the run has ended when the README says so" "$(k get chaosengine "$engine" --output yaml)"
  [[ "$(head -n 1 "$directory/experiment.log")" == *"Experiment Name: pod-delete"* ]] || fail "the log of the experiment is in the file, from its first line" "$(cat "$directory/experiment.log")"
  readme "Export the result" 2 "$directory"
  after="$(ls "$work/proposals")"
  product result attach "$work/proposals/complete.yaml" --from "$directory/chaosresult.yaml" \
    --engine "$directory/chaosengine-after.yaml" >"$directory/attach.txt" || fail "the result of $1 is attached"
  sed -i "s#$work/##g" "$directory/attach.txt"
  comm -13 <(echo "$after") <(ls "$work/proposals") >"$work/new"
  [ "$(wc -l <"$work/new")" = 1 ] || fail "attaching writes one file beside the proposal" "$(cat "$work/new")"
  cp "$work/proposals/$(cat "$work/new")" "$directory/"
  cmp -s "$proposal" "$work/proposals/complete.yaml" || fail "attaching changes no byte of the proposal"
  reading="$(sed -n 's/^reading: //p' "$directory/attach.txt")"
  result="$(k get chaosresult "$engine-pod-delete" --output json)"
  echo "     verdict $(jq -r .status.experimentStatus.verdict <<<"$result"); probes $(jq -r '[.status.probeStatuses[] | "\(.name) \(.status.verdict)"] | join(", ")' <<<"$result")"
  echo "     history $(jq -c .status.history <<<"$result")"
  echo "     reading $reading"
}

# --- Before the cluster ---------------------------------------------------------------------

for tool in cargo jq curl kind; do
  command -v "$tool" >/dev/null || fail "$tool is on PATH"
done
(cd "$repo" && cargo build --locked --quiet -p target-cli)
target_bin="$(cd "$repo" && cargo metadata --locked --format-version 1 --no-deps | jq -r .target_directory)/debug/target"
product --version >/dev/null || fail "target runs in a network namespace of its own" "unshare --map-root-user --net needs user namespaces"

creating=1
"$here/litmus.sh" up
kubeconfig="$("$here/litmus.sh" kubeconfig)"

server="$(kubectl config view --minify --output jsonpath='{.clusters[0].cluster.server}')"
asked=("$curl_bin" --insecure --silent --noproxy '*' --max-time 5 --output /dev/null "$server/version")
"${asked[@]}" || fail "the API server answers this script at $server"
refused=0
alone "${asked[@]}" || refused=$?
[ "$refused" = 7 ] || fail "nothing connects to the API server from where target runs" "curl exited with $refused"
ok "the API server answers the harness at $server, and cannot be reached from where \`target\` runs"

# --- The package ----------------------------------------------------------------------------

cp "$proposal" "$work/proposals/complete.yaml"
product proposal export "$work/proposals/complete.yaml" --to litmus --allow-environment kind-test --output "$work/package" >/dev/null
diff -r "$golden" "$work/package" >&2 || fail "the package is the golden one"
ok "\`target proposal export\` wrote the golden package of \`complete\`"
"$here/litmus.sh" dry-run >/dev/null
ok "the cluster accepts the golden packages as a server-side dry run"

# --- Run 1: two replicas ---------------------------------------------------------------------

echo "run 1: two replicas"
replicas_are 2 || fail "the workload has two replicas"
apply ""
ok "applied, the engine has no status, and there is no experiment pod and no result after 10 s"
pods_before="$(pods)"
run two-replicas 2
[ "$(pods)" != "$pods_before" ] || fail "a pod was deleted"
[ "$(jq -r .status.experimentStatus.verdict <<<"$result")" = Pass ] && [ "$reading" = supports ] ||
  fail "two replicas: the verdict is Pass and the reading supports" "$(cat "$work/runs/two-replicas/attach.txt")"
grep -q 'Killing the following pods' "$work/runs/two-replicas/experiment.log" || fail "the log holds the time of a deletion"
ok "two replicas: a pod was deleted, the verdict is Pass and the result reads supports"

# --- Run 2: one replica ----------------------------------------------------------------------

echo "run 2: one replica, the package applied again"
clean_up
ok "cleaned up as the README says: nothing of the package is left, and the workload keeps its pods"
k scale deployment/hub-selector --replicas=1 >/dev/null
wait_until "the workload has one replica" replicas_are 1
# The operator ends the deletion of an engine by writing `stopped` on the engine of that name
# (chaosengine_controller.go of 3.33.0, reconcileForDelete), at times on the one just applied.
# With `engineState: stop` it then does nothing: no pod and no result, as after the first apply.
apply "|stopped"
pods_before="$(pods)"
run one-replica 1
[ "$(pods)" != "$pods_before" ] || fail "the one pod was deleted"
[[ "$reading" =~ ^(supports|contradicts|inconclusive)$ ]] || fail "the result has a reading" "$reading"
ok "one replica: its pod was deleted, and the result reads $reading, recorded as observed"

# --- Run 3: the same engine a second time -----------------------------------------------------

echo "run 3: the engine of run 2 a second time, the workload no longer answering"
wait_until "the workload is back" replicas_are 1
k patch service hub-selector --type merge --patch '{"spec":{"selector":{"app":"nobody"}}}' >/dev/null
pods_before="$(pods)"
run second-start 1
[ "$(pods)" = "$pods_before" ] || fail "nothing was deleted"
jq -e '.status.probeStatuses | any(.name == "pre-hub-selector" and .status.verdict == "Failed")' <<<"$result" >/dev/null ||
  fail "the precondition failed"
[ "$reading" = inconclusive ] || fail "a failed precondition reads inconclusive" "$reading"
grep -q 'pre-hub-selector.* probe has been Failed' "$work/runs/second-start/experiment.log" || fail "the log followed holds the failed probe"
jq -e '.status.history | has("targets") | not' <<<"$result" >/dev/null ||
  fail "status.history.targets does not name what an earlier run deleted" \
    "it does: a run that deletes nothing can then be read as one that did, and spec execution-results needs a rule" "$result"
ok "second start: the precondition failed, nothing was deleted, the result reads inconclusive, and status.history.targets is absent"

clean_up
ok "cleaned up again, after a run that deleted nothing"

[ "$(find "$work/proposals" -name '*.result.yaml' | wc -l)" = 3 ] || fail "three results stand beside the proposal"
if [ -n "$output" ]; then
  cp -R "$work/runs" "$output"
  echo "litmus-run: the files of the three runs are in $output"
fi
echo "litmus-run: $checks checks passed; target contacted nothing, the harness applied and started the package"
