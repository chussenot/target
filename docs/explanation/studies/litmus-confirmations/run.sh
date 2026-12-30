#!/usr/bin/env bash
# Runs the confirmations of docs/explanation/studies/litmus-confirmations.md and writes outputs/.
#
#   mise run litmus -- up && docs/explanation/studies/litmus-confirmations/run.sh [CASE...]
#
# Test only. One namespace per case, on the kind cluster scripts/litmus.sh created and on no
# other: `litmus.sh kubeconfig` refuses when it does not exist, and every kubectl command names
# its kubeconfig and its context. Each case writes, in outputs/<case>/: applied.yaml, what was
# applied; result.yaml and engine.yaml, the ChaosResult and the ChaosEngine afterwards, as
# `kubectl get -o yaml` exports them; experiment.log, with the time of each line; facts.txt.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(cd "$here/../../../.." && pwd -P)"
kubeconfig="$("$repo/scripts/litmus.sh" kubeconfig)"
k() { kubectl --kubeconfig "$kubeconfig" --context kind-target-litmus "$@"; }
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# --- What a case is made of. Defaults: the form ADR 0023 and 0027 give, on 10 s. ------------
defaults() {
  case="$1" ns="c-$1" engine="c-$1"
  replicas=2 workload=deployment start=0 deadline=120
  duration=10 interval=10 perc=0 sequence=parallel ramp=0 order=random timeout=60
  selector=app=hub-selector kind=deployment components="" stop_hyp=true attempt=2
  probes=(answers) url="http://hub-selector.$ns.svc.cluster.local:8080/health"
  extra=() fault=yes
}

# The two probes of ADR 0027 for the probe $1 of a proposal, on the URL $2, timeout $3.
pair() {
  cat <<Y
          - name: pre-$1
            type: httpProbe
            mode: SOT
            httpProbe/inputs:
              url: $2
              insecureSkipVerify: false
              method: {get: {criteria: "==", responseCode: "200"}}
            runProperties: {probeTimeout: $3, interval: 1s, attempt: $attempt, stopOnFailure: true}
          - name: hyp-$1
            type: httpProbe
            mode: Continuous
            httpProbe/inputs:
              url: $2
              insecureSkipVerify: false
              method: {get: {criteria: "==", responseCode: "200"}}
            runProperties: {probeTimeout: $3, interval: 1s, attempt: $attempt, probePollingInterval: 1s, stopOnFailure: $stop_hyp}
Y
}

engine_yaml() {
  cat <<Y
apiVersion: litmuschaos.io/v1alpha1
kind: ChaosEngine
metadata:
  name: $engine
  namespace: $ns
  labels:
    target.internal/proposal-id: tgt-hub-selector-0123456789
    target.internal/proposal-digest: abcdef012345
    target.internal/tool-version: 0.2.0
    target.internal/litmus-version: 3.33.0
  annotations:
    target.internal/environment: kind-test
spec:
  engineState: stop
  appinfo: {appns: $ns, applabel: "$selector", appkind: $kind}
  chaosServiceAccount: litmus-runner
  jobCleanUpPolicy: retain
  experiments:
    - name: pod-delete
      spec:
        components:
$components          statusCheckTimeouts: {delay: 2, timeout: $timeout}
          env:
            - {name: TOTAL_CHAOS_DURATION, value: "$duration"}
            - {name: CHAOS_INTERVAL, value: "$interval"}
            - {name: FORCE, value: "false"}
            - {name: PODS_AFFECTED_PERC, value: "$perc"}
            - {name: SEQUENCE, value: "$sequence"}
            - {name: RAMP_TIME, value: "$ramp"}
            - {name: RANDOMNESS, value: "false"}
            - {name: POD_TERMINATION_ORDER, value: "$order"}
            - {name: DEFAULT_HEALTH_CHECK, value: "true"}
        probe:
Y
  local probe name probe_url probe_timeout
  for probe in "${probes[@]}"; do
    read -r name probe_url probe_timeout <<<"$probe"
    pair "$name" "${probe_url:-$url}" "${probe_timeout:-2s}"
  done
}

