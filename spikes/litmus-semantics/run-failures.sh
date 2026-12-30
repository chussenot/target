#!/usr/bin/env bash
# Spike, after run.sh: a probe that fails (it expects 503 from a service that answers 200), without and with stopOnFailure. Writes the ChaosResults to samples/.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
k() { kubectl --context "kind-${KIND_CLUSTER:-litmus-b}" -n tgt-spike "$@"; }
for variant in fail stoponfail; do
  stop=false; [ $variant = stoponfail ] && stop=true
  sed -e "s/name: spike$/name: spike-$variant/" -e 's/engineState: stop/engineState: active/' -e '/annotationCheck/d' \
      -e 's/responseCode: "200"/responseCode: "503"/' -e "s/stopOnFailure: false/stopOnFailure: $stop/" "$here/engine.yaml" | k apply -f -
done
for _ in $(seq 120); do
  a="$(k get chaosengine spike-fail -o jsonpath='{.status.engineStatus}')"; b="$(k get chaosengine spike-stoponfail -o jsonpath='{.status.engineStatus}')"
  [ "$a" != initialized ] && [ "$b" != initialized ] && [ -n "$a" ] && [ -n "$b" ] && break; sleep 2
done
sleep 5
for variant in fail stoponfail; do
  k get chaosengine spike-$variant -o jsonpath='{"engine "}{.metadata.name}{" engineState="}{.spec.engineState}{" engineStatus="}{.status.engineStatus}{" experiments="}{.status.experiments}{"\n"}'
  k get chaosresult spike-$variant-pod-delete -o yaml > "$here/samples/chaosresult-$variant.yaml"
  k get chaosresult spike-$variant-pod-delete -o jsonpath='{"result labels="}{.metadata.labels}{"\n status="}{.status}{"\n"}'
done
