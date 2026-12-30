---
title: "Spike: Litmus pod deletion semantics"
description: What a ChaosEngine, the pod-delete fault, an inline HTTP probe and a ChaosResult do on Litmus 3.33.0, read from source and run on kind.
audience: contributors
status: complete
updated: 2026-12-30
---

# Spike: Litmus pod deletion semantics

## Question

On the latest stable Litmus 3.x: can a ChaosEngine be created stopped and started later, what does
`annotationCheck` require, which tunables of pod deletion decide what is deleted, how and for how
long, what is the inline HTTP probe schema, and what does a ChaosResult hold
([change brief](../brief-experiment-proposals.md) §13, questions 3 to 7)?

## Method

Source read at the pinned tags. Then a run on a kind cluster of its own (`litmus-b`, Kubernetes
1.37.0, kubectl 1.37.4): the CRDs, RBAC and operator of `chaos-operator/deploy` at 3.33.0, the
`pod-delete` ChaosExperiment of chaos-charts 3.33.0, a three-replica fixture Deployment, and five
engines. Code, manifests, logs and the exported results are in `spikes/litmus-semantics/`
(`run.sh`, `run-failures.sh`, `run-precondition.sh`, `samples/`). The cluster was deleted afterwards.

Each statement below is marked **ran** (observed on the cluster) or **read** (source only).

## Evidence