# The fixture workload and the service account of the harness, in the namespace of the case.
workload_yaml() {
  sed -e "s/\bshop\b/$ns/g" -e "s/replicas: 2/replicas: $replicas/" \
    -e '/^  template:/,/^    spec:/s/labels: {app: hub-selector}/labels: {app: hub-selector, backstage.io\/kubernetes-id: hub-selector}/' \
    "$repo/scripts/litmus/workload.yaml" |
    case "$workload" in
      deployment) cat ;;
      statefulset) sed -e 's/kind: Deployment/kind: StatefulSet/' -e 's/^  replicas:/  serviceName: hub-selector\n&/' ;;
      daemonset) sed -e 's/kind: Deployment/kind: DaemonSet/' -e '/^  replicas:/d' ;;
    esac |
    if [ "$start" = 0 ]; then cat; else
      # Every pod takes $start seconds to answer after it is made.
      sed "s#args: \[netexec.*#command: [sh, -c, 'sleep $start; exec /agnhost netexec --http-port=8080']#"
    fi
  echo "---"
  sed "s/\bshop\b/$ns/g" "$repo/scripts/litmus/service-account.yaml"
}

pods() { k -n "$ns" get pods -l '!chaosUID' --sort-by=.metadata.name -o custom-columns=NAME:.metadata.name,OWNER:.metadata.ownerReferences[0].kind,UID:.metadata.uid,CREATED:.metadata.creationTimestamp --no-headers; }
status_of() { k -n "$ns" get chaosengine "$engine" -o jsonpath='{.status.engineStatus}' 2>/dev/null || true; }
experiment_pod() { k -n "$ns" get pods -l "chaosUID,app.kubernetes.io/component=experiment-job" -o name 2>/dev/null | head -n 1; }
# until_ SECONDS COMMAND...: polls twice a second.
until_() { local end=$((SECONDS + $1)); shift; until "$@"; do ((SECONDS < end)) || return 1; sleep 0.5; done; }

setup() {
  out="$here/outputs/$case" facts="$here/outputs/$case/facts.txt"
  rm -rf "$out"; mkdir -p "$out"
  workload_yaml >"$work/$case.yaml"
  local file
  for file in "${extra[@]}"; do echo "---"; cat "$here/manifests/$file.yaml"; done >>"$work/$case.yaml"
  k apply -f <(sed -n '1,/^---/p' "$work/$case.yaml") >/dev/null
  k -n "$ns" apply -f "$work/$case.yaml" >/dev/null 2>&1 || k -n "$ns" apply -f "$work/$case.yaml" >/dev/null
  [ "$fault" = no ] || "$repo/scripts/litmus.sh" fault | k -n "$ns" apply -f - >/dev/null
  engine_yaml >"$work/$case.engine.yaml"
  { cat "$work/$case.yaml"; echo "---"; cat "$work/$case.engine.yaml"; } >"$out/applied.yaml"
  k -n "$ns" wait --for=condition=Ready pods --all --timeout=120s >/dev/null
  { echo "# pods before"; pods; } >"$facts"
  k -n "$ns" apply -f "$work/$case.engine.yaml" >/dev/null
}
start() { k -n "$ns" patch chaosengine "$engine" --type merge -p '{"spec":{"engineState":"active"}}' >/dev/null; }
finished() { [[ "$(status_of)" == completed || "$(status_of)" == stopped ]]; }
has_pod() { [ -n "$(experiment_pod)" ]; }
follow() {
  until_ "$deadline" has_pod || return 0
  local pod; pod="$(experiment_pod)"
  k -n "$ns" get "$pod" -o jsonpath='{"# experiment pod\nimage: "}{.spec.containers[0].image}{"\nlabels: "}{.metadata.labels}{"\nenv: "}{range .spec.containers[0].env[*]}{.name}={.value}{" "}{end}{"\n"}' >>"$facts"
  k -n "$ns" wait --for=jsonpath='{.status.containerStatuses[0].started}'=true "$pod" --timeout=60s >/dev/null 2>&1 || true
  k -n "$ns" logs --timestamps --follow "$pod" >"$out/experiment.log" 2>&1 || true
}
record() {
  k -n "$ns" get chaosengine "$engine" -o yaml >"$out/engine.yaml"
  k -n "$ns" get chaosresult "$engine-pod-delete" -o yaml >"$out/result.yaml" 2>/dev/null || echo "# no ChaosResult" >"$out/result.yaml"
  {
    echo "# pods after"; pods
    echo "# deletions in the experiment log"; grep -c 'Killing the following pods' "$out/experiment.log" || true
    echo "# events of the engine, the result and the budget"
    k -n "$ns" get events --sort-by=.firstTimestamp -o custom-columns=FIRST:.firstTimestamp,KIND:.involvedObject.kind,REASON:.reason,MESSAGE:.message --no-headers | grep -E ' Chaos(Engine|Result) |Killing' || true
  } >>"$facts"
  echo "ran  $case: $(k -n "$ns" get chaosresult "$engine-pod-delete" -o jsonpath='{.status.experimentStatus.phase}/{.status.experimentStatus.verdict} targets={.status.history.targets} probes={range .status.probeStatuses[*]}{.name}:{.status.verdict} {end}' 2>&1)"
}
run_case() {
  setup
  start
  follow
  until_ "$deadline" finished || echo "# not finished after $deadline s: $(status_of)" >>"$facts"
  sleep 2 # the last event and the last write of the result
  record
  k delete namespace "$ns" --wait=false >/dev/null
}

