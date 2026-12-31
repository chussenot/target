#!/usr/bin/env bash
# The measurement of docs/explanation/studies/litmus-confirmations.md, "Attempts of a check": what
# a run reads for one replica and for two, by `validation.probes[].attempts`. Test only.
#
#   scripts/litmus/attempts.sh DIR [CELL...]     a CELL is WORKLOAD:ATTEMPTS:REPLICAS:RUNS
#
# The cluster is the one of scripts/litmus.sh, created here and deleted on every exit; the script
# refuses when it exists. Each package is exported by `target`, with no kubeconfig and no route,
# from a copy of fixtures/proposals/complete.yaml whose `attempts` alone differs.
#
# Workloads: `fixture`, that of the harness: it exits at once on SIGTERM. `fast`, the same, which
# answers for 5 s after SIGTERM. `slow`, `fast` that needs 10 s before it answers. All three have
# the readinessProbe of the harness.
#
# Writes DIR/runs.tsv, one line a run, and per run its ChaosResult, its log and the requests of a
# pod that asks the same address about ten times a second: the outage a client saw.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(cd "$here/../.." && pwd -P)"
out="${1:?a directory to write}"
shift
[ $# -gt 0 ] || set -- {fixture,fast,slow}:1:{1,2}:5 {fixture,fast,slow}:{2,3}:{1,2}:3
[ ! -e "$out" ] || { echo "attempts: $out exists" >&2; exit 2; }
if grep -qx target-litmus <<<"$(kind get clusters 2>/dev/null)"; then
  echo "attempts: the cluster of kind-target-litmus exists: mise run litmus -- down" >&2
  exit 1
fi
mkdir -p "$out"
out="$(cd "$out" && pwd -P)"
work="$(mktemp -d)"
mkdir "$work/home"
export KUBECONFIG="$work/none"
cleanup() {
  status=$?
  trap - EXIT INT TERM
  if grep -qx target-litmus <<<"$(kind get clusters 2>/dev/null)"; then "$repo/scripts/litmus.sh" down >&2 || status=1; fi
  rm -rf "$work"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

(cd "$repo" && cargo build --locked --quiet -p target-cli)
target_bin="$(cd "$repo" && cargo metadata --locked --format-version 1 --no-deps | jq -r .target_directory)/debug/target"
cp "$target_bin" "$work/target" # another build does not change it on the way
unshare_bin="$(command -v unshare)"
product() { env -i HOME="$work/home" "$unshare_bin" --map-root-user --net -- "$work/target" "$@"; }

"$repo/scripts/litmus.sh" up >"$out/up.log" 2>&1
kubeconfig="$("$repo/scripts/litmus.sh" kubeconfig)"
k() { kubectl --kubeconfig "$kubeconfig" --context kind-target-litmus --namespace shop "$@"; }

wait_until() {
  local end=$((SECONDS + 300))
  until "$@"; do ((SECONDS < end)) || { echo "attempts: not after 300 s: $*" >&2; exit 1; }; sleep 0.5; done
}

workload() { # NAME REPLICAS
  local args='["netexec","--http-port=8080","--delay-shutdown=5"]' command=null
  case "$1" in
    fixture) args='["netexec","--http-port=8080"]' ;;
    slow) command='["sh","-c","sleep 10; exec /agnhost netexec --http-port=8080 --delay-shutdown=5"]' args=null ;;
  esac
  k patch deployment hub-selector --type strategic --patch "{\"spec\":{\"replicas\":$2,\"template\":{\"spec\":{\"terminationGracePeriodSeconds\":30,\"containers\":[{\"name\":\"web\",\"command\":$command,\"args\":$args}]}}}}" >/dev/null
  if [ "$1" = fixture ]; then k patch deployment hub-selector --type merge --patch '{"spec":{"template":{"spec":{"terminationGracePeriodSeconds":5}}}}' >/dev/null; fi
}
# Every pod is ready and none is on its way out.
settled() {
  k rollout status deployment/hub-selector --timeout=1s >/dev/null 2>&1 &&
    [ "$(k get pods -l app=hub-selector --output json | jq '[.items[] | select(.metadata.deletionTimestamp == null)] as $live | if ($live | length) == (.items | length) then (.items | length) else -1 end')" = "$1" ]
}
ended() {
  k get chaosengine "$engine" --output json | jq -e '(.status.engineStatus == "completed" or .status.engineStatus == "stopped") and .status.experiments[0].verdict != "Awaited"' >/dev/null &&
    k get chaosresult "$engine-pod-delete" --output json | jq -e '.status.experimentStatus.verdict != "Awaited"' >/dev/null
}
started() {
  pod="$(k get chaosengine "$engine" --output jsonpath='{.status.experiments[0].experimentPod}')"
  [ -n "$pod" ] && [ "$(k get pod "$pod" --output jsonpath='{.status.containerStatuses[0].started}' 2>/dev/null)" = true ]
}