| Repository | Tag | Commit | Date |
|---|---|---|---|
| [litmus](https://github.com/litmuschaos/litmus/tree/3.33.0) | 3.33.0, the highest tag | `c367faf` | 2026-10-15 |
| [chaos-operator](https://github.com/litmuschaos/chaos-operator/tree/3.33.0) | 3.33.0 (3.34.0 is the same commit) | `01a76ca` | 2025-11-18 |
| [chaos-runner](https://github.com/litmuschaos/chaos-runner/tree/3.33.0) | 3.33.0 | `173b5ff` | 2025-04-02 |
| [litmus-go](https://github.com/litmuschaos/litmus-go/tree/3.33.0) | 3.33.0 (3.34.0 is the same commit) | `fd7e7a5` | 2026-10-14 |
| [chaos-charts](https://github.com/litmuschaos/chaos-charts/tree/3.33.0) | 3.33.0 | `ce7338e` | 2026-10-27 |

Images run: `litmuschaos/chaos-operator`, `chaos-runner` and `go-runner`, all `3.33.0`, pulled from
Docker Hub and loaded into the node. Files read: `controllers/chaosengine_controller.go`,
`api/litmuschaos/v1alpha1/*_types.go` and `deploy/chaos_crds.yaml` (operator);
`pkg/utils/{engineHelper,environment,experimentHelper}.go` (runner);
`chaoslib/litmus/pod-delete/lib/pod-delete.go`, `pkg/generic/pod-delete/environment/environment.go`,
`pkg/utils/common/{pods,common}.go`, `pkg/probe/{probe,httpprobe}.go`, `pkg/result/chaosresult.go`,
`pkg/types/types.go` (litmus-go); `faults/kubernetes/pod-delete/fault.yaml` (charts).

Not verified: whether 3.33.0 is published as a GitHub release (the releases API was not reachable;
tags were read with `git ls-remote`). The operator ran cluster-wide, not with `WATCH_NAMESPACE`.

## Answer

### 3. `engineState: stop` at creation

`Reconcile` acts on five pairs of `spec.engineState` and `status.engineStatus`. A new engine with
`stop` has an empty status, matches none, and nothing happens.

| Step | Observed | |
|---|---|---|
| Create with `stop`, wait 30 s | `engineStatus` empty, no finalizer, no pod, no event | ran |
| Patch to `active` | `initialized`, finalizer added, `<engine>-runner` pod, then a Job `pod-delete-<6 random>`; the first deletion came within 30 s | ran |
| Patch to `stop` while running | chaos pods deleted (SIGTERM), `engineStatus: stopped`, experiment `Forcefully Aborted`, finalizer removed | ran |
| Patch to `active` again | event `RestartInProgress`, a new runner and Job, same engine UID, same ChaosResult | ran |
| Completion | the operator itself writes `engineState: stop`, `engineStatus: completed` | ran |
| `engineState` omitted | accepted, and `initEngine` defaults it to `active` | ran (dry run), read |

Applying is therefore not starting. The CRD accepts only `active` or `stop` (ran).

### 4. `annotationCheck`

It no longer exists. The field, and every use of the `litmuschaos.io/chaos` annotation, are in
chaos-operator 2.14.0 and absent from 3.0.0 onwards; at 3.33.0 only a stale comment remains.
The CRD keeps unknown fields under `spec`, so `annotationCheck: "true"` is accepted and stored, has
no effect, and is silently dropped at the operator's first update (ran: the fixture Deployment
carried no annotation and its pods were deleted). No workload kind is checked for an opt-in.
`mkdocs/docs/experiments` of litmus 3.33.0 still shows the field in old examples.

### 5. Tunables of pod-delete

Defaults differ between the ChaosExperiment manifest and the code, which applies when a variable
is absent or empty. All `env` values are strings (an integer is refused, ran).

| Variable | Manifest | Code | Decides |
|---|---|---|---|
| `TOTAL_CHAOS_DURATION` | `"15"` | 30 | **how long**: rounds repeat while elapsed seconds are below it |
| `CHAOS_INTERVAL` | `"5"` | 10 | **how long**: wait after each round; `a-b` with `RANDOMNESS` |
| `FORCE` | `"true"` | false | **how**: `true` deletes with grace period 0 |
| `PODS_AFFECTED_PERC` | `""` | 0 | **what**: `max(1, floor(n × p / 100))` pods per round, `a-b` picks at random |
| `TARGET_PODS` | `""` | `""` | **what**: pod names; overrides the label, the percentage and `NODE_LABEL` |
| `NODE_LABEL` | `""` | `""` | **what**: only pods on matching nodes; lists nodes, a cluster-scoped read |
| `SEQUENCE` | `"parallel"` | parallel | **how**: `serial` deletes one by one, `random` picks one of the two |
| `RAMP_TIME` | `""` | 0 | **how long**: seconds waited before and after |
| `POD_TERMINATION_ORDER` | absent | random | **what**: `alphabetical`, `reverse`; new in 3.33.0 |
| `INTER_POD_KILL_INTERVAL_SECONDS` | absent | 0 | **how**: serial only; new in 3.33.0 |
| `RANDOMNESS` | absent | false | **how long**: random interval |
| `DEFAULT_HEALTH_CHECK` | `"false"` | true | pre and post status check of the workload |
| `TARGET_CONTAINER` | `""` | `""` | nothing: pod-delete does not read it |

A round selects pods again, deletes them, waits the interval, then waits until the owner's pods
run (`statusCheckTimeouts`, 180 s by default; a timeout gives verdict `Error`; read). With duration
20 and interval 10, one round ran, not two (ran). Which pods are picked is random (read).

Selection (read): `appinfo.applabel` is split on commas and **each part is a separate selector,
united**; pods are then filtered by owner kind `appkind` (`deployment`, `statefulset`, `daemonset`,
`deploymentconfig`, `rollout`). `labelMatchMode: intersection` is in the Go types, but the
`chaos_crds.yaml` of chaos-operator 3.33.0 refuses it as an unknown field, while
`litmus-operator-v3.31.0.yaml` of the litmus repository declares it, on `selectors.workloads[]` and
not on `appinfo` ([ran again](litmus-confirmations.md#the-api-server)). `appkind` and `applabel` go
together, or the operator sets the engine to `stop`. An `appinfo` with only `appns` targets any pod
of the namespace.

### 6. Inline HTTP probe

`spec.experiments[].spec.probe[]`: `name`, `type: httpProbe`, `mode`, `httpProbe/inputs`,
`runProperties`, all required.

| Field | Type | Notes |
|---|---|---|
| `mode` | string | `SOT`, `EOT`, `Edge`, `Continuous`, `OnChaos`; anything else refused (ran) |
| `httpProbe/inputs.url` | string | required; passed through Go `text/template` |
| `httpProbe/inputs.insecureSkipVerify` | boolean | |
| `httpProbe/inputs.method.get.criteria` | string | `==`, `!=`, also `<`, `>`, `oneOf`, `between` |
| `httpProbe/inputs.method.get.responseCode` | string | an integer is refused (ran) |
| `runProperties.probeTimeout`, `interval` | string | required; Go durations such as `2s`; an integer is refused (ran) |
| `runProperties.probePollingInterval`, `initialDelay` | string | durations |
| `runProperties.attempt`, `retry` | integer | tries before the probe fails; `attempt` wins |
| `runProperties.stopOnFailure` | boolean | default false |

There is **no `headers` field**: the API server refuses one (ran, `samples/run.log`). `initialDelaySeconds` is refused too by the CRDs of this run ([ran again](litmus-confirmations.md#the-api-server)).

`Continuous` starts before the fault and runs until the post-chaos check: it covers every deletion
and the recovery after the last one. `OnChaos` starts at injection and stops after
`TOTAL_CHAOS_DURATION` seconds, which can be before the last round ends. Both stop at their first
failure. `Continuous` is the mode for "keeps answering during the fault".

`stopOnFailure: false`: the fault goes on and the verdict is `Fail` at the end (ran).
`stopOnFailure: true`: the experiment stops. On an `SOT` probe nothing is deleted (ran); on a
`Continuous` probe the experiment patches its own engine to `stop` (ran).

### 7. ChaosResult

One object per engine and experiment, named `<engine>-<experiment>`, **overwritten by each run**.

| Run | `verdict` | `phase` | Probe verdicts | |
|---|---|---|---|---|
| In progress | `Awaited` | `Running` | `Awaited` | ran |
| Completed, probes passed | `Pass` | `Completed` | `Passed` | ran |
| A probe failed | `Fail` | `Completed_With_Probe_Failure` | `Failed` | ran |
| Aborted by patching `stop` | `Stopped` | `Stopped` | `N/A` | ran |
| Stopped by `stopOnFailure` | `Stopped` | `Stopped` | `Failed` on that probe, `N/A` after | ran |
| Experiment error | `Error` | `Error`, with `errorOutput.errorCode` and `reason` | `N/A` | read |

`probeStatuses[]` holds `name`, `type`, `mode`, `status.verdict`, `status.description`.
`history` holds `passedRuns`, `failedRuns`, `stoppedRuns` (cumulative) and `targets`.
An aborted run is distinguishable from a failed one, and from a probe-triggered stop.

Identifiers: `metadata.uid` and `metadata.name` survive reruns; label `chaosUID` is the engine's
UID and changes when the engine is recreated; labels `job-name` and `controller-uid` identify one
run. The engine's own labels are copied to the Job, the pod and the ChaosResult (ran), but a
`Stopped` result keeps only `chaosUID` (ran). **The result holds no time of the run**: only the
engine does, in `status.experiments[].lastUpdateTime`. Export:
`kubectl get chaosresult <engine>-pod-delete -n <ns> -o yaml`, with the engine for the time.

## Confidence

High for questions 3, 4, 6 and 7, run on the pinned images. Medium for the selection rules, ranges,
`serial`, `TARGET_PODS`, `NODE_LABEL` and the `Error` verdict, read only. Unknown: behaviour under a
GitOps controller.

## Effect on the design

- **`engineState: stop` (§5.6): confirmed.** The README says: start with
  `kubectl patch chaosengine <name> -n <ns> --type merge -p '{"spec":{"engineState":"active"}}'`,
  stop with the same patch to `stop`. Always write the field: omitted means `active`. To state
  as untested: a GitOps controller that reverts drift would turn a manual `active` back to `stop`,
  which aborts the run.
- **`annotationCheck` (§5.6): contradicted.** Recommendation: do not emit it, and never say the
  workload owner opted in. The remaining opt-in is the service account the owner supplies in the
  namespace. Overturn in the ADR and raise at the gate.
- **Tunables to write out**, all quoted strings: `TOTAL_CHAOS_DURATION`, `CHAOS_INTERVAL`, `FORCE`,
  `PODS_AFFECTED_PERC`, `SEQUENCE`, `RAMP_TIME`, `RANDOMNESS: "false"`, `POD_TERMINATION_ORDER`,
  `DEFAULT_HEALTH_CHECK`, plus `appinfo.appns`, `applabel`, `appkind` and `statusCheckTimeouts`.
  Refuse ranges and `random`. Leave `TARGET_PODS` and `NODE_LABEL` out and say so: empty equals
  absent. The contract's "duration" and "interval" bound rounds, not a count of deletions.
- **Selector: contradicts §4.3 in part.** A `backstage.io/kubernetes-label-selector` with several
  requirements cannot be exported faithfully: Litmus unites them. Recommendation: export one
  equality requirement, refuse the rest as an unsupported parameter, unless the pinned CRD copy
  declares `labelMatchMode` (question 1).
- **Probes.** First an `SOT` probe with `stopOnFailure: true` as the precondition, then a
  `Continuous` probe as the hypothesis, optionally an `EOT` probe for recovery. A `Continuous`
  failure does not say whether it came before the fault; the `SOT` probe narrows that and does
  not settle it: a target that answers once and stops before the first deletion ends the same
  way, as `samples/chaosresult-stoponfail.yaml` shows for a probe that owed nothing to the
  deletion. The two probes were each run alone, never as the pair the export writes.
- **§4.6 and Appendix A: contradicted.** No header can be emitted at all in operator mode.
  Refuse a URL containing `{{`.
- **Result document** keeps: name, namespace, `uid`, `chaosUID`, `job-name` when present,
  `spec.engine`, `spec.experiment`, `phase`, `verdict`, `probeSuccessPercentage`, `errorOutput`,
  the probe statuses, the three counters. Bind by the engine name, which must carry id and digest;
  labels are only corroboration. `result attach` needs the engine too, or records the attach time.
- **§9 reading: one case to decide at the gate.** `Stopped` with every probe `N/A` is an abort:
  `inconclusive`. `Stopped` with the hypothesis probe `Failed` is an observed failure, not an abort;
  recommendation: `contradicts`. `Stopped` with the precondition `Failed`: `inconclusive`.