# --- The cases ------------------------------------------------------------------------------
answers() { echo "http://answers.$ns.svc.cluster.local:8080/$1"; }

pair_pass() { # Exactly the export of `complete`: 30 s, 10 s; and a name of 48 characters.
  defaults pair-pass; engine=tgt-hub-selector-long-012345678901-abcdef0123456
  duration=30
  setup
  sleep 10
  { echo "# 10 s after applying the stopped engine"; echo "engineStatus: '$(status_of)'"; echo "chaos pods: $(k -n "$ns" get pods -l chaosUID --no-headers 2>/dev/null | wc -l)"; echo "ChaosResults: $(k -n "$ns" get chaosresults --no-headers 2>/dev/null | wc -l)"; } >>"$facts"
  start
  until_ 60 has_pod
  k -n "$ns" get pods,jobs -l chaosUID -o jsonpath='{range .items[*]}{"# labels of "}{.kind}{" "}{.metadata.name}{"\n"}{.metadata.labels}{"\n"}{end}' >>"$facts"
  follow
  until_ "$deadline" finished
  sleep 2; record
  k delete namespace "$ns" --wait=false >/dev/null
}
# The target stops answering because of the deletion: both replicas go, new ones take 15 s.
pair_fault() { defaults pair-fault; duration=30 perc=100 start=15; run_case; }
# The hypothesis probe fails for a reason of its own, as early as it can.
pair_before() { defaults pair-before; extra=(answers) attempt=1 url="$(answers once/a)"; run_case; }
pair_before_retry() { defaults pair-before-retry; extra=(answers) attempt=2 url="$(answers once/a)"; run_case; }
# The same with a wait before the fault, which the export never writes: nothing is deleted.
pair_before_ramp() { defaults pair-before-ramp; extra=(answers) attempt=1 url="$(answers once/a)" ramp=30; run_case; }
# Two probes of a proposal: the first hypothesis probe fails while the second precondition runs.
pair_before_two() { defaults pair-before-two; extra=(answers) attempt=1; probes=("a $(answers once/a) 2s" "b $(answers slow) 20s"); run_case; }
pair_precondition() { defaults pair-precondition; extra=(answers) url="$(answers down)"; run_case; }
# A person patches `stop` after the first deletion.
pair_aborted() {
  defaults pair-aborted; duration=30
  setup; start; follow & local follower=$!
  injected() { grep -q 'Killing the following pods' "$out/experiment.log" 2>/dev/null; }
  until_ 60 injected
  k -n "$ns" patch chaosengine "$engine" --type merge -p '{"spec":{"engineState":"stop"}}' >/dev/null
  wait "$follower"; until_ 60 finished; sleep 2; record
  k delete namespace "$ns" --wait=false >/dev/null
}
fail_nostop() { defaults fail-nostop; extra=(answers) url="$(answers once/a)" stop_hyp=false; run_case; }