# One line a request: the uptime when it was sent, and the status, 000 when no answer came.
k apply --filename - >/dev/null <<'Y'
apiVersion: v1
kind: Pod
metadata: {name: meter, namespace: shop}
spec:
  terminationGracePeriodSeconds: 0
  containers:
    - name: meter
      image: registry.k8s.io/e2e-test-images/agnhost:2.47
      command: [sh, -c]
      args: ['while :; do read -r at _ </proc/uptime; echo "$at $(curl -s -m 1 -o /dev/null -w "%{http_code}" http://hub-selector.shop.svc.cluster.local:8080/health)"; sleep 0.09; done']
Y
k wait --for=condition=Ready pod/meter --timeout=60s >/dev/null

printf 'workload\tattempts\treplicas\trun\tverdict\tpre\thyp\treading\tdeleted\trequests lost\toutages (s)\n' >"$out/runs.tsv"
for cell in "$@"; do
  IFS=: read -r name attempts replicas runs <<<"$cell"
  sed "s/^    attempts: 3$/    attempts: $attempts/" "$repo/fixtures/proposals/complete.yaml" >"$work/proposal-$attempts.yaml"
  [ "$(grep -c "^    attempts: $attempts$" "$work/proposal-$attempts.yaml")" = 1 ]
  package="$work/package-$attempts"
  [ -d "$package" ] || product proposal export "$work/proposal-$attempts.yaml" --to litmus --allow-environment kind-test --output "$package" >/dev/null
  engine="$(sed -n 's/^  name: "\(.*\)"$/\1/p' "$package/manifests/chaosengine.yaml" | head -n 1)"
  workload "$name" "$replicas"
  for run in $(seq "$runs"); do
    directory="$out/$name-a$attempts-r$replicas-$run"
    mkdir "$directory"
    k delete chaosengines,chaosresults --all >/dev/null
    k delete jobs,pods --selector chaosUID >/dev/null
    wait_until settled "$replicas"
    sleep 3
    k apply --filename "$package/manifests/chaosexperiment-pod-delete.yaml" >/dev/null
    k patch chaosexperiment pod-delete --type merge --patch '{"spec":{"definition":{"imagePullPolicy":"IfNotPresent"}}}' >/dev/null
    k apply --filename "$package/manifests/chaosengine.yaml" >/dev/null
    since="$(date -u +%FT%TZ)"
    k patch chaosengine "$engine" --type merge --patch '{"spec":{"engineState":"active"}}' >/dev/null
    wait_until started
    k logs --timestamps --follow --request-timeout=300s "$pod" >"$directory/experiment.log" 2>/dev/null || true
    wait_until ended
    sleep 2
    k get chaosresult "$engine-pod-delete" --output yaml >"$directory/chaosresult.yaml"
    k get chaosengine "$engine" --output yaml >"$directory/chaosengine-after.yaml"
    k logs --timestamps --since-time="$since" meter >"$directory/requests.txt"
    cp "$work/proposal-$attempts.yaml" "$directory/proposal.yaml"
    product result attach "$directory/proposal.yaml" --from "$directory/chaosresult.yaml" --engine "$directory/chaosengine-after.yaml" >"$directory/attach.txt"
    k get chaosresult "$engine-pod-delete" --output json | jq -r \
      --arg cell "$name	$attempts	$replicas	$run" \
      --arg reading "$(sed -n 's/^reading: //p' "$directory/attach.txt")" \
      --arg deleted "$(grep -c 'Killing the following pods' "$directory/experiment.log" || true)" \
      --arg lost "$(awk '$3 != "200"' "$directory/requests.txt" | wc -l)" \
      --arg outages "$(awk '$3 != "200" && from == "" {from = $2} $3 == "200" && from != "" {printf "%s%.1f", sep, $2 - from; sep = " "; from = ""} END {if (from != "") printf "%s>%.1f", sep, $2 - from}' "$directory/requests.txt")" \
      '[$cell, .status.experimentStatus.verdict, .status.probeStatuses[0].status.verdict, .status.probeStatuses[1].status.verdict, $reading, $deleted, $lost, $outages] | join("\t")' |
      tee -a "$out/runs.tsv"
  done
done
