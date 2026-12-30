#!/usr/bin/env bash
# Spike: engineState transitions of a ChaosEngine under chaos-operator 3.33.0 on a kind cluster.
# Disposable. Usage: KIND_CLUSTER=litmus-b KUBECONFIG=<file> SRC=<dir with chaos-operator and chaos-charts at 3.33.0> ./run.sh
# Needs the images loaded first (scripts/kind.sh load): litmuschaos/{chaos-operator,chaos-runner,go-runner}:3.33.0, agnhost:2.47.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
: "${SRC:?directory holding chaos-operator and chaos-charts at tag 3.33.0}"
k() { kubectl --context "kind-${KIND_CLUSTER:-litmus-b}" "$@"; }
ns=tgt-spike
show() { # one line of engine state, then pods and result
  echo "--- $1"
  k -n $ns get chaosengine spike -o jsonpath='{"engineState="}{.spec.engineState}{" engineStatus="}{.status.engineStatus}{" finalizers="}{.metadata.finalizers}{" annotationCheck="}{.spec.annotationCheck}{" experiments="}{.status.experiments}{"\n"}'
  k -n $ns get pods -l chaosUID --no-headers 2>/dev/null | awk '{print "chaos pod:", $1, $3}' || true
  k -n $ns get chaosresult -o jsonpath='{range .items[*]}{"result "}{.metadata.name}{" phase="}{.status.experimentStatus.phase}{" verdict="}{.status.experimentStatus.verdict}{" history="}{.status.history.passedRuns}{"/"}{.status.history.failedRuns}{"/"}{.status.history.stoppedRuns}{" probes="}{.status.probeStatuses}{"\n"}{end}' 2>/dev/null || true
}

k apply -f "$SRC/chaos-operator/deploy/chaos_crds.yaml" >/dev/null
k apply -f "$SRC/chaos-operator/deploy/rbac.yaml" >/dev/null
sed -e 's#litmuschaos/chaos-operator:ci#litmuschaos/chaos-operator:3.33.0#' \
    -e 's#litmuschaos.docker.scarf.sh/litmuschaos/chaos-runner:ci#litmuschaos/chaos-runner:3.33.0#' \
    "$SRC/chaos-operator/deploy/operator.yaml" | k apply -f - >/dev/null
k -n litmus rollout status deploy/litmus --timeout=120s
k create namespace $ns --dry-run=client -o yaml | k apply -f - >/dev/null
k apply -f "$here/workload.yaml" >/dev/null
sed -e 's#litmuschaos.docker.scarf.sh/litmuschaos/go-runner:3.33.0#litmuschaos/go-runner:3.33.0#' \
    -e 's#imagePullPolicy: Always#imagePullPolicy: IfNotPresent#' \
    "$SRC/chaos-charts/faults/kubernetes/pod-delete/fault.yaml" | k -n $ns apply -f - >/dev/null
k -n $ns rollout status deploy/web --timeout=120s

echo "=== 0. server-side dry runs: what the API server refuses"
dry() { echo "-- $1"; sed "$2" "$here/engine.yaml" | k apply --dry-run=server -f - 2>&1 | tail -1 | cut -c1-260 || true; }
dry "unchanged (carries spec.annotationCheck, unknown to the 3.33.0 types)" 's/^$//'
dry "probeTimeout as an integer" 's/probeTimeout: 2s/probeTimeout: 2/'
dry "responseCode as an integer" 's/responseCode: "200"/responseCode: 200/'
dry "env value as an integer" 's/value: "20"/value: 20/'
dry "headers under httpProbe/inputs" 's/insecureSkipVerify: false/headers: {x-spike: a}/'
dry "engineState: paused" 's/engineState: stop/engineState: paused/'
dry "mode: Sometimes" 's/mode: Continuous/mode: Sometimes/'

echo "=== 1. create with engineState: stop, wait 30 s"
k apply -f "$here/engine.yaml"
sleep 30; show "after create (stop)"
k -n $ns get chaosengine spike -o jsonpath='{"stored httpProbe/inputs: "}{.spec.experiments[0].spec.probe[0].httpProbe/inputs}{"\n"}'
k -n $ns get events --field-selector involvedObject.name=spike --no-headers 2>/dev/null | awk '{print "event:", $4, $6, $7, $8, $9}' || true
web_before="$(k -n $ns get pods -l app=web -o jsonpath='{range .items[*]}{.metadata.uid}{" "}{end}')"

echo "=== 2. patch to active, abort after the first deletion"
k -n $ns patch chaosengine spike --type merge -p '{"spec":{"engineState":"active"}}'
sleep 5; show "5 s after active"
for _ in $(seq 60); do
  [ "$(k -n $ns get chaosresult spike-pod-delete -o jsonpath='{.status.experimentStatus.phase}' 2>/dev/null)" = Running ] && break; sleep 2
done
sleep 6; show "running"
k -n $ns patch chaosengine spike --type merge -p '{"spec":{"engineState":"stop"}}'
sleep 45; show "45 s after stop while running"
k -n $ns get chaosresult spike-pod-delete -o yaml > "$here/samples/chaosresult-aborted.yaml"

echo "=== 3. patch to active again, let it complete"
k -n $ns patch chaosengine spike --type merge -p '{"spec":{"engineState":"active"}}'
for _ in $(seq 90); do
  [ "$(k -n $ns get chaosengine spike -o jsonpath='{.status.engineStatus}')" = completed ] && break; sleep 2
done
sleep 5; show "after completion"
k -n $ns get chaosresult spike-pod-delete -o yaml > "$here/samples/chaosresult-pass.yaml"
k -n $ns get chaosengine spike -o yaml > "$here/samples/chaosengine-completed.yaml"
web_after="$(k -n $ns get pods -l app=web -o jsonpath='{range .items[*]}{.metadata.uid}{" "}{end}')"
echo "web pod uids before: $web_before"; echo "web pod uids after:  $web_after"
k -n $ns get events --field-selector involvedObject.name=spike --no-headers | awk '{print "event:", $1, $3}' | sort | uniq -c