order_alphabetical() { defaults order-alphabetical; order=alphabetical replicas=6 duration=30; run_case; }
order_serial() { defaults order-alphabetical-serial; order=alphabetical replicas=3 perc=100 sequence=serial interval=2; run_case; }
order_reverse() { defaults order-reverse-serial; order=reverse replicas=3 perc=100 sequence=serial interval=2; run_case; }
order_unknown() { defaults order-unknown; order=sideways replicas=3; run_case; }
sequence_unknown() { defaults sequence-unknown; sequence=sideways; run_case; }
image() { defaults experiment-image; components=$'          experimentImage: docker.io/litmuschaos/go-runner:3.33.0\n'; run_case; }
selector_one() { defaults selector-one; extra=(other-tier) perc=100; run_case; }
selector_two() { defaults selector-two; extra=(other-tier) perc=100 selector=app=hub-selector,tier=web; run_case; }
# The key Backstage writes. Only the pod template of hub-selector gets the label.
selector_kubernetes_id() { defaults selector-kubernetes-id; extra=(other-tier) perc=100 selector=backstage.io/kubernetes-id=hub-selector; run_case; }
kind_statefulset() { defaults kind-statefulset; workload=statefulset kind=statefulset; run_case; }
kind_daemonset() { defaults kind-daemonset; workload=daemonset kind=daemonset attempt=10; run_case; }
percent_50() { defaults percent-50; perc=50; run_case; }
percent_99() { defaults percent-99; perc=99; run_case; }
percent_1() { defaults percent-1; perc=1; run_case; }
# The deleted pod does not come back within the recovery observation; the other one answers.
error_recovery() { defaults error-recovery; start=20 timeout=6; run_case; }
error_no_pod() { defaults error-no-pod; selector=app=nothing timeout=6; run_case; }
budget() {
  defaults budget; extra=(budget)
  setup
  local pod; pod="$(k -n "$ns" get pods -l app=hub-selector -o jsonpath='{.items[0].metadata.name}')"
  sleep 2
  { echo "# the budget, then an eviction of $pod through the eviction API"
    k -n "$ns" get poddisruptionbudget hub-selector
    echo "{\"apiVersion\":\"policy/v1\",\"kind\":\"Eviction\",\"metadata\":{\"name\":\"$pod\",\"namespace\":\"$ns\"}}" |
      k create --raw "/api/v1/namespaces/$ns/pods/$pod/eviction" -f - 2>&1 || true; } >>"$facts"
  start; follow; until_ "$deadline" finished; sleep 2; record
  k delete namespace "$ns" --wait=false >/dev/null
}
role_reduced() { defaults role-reduced; extra=(role-reduced); run_case; }
role_reduced_stop() { defaults role-reduced-stop; extra=(role-reduced answers) attempt=1 url="$(answers once/a)"; run_case; }

# The same engine twice: the first run deletes a pod, the second stops at the precondition.
rerun() {
  defaults rerun; extra=(answers) attempt=1 url="$(answers once/a)"
  setup; start; follow; until_ "$deadline" finished; sleep 2
  k -n "$ns" get chaosresult "$engine-pod-delete" -o yaml >"$out/result-first.yaml"
  mv "$out/experiment.log" "$out/experiment-first.log"
  start
  until_ 30 has_pod
  follow; until_ "$deadline" finished; sleep 2; record
  k delete namespace "$ns" --wait=false >/dev/null
}

# An engine set to active in a namespace that holds no ChaosExperiment, then the fault applied.
waiting() {
  defaults waiting-engine; fault=no
  setup; start; sleep 12
  { echo "# 12 s after active, no ChaosExperiment in the namespace"; echo "engineStatus: '$(status_of)'"
    echo "chaos pods: $(k -n "$ns" get pods -l chaosUID --no-headers 2>/dev/null | wc -l)"
    k -n litmus logs deployment/chaos-operator-ce --since=30s | grep "$ns" | grep "not found" | tail -n 3 || true
    echo "# the fault is applied, and nothing else, at $(date -u +%FT%TZ)"; } >>"$facts"
  "$repo/scripts/litmus.sh" fault | k -n "$ns" apply -f - >/dev/null
  follow; until_ "$deadline" finished; sleep 2; record
  k delete namespace "$ns" --wait=false >/dev/null
}
# 64 characters: one more than a label value holds.
name_64() {
  defaults name-64; engine="$(printf 'n%.0s' $(seq 64))"
  setup; start; sleep 8
  : >"$out/experiment.log"
  { echo "# 8 s after active, a name of 64 characters"; echo "engineStatus: '$(status_of)'"
    k -n litmus logs deployment/chaos-operator-ce --since=30s | grep "$ns" | grep "must be no more than" | tail -n 1 || true; } >>"$facts"
  record
  k delete namespace "$ns" --wait=false >/dev/null
}

