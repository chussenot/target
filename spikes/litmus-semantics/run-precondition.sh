#!/usr/bin/env bash
# Spike, after run.sh: an SOT probe that fails with stopOnFailure: true, next to an OnChaos probe. Is anything deleted?
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
k() { kubectl --context "kind-${KIND_CLUSTER:-litmus-b}" -n tgt-spike "$@"; }
before="$(k get pods -l app=web -o jsonpath='{range .items[*]}{.metadata.uid}{" "}{end}')"
k apply -f - <<'YAML'
apiVersion: litmuschaos.io/v1alpha1
kind: ChaosEngine
metadata: {name: spike-sot, namespace: tgt-spike}
spec:
  engineState: active
  chaosServiceAccount: pod-delete-sa
  appinfo: {appns: tgt-spike, applabel: app=web, appkind: deployment}
  experiments:
    - name: pod-delete
      spec:
        components:
          env:
            - {name: TOTAL_CHAOS_DURATION, value: "20"}
            - {name: CHAOS_INTERVAL, value: "10"}
            - {name: FORCE, value: "false"}
        probe:
          - name: precondition
            type: httpProbe
            mode: SOT
            httpProbe/inputs:
              url: http://web.tgt-spike.svc.cluster.local:8080/hostname
              method: {get: {criteria: "==", responseCode: "503"}}
            runProperties: {probeTimeout: 2s, interval: 1s, attempt: 1, stopOnFailure: true}
          - name: during
            type: httpProbe
            mode: OnChaos
            httpProbe/inputs:
              url: http://web.tgt-spike.svc.cluster.local:8080/hostname
              method: {get: {criteria: "==", responseCode: "200"}}
            runProperties: {probeTimeout: 2s, interval: 1s, attempt: 2, probePollingInterval: 1s}
YAML
for _ in $(seq 90); do
  s="$(k get chaosengine spike-sot -o jsonpath='{.status.engineStatus}')"; [ -n "$s" ] && [ "$s" != initialized ] && break; sleep 2
done
sleep 5
k get chaosengine spike-sot -o jsonpath='{"engineState="}{.spec.engineState}{" engineStatus="}{.status.engineStatus}{" experiments="}{.status.experiments}{"\n"}'
k get chaosresult spike-sot-pod-delete -o yaml > "$here/samples/chaosresult-sot-stop.yaml"
k get chaosresult spike-sot-pod-delete -o jsonpath='{"status="}{.status}{"\n"}'
echo "web pod uids before: $before"
echo "web pod uids after:  $(k get pods -l app=web -o jsonpath='{range .items[*]}{.metadata.uid}{" "}{end}')"