# The 13 manifests of the operator-mode spike under both validation modes, then the two fields
# on which the published CRD files differ, under the CRDs of each file.
dry_runs() {
  local out="$here/outputs/dry-runs.txt" file mode crds="$work/operator-crds.yaml" field
  k create namespace demo --dry-run=client -o yaml | k apply -f - >/dev/null
  {
    for mode in strict ignore; do
      echo "## kubectl apply --dry-run=server --validate=$mode, CRDs of litmus-operator-v3.33.0.yaml"
      for file in "$repo"/spikes/litmus-operator-mode/cases/*.yaml; do
        echo "$(basename "$file"): $(k apply --dry-run=server --validate="$mode" -f "$file" 2>&1 | tr '\n' ' ' | cut -c1-400)"
      done
    done
    curl -fsS --output "$crds" https://raw.githubusercontent.com/litmuschaos/chaos-operator/3.33.0/deploy/chaos_crds.yaml
    echo "b78460035ed3ae759a5b0234c151881f8e5153aa6a06738448ee28dc3ec8002a  $crds" | sha256sum --check --quiet
    defaults dry; ns=demo
    for file in pages operator; do
      if [ "$file" = operator ]; then
        k apply --server-side -f "$crds" >/dev/null
        sleep 5
      fi
      # labelMatchMode twice: on appinfo, and on the selector form that replaces appinfo.
      for field in "labelMatchMode: intersection" "selectors, labelMatchMode: intersection" "initialDelaySeconds: 1" "headers: {x-a: b}"; do
        case "$field" in
          selectors*) engine_yaml | sed "s/^  appinfo: .*/  selectors: {workloads: [{kind: deployment, namespace: demo, labels: app=hub-selector, ${field#*, }}]}/" ;;
          label*) engine_yaml | sed "s/appkind: deployment}/appkind: deployment, $field}/" ;;
          initial*) engine_yaml | sed "s/stopOnFailure: true}/stopOnFailure: true, $field}/" ;;
          headers*) engine_yaml | sed "s/^\( *\)insecureSkipVerify: false/&\n\1$field/" ;;
        esac >"$work/field.yaml"
        for mode in strict ignore; do
          echo "## $field, CRDs of $([ "$file" = pages ] && echo litmus-operator-v3.33.0.yaml || echo chaos-operator 3.33.0 deploy/chaos_crds.yaml), --validate=$mode"
          # The object as the API server would store it: a field that is not in it was dropped.
          if k apply --dry-run=server --validate="$mode" -f "$work/field.yaml" -o yaml >"$work/answer" 2>&1; then
            grep -E "^    *(labelMatchMode|initialDelaySeconds|headers):" "$work/answer" ||
              echo "accepted, and the field is not in the object"
          else
            cut -c1-400 "$work/answer"
          fi
        done
      done
    done
  } | sed -e "s#$repo/##g" -e "s#$work/##g" >"$out"
  # The CRDs of the harness again.
  "$repo/scripts/litmus.sh" install >/dev/null
  k delete namespace demo --wait=false >/dev/null
  echo "ran  dry-runs"
}

batches=(
  "pair_pass pair_fault pair_before pair_before_retry pair_before_ramp"
  "pair_before_two pair_precondition pair_aborted fail_nostop budget"
  "order_alphabetical order_serial order_reverse order_unknown sequence_unknown image"
  "selector_one selector_two selector_kubernetes_id kind_statefulset kind_daemonset percent_50 percent_99"
  "percent_1 error_recovery error_no_pod role_reduced role_reduced_stop waiting"
  "name_64 rerun" "dry_runs"
)
[ $# = 0 ] || batches=("$*")
# experimentImage under a name the fault file does not use: the same image, one more name.
docker exec target-litmus-control-plane ctr --namespace k8s.io images tag --force \
  litmuschaos.docker.scarf.sh/litmuschaos/go-runner:3.33.0 docker.io/litmuschaos/go-runner:3.33.0 >/dev/null 2>&1
failed=0
for batch in "${batches[@]}"; do
  jobs=()
  for one in $batch; do ("$one") & jobs+=("$!"); done
  for job in "${jobs[@]}"; do wait "$job" || failed=1; done
done
exit "$failed"
