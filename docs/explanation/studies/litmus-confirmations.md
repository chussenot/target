---
title: Litmus confirmations
description: What Litmus 3.33.0 does on a kind cluster for every point ADRs 0022 to 0025 and 0027 had only read, the probe pair as exported included, each with its kept output.
audience: contributors
status: complete
updated: 2026-12-31
---

# Litmus confirmations

## Question

Gate 3 approved ADRs 0022 to 0025 and 0027 subject to a run on the kind cluster
([packet](../reviews/gate-3.md), decision 14). What does Litmus 3.33.0 do on each point they had
read in the source, or had run without keeping the output? And can a reader of an exported
ChaosResult tell a hypothesis probe that failed **before** the first deletion from one that failed
during the fault?

## Method

The cluster of `mise run litmus -- up` ([harness](../../reference/harness.md#litmus-on-a-cluster-of-its-own)):
kind 0.33.0, Kubernetes 1.37, the two vendored files of Litmus 3.33.0, on 2026-12-30.
[`run.sh`](litmus-confirmations/run.sh) runs every case in a namespace of its own, on
`hub-selector`: two replicas unless the case says otherwise. It applies the engine stopped, sets
it to `active`, and keeps the files. The engine is the one the export is specified to write
([ADR 0023](../decisions/0023-inert-export-without-owner-opt-in.md),
[ADR 0027](../decisions/0027-http-probes-get-only.md)), with 10 s of duration in place of 30 in
most cases. The adapter does not exist yet: the manifests are written by the script, not by TARGET.

Each case has a directory under `litmus-confirmations/outputs/`: `applied.yaml`, `result.yaml` and
`engine.yaml` as `kubectl get -o yaml` gives them, `experiment.log`, and `facts.txt` with the pods
before and after, the labels, the environment of the experiment and the events.

Every statement in the tables is **ran**, with a link to its output. What is only read says so.
Every case ran at least twice, the first time while the script was being written; the kept files
are from the last run. The two agree on every reading below, except `pair-before-two`, whose first
version is described there.

## The probe pair as exported

| Case | ChaosResult | Pods deleted | Output |
|---|---|---|---|
| The target answers throughout; 30 s, interval 10 s | `Pass`, both `Passed` | 2, in two rounds | [`pair-pass`](litmus-confirmations/outputs/pair-pass/result.yaml) |
| The target stops answering because of the deletion: every pod deleted, new ones answer after 15 s | `Stopped`, `pre-` `Passed`, `hyp-` `Failed`, targets present | 2 | [`pair-fault`](litmus-confirmations/outputs/pair-fault/result.yaml) |
| The hypothesis probe fails for a reason of its own, before the first deletion | `Stopped`, `pre-` `Passed`, `hyp-` `Failed`, targets **present** | 1, one second **after** the failure | [`pair-before`](litmus-confirmations/outputs/pair-before/result.yaml), [log](litmus-confirmations/outputs/pair-before/experiment.log) |
| The same with two attempts | the same, targets present | 1, 40 ms after the failure | [`pair-before-retry`](litmus-confirmations/outputs/pair-before-retry/result.yaml) |
| The same, in a proposal of two probes whose second precondition is slow | `Stopped`, `pre-a` `Passed`, `hyp-a` `Failed`, the others `N/A`, **no targets** | 0 | [`pair-before-two`](litmus-confirmations/outputs/pair-before-two/result.yaml) |
| The same with `RAMP_TIME` 30, which the export never writes | `Stopped`, `pre-` `Passed`, `hyp-` `Failed`, **no targets** | 0 | [`pair-before-ramp`](litmus-confirmations/outputs/pair-before-ramp/result.yaml) |
| The precondition fails | `Stopped`, `pre-` `Failed`, `hyp-` `N/A`, no targets | 0 | [`pair-precondition`](litmus-confirmations/outputs/pair-precondition/result.yaml) |
| A person patches `stop` during the fault | `Stopped`, `pre-` `Passed`, `hyp-` **`N/A`**, targets present | 1 | [`pair-aborted`](litmus-confirmations/outputs/pair-aborted/result.yaml) |

### Before or after the first deletion

`pair-fault` and `pair-before` are the two cases a reader would want to tell apart. **From the
exported ChaosResult and ChaosEngine alone, they cannot be told apart.** Verdict, phase, probe
verdicts, counters, `targets` and the engine's status have the same values. The description of the
failed probe differs (a refused connection, a 503) because the two targets failed differently, not
because of the time: a target that refuses connections before the fault gives the first text. No
field holds the time of a probe. The experiment log orders the two, and an abort deletes its pod.

**One direction can be decided.** `status.history.targets` is written when the pods of a round are
selected, just before they are deleted (read). In every case above it is absent exactly when no pod
was deleted.

- **Absent**: nothing was deleted by this run. The probe failed before the fault. Runs:
  `pair-before-two`, `pair-before-ramp`, `pair-precondition`,
  [`sequence-unknown`](litmus-confirmations/outputs/sequence-unknown/result.yaml),
  [`error-no-pod`](litmus-confirmations/outputs/error-no-pod/result.yaml).
- **Present**: a deletion was made or about to be made. It says nothing of the order:
  in `pair-before` the probe failed at 21:44:09.6 and the pod was deleted at 21:44:10.7.
- The field is not left over from an earlier run. The same engine run twice, first deleting and
  then stopped by its precondition, has targets in
  [the first result](litmus-confirmations/outputs/rerun/result-first.yaml) and none in
  [the second](litmus-confirmations/outputs/rerun/result.yaml).

With one probe, the exported form reached the deletion in every run where the hypothesis probe
failed early: the two are about a second apart. With two probes the window is as long as the second
precondition takes, because `hyp-a` starts before `pre-b` is checked. In the first version of
`pair-before-two`, `pre-b` answered in 6 s, the engine took longer than that to stop, and a pod was
deleted 8 s after `hyp-a` had failed.

### A failed probe does not stop the run at once

The experiment patches its own engine to `stop`, and goes on until the operator ends its pod. From
the failure to the signal: 0.1 s in `pair-before`, 7.4 s in `pair-before-ramp`, 8.3 s in
`pair-fault`, 14.5 s in `pair-before-retry`. In `pair-before` a pod was deleted **after** the signal
had been received. The times are in each `experiment.log`; several cases ran side by side on one
operator. `stopOnFailure: true` limits the further deletions. It does not exclude one.

## The fault

| Question | What it does | Output |
|---|---|---|
| Strings of `POD_TERMINATION_ORDER` | `alphabetical` and `reverse` sort the pods **already picked at random**, and the log says so. Of six pods with one to delete, `alphabetical` deleted one that is not the first by name. Any other string, `sideways` here, is accepted silently and leaves the order random, so `random` is not a value the code compares: it works as any unknown string does | [serial, alphabetical](litmus-confirmations/outputs/order-alphabetical-serial/experiment.log), [serial, reverse](litmus-confirmations/outputs/order-reverse-serial/experiment.log), [one of six](litmus-confirmations/outputs/order-alphabetical/facts.txt), [unknown](litmus-confirmations/outputs/order-unknown/experiment.log) |
| `experimentImage` on the engine | the experiment pod runs the image named there, and passes | [`experiment-image`](litmus-confirmations/outputs/experiment-image/facts.txt) |
| `applabel` with one requirement | `app=hub-selector` at 100 percent deleted the two pods of the Deployment, and neither the pod of a DaemonSet with the same label nor a Deployment with another. The key Backstage writes, `backstage.io/kubernetes-id`, works the same | [`selector-one`](litmus-confirmations/outputs/selector-one/facts.txt), [`selector-kubernetes-id`](litmus-confirmations/outputs/selector-kubernetes-id/facts.txt) |
| `applabel` with two | **a union**: `app=hub-selector,tier=web` deleted four pods of two Deployments, and no pod carried both labels | [`selector-two`](litmus-confirmations/outputs/selector-two/facts.txt) |
| `statefulset`, `daemonset` | each passes with the pair. Of a StatefulSet of two, `hub-selector-0` was deleted and came back under the same name | [`kind-statefulset`](litmus-confirmations/outputs/kind-statefulset/facts.txt), [`kind-daemonset`](litmus-confirmations/outputs/kind-daemonset/facts.txt) |
| A percent on two replicas | rounded **down**, at least one pod: 1, 50 and 99 percent delete one, 100 deletes two | [1](litmus-confirmations/outputs/percent-1/experiment.log), [50](litmus-confirmations/outputs/percent-50/experiment.log), [99](litmus-confirmations/outputs/percent-99/experiment.log), [100](litmus-confirmations/outputs/pair-fault/experiment.log) |
| `SEQUENCE: serial` | one pod after the other, each waited for. Three pods took 32 s with a duration of 10: **the duration does not bound a round**. `parallel` deletes the pods of a round together | [`order-alphabetical-serial`](litmus-confirmations/outputs/order-alphabetical-serial/experiment.log) |
| Another `SEQUENCE` | `Error`, nothing deleted | [`sequence-unknown`](litmus-confirmations/outputs/sequence-unknown/result.yaml) |
| A PodDisruptionBudget | **not consulted**. With `minAvailable: 2` on two replicas, the eviction API refused with 429, and the fault then deleted a pod and passed | [`budget`](litmus-confirmations/outputs/budget/facts.txt) |
| Eight rules in place of eleven | the pair passes, and it can stop its own engine, without `pods/exec`, `deletecollection` or `create` on pods. On a Deployment only | [`role-reduced`](litmus-confirmations/outputs/role-reduced/result.yaml), [`role-reduced-stop`](litmus-confirmations/outputs/role-reduced-stop/result.yaml), [the Role](litmus-confirmations/manifests/role-reduced.yaml) |

A duration of 30 s with an interval of 10 s gave two rounds, not three
([`pair-pass`](litmus-confirmations/outputs/pair-pass/experiment.log)): duration over interval is an
upper bound of the rounds.

## The verdicts

| Verdict | What the ChaosResult holds | Output |
|---|---|---|
| `Error`, the deleted pod is not back within the recovery observation | `errorOutput` with a code and a reason, targets present, `pre-` `Passed`, `hyp-` `N/A`, `probeSuccessPercentage` `"0"` | [`error-recovery`](litmus-confirmations/outputs/error-recovery/result.yaml) |
| `Error`, no pod matches | `errorOutput`, no targets, both probes `N/A` | [`error-no-pod`](litmus-confirmations/outputs/error-no-pod/result.yaml) |
| `Fail` | obtained with `stopOnFailure: false` only, which the export never writes: phase `Completed_With_Probe_Failure`, `hyp-` `Failed` | [`fail-nostop`](litmus-confirmations/outputs/fail-nostop/result.yaml) |
| `Fail` with every probe `Passed` | **not obtained**. In the source, a run is marked `Fail` by a probe that is marked `Failed` first (read) | none |

The three counters add up over the runs of one engine
([`rerun`](litmus-confirmations/outputs/rerun/result.yaml), `stoppedRuns: 2`). A result stopped
during the run keeps no label but `chaosUID`. A result stopped by its precondition keeps them all
([`pair-precondition`](litmus-confirmations/outputs/pair-precondition/result.yaml)).

## The engine

| Question | What it does | Output |
|---|---|---|
| Is the engine name copied into a label? | Yes, as `app` on the **runner pod**, and nowhere else. A name of 48 characters runs. A name of 64 is accepted by the API server and never starts: the operator retries, and only its log says why | [48](litmus-confirmations/outputs/pair-pass/facts.txt), [64](litmus-confirmations/outputs/name-64/facts.txt) |
| The labels of the engine | copied to the job, the experiment pod and the ChaosResult, not to the runner pod | [`pair-pass`](litmus-confirmations/outputs/pair-pass/facts.txt) |
| An engine `active` with no ChaosExperiment | status `initialized`, no pod, the operator logs `not found` and retries. The ChaosExperiment applied and nothing else, the run started by itself and deleted a pod | [`waiting-engine`](litmus-confirmations/outputs/waiting-engine/facts.txt) |

## The API server

[`dry-runs.txt`](litmus-confirmations/outputs/dry-runs.txt) holds the 13 cases of
[the operator-mode study](litmus-operator-mode.md) under both validation modes. The answers are
those of its table, case by case.

| Field | CRDs of the installation file | CRDs of the operator repository |
|---|---|---|
| `labelMatchMode` on `spec.appinfo` | **refused** | refused |
| `labelMatchMode` on `spec.selectors.workloads[]` | accepted | refused |
| `initialDelaySeconds` on a probe | accepted | refused |
| `headers` on an HTTP probe | refused | refused |

"Refused" is under `--validate=strict`. Under `ignore` the same field is dropped without a word.
**`labelMatchMode` has no place beside `applabel`**: it belongs to the `selectors` form, which
replaces `appinfo`. ADRs 0022 and 0023 said one of the files refuses it and did not say where it
goes.

## The full run

On 2026-12-31 the package `target proposal export` writes for `fixtures/proposals/complete.yaml` was run
three times by [`mise run litmus-run`](../../reference/harness.md#full-run-of-a-package), on a cluster
made for it and deleted. Status of the package: exported, run once on kind; not yet run by the operator.

The harness applied it, started it and exported the two files with the commands of its `README.md`, as
written. `target` exported and attached with an empty environment, in a network namespace from which the
API server refused the connection. The files are as they were exported: names, addresses and labels are
those of the test cluster.

| Run | Verdict and probes | `status.history` | Reading | Files |
|---|---|---|---|---|
| Two replicas | `Pass`, both `Passed` | `passedRuns` 1, targets present | `supports` | [`two-replicas`](litmus-confirmations/outputs/full-run/two-replicas/chaosresult.yaml) |
| One replica, the package applied again | `Pass`, both `Passed` | `passedRuns` 1, targets present | **`supports`** | [`one-replica`](litmus-confirmations/outputs/full-run/one-replica/chaosresult.yaml), [log](litmus-confirmations/outputs/full-run/one-replica/experiment.log) |
| The engine of the run above started again, its Service with no pod behind it | `Stopped`, `pre-` `Failed`, `hyp-` `N/A`, no pod deleted | `passedRuns` 1, `stoppedRuns` 1, targets **absent** | `inconclusive` | [`second-start`](litmus-confirmations/outputs/full-run/second-start/chaosresult.yaml) |

The script ran three times from start to end, with the same verdicts, readings and `history` each time.
The kept files are from the second. **Of the two other full runs nothing is kept**: that they agreed is what
the script checked and printed, not something a file shows. The kept files predate two changes and stay as they were produced: a `supports`
now has one more line, that the file does not show how many pods served the target, and the `README.md` has
the ready pods counted before the start.

**One replica read `supports`.** The one pod was deleted twice and the workload has no second one, and
no check failed. A check is up to three attempts 2 s apart, one check every 4 s, and the new pod answered
within seconds: in the two logs read, the first check after the first deletion took 2.0 s in place of some
milliseconds, which is one failed attempt and a second that passed (read from the times of the log: Litmus
does not print a failed attempt). So `supports` says that no check failed through all its attempts. It does
not say that no request failed, nor that a second replica was there. A workload that restarts slower than
the attempts allow stops the run: `pair-fault` above.

**`status.history.targets` is not left over from an earlier run.** Here the earlier run had ended
`Pass`, in [`rerun`](litmus-confirmations/outputs/rerun/result.yaml) `Stopped`: in both, the field is
absent from the ChaosResult of the second run, which deleted nothing. While that run was in progress the
field was already gone and the counters were kept (seen on the cluster, not kept). The rule "no target,
nothing deleted" of `execution-results` holds for a ChaosResult of several runs, and needs no other. The
field names the workload (`deployment`, `hub-selector`), never a pod.

**An engine applied again can read `stopped`.** In one run out of those made, the engine applied again 10 s
before had `engineStatus: stopped` and not an empty status. The operator ends the deletion of an engine by
patching the engine of that name, without its version (`reconcileForDelete`, `chaosengine_controller.go` of
3.33.0): read, and consistent with what was seen, not reproduced on purpose. It starts nothing: there was no
experiment pod, and with `engineState: stop` the operator acts on no `stopped` engine.

**What was changed on the cluster to run the package.** One field: `spec.definition.imagePullPolicy` of the
ChaosExperiment `pod-delete`, from `Always` to `IfNotPresent`, patched after the apply and before the
start. The node of the test cluster has no network, and `Always` asks the registry at every start. The
script checks with `kubectl diff` that no other field differs from the file. The files of the package were
not changed, and the engine was applied as it is.

## Attempts of a check

Does a run tell one replica from two, and at what price in false `contradicts`? Measured on 2026-12-31 by
`scripts/litmus/attempts.sh`, on a cluster made for it and deleted: 66 runs of packages exported from copies of
`fixtures/proposals/complete.yaml` whose `validation.probes[].attempts` alone differs. Each cell ran once
as planned and none was repeated; three pilot runs, made before to check the script, are not counted.
Status of the package: exported, run once on kind; not yet run by the operator. The outputs predate the line
that a `supports` now has on its limit, and stay as they were produced. A draft wrote 3 attempts then and
writes 1 since ([ADR 0027](../decisions/0027-http-probes-get-only.md#amendment-one-attempt-a-check)).

Three workloads, all with the readinessProbe of the harness:

- `fixture`, that of the harness. **It stops abruptly**: it exits on SIGTERM, before its address is
  withdrawn. A new pod answers after one to three seconds.
- `fast`, the same, which goes on answering for 5 s after SIGTERM: a graceful stop.
- `slow`, `fast` that needs 10 s before it answers.

A pod of the cluster asked the same address about ten times a second, apart from the probe: "outage" is
from its first failed request to its next answered one, so up to 1 s too long.

| Workload | Attempts | One replica reads `contradicts` | Outages, one replica | Two replicas read `contradicts` | Requests lost, two replicas |
|---|---|---|---|---|---|
| `fixture` | 1 | 4 of 5 | 1.4 to 2.7 s | 0 of 5 | 1, in one run |
| `fixture` | 2 | **0 of 3** | 1.2 to 2.6 s | 0 of 3 | 0 |
| `fixture` | 3 | **0 of 3** | 1.5 to 2.7 s | 0 of 3 | 1, in one run |
| `fast` | 1 | **0 of 5** | none | 0 of 5 | 0 |
| `fast` | 2 | **0 of 3** | none | 0 of 3 | 0 |
| `fast` | 3 | **0 of 3** | none | 0 of 3 | 0 |
| `slow` | 1 | 5 of 5 | 6.5 to 6.6 s | 0 of 5 | 0 |
| `slow` | 2 | 3 of 3 | 6.5 s | 0 of 3 | 0 |
| `slow` | 3 | 3 of 3 | 6.5 to 6.8 s | 0 of 3 | 0 |

Every other run read `supports`. There were two outcomes: `Pass` with both probes `Passed`
([example](litmus-confirmations/outputs/attempts/result-supports.yaml)), and `Stopped`, `pre-` `Passed`, `hyp-`
`Failed`, targets present ([example](litmus-confirmations/outputs/attempts/result-contradicts.yaml)). Each run:
[`runs.tsv`](litmus-confirmations/outputs/attempts/runs.tsv).

How to read its last column, the outages in seconds: `>` before a figure means that the outage was still open
at the last request read, so it lasted longer than that: `>0.0` is one failed request, the last one. It is in
four rows of `slow`, whose second deletion came just before the abort. The table above leaves out these four,
and the outages of 0.1 s, one lost request each: two in `slow` with 2 attempts, third run, before and after its
outage of 6.5 s, and those of `fixture` with two replicas, which are in the column of the lost requests.

**Not kept:** the log of each run and the requests of the second pod, so neither the times of the checks nor
those of the outages can be read again. What is said of these times below was read from those files, and cannot
be checked. `runs.tsv` and the two examples are what is left.

- **One replica and two read the same** for `fixture` with 2 or 3 attempts, and for `fast` with any. `fast` is
  gone only once its replacement answers: there is no outage, and no probe can see one.
- **Polling can miss an outage altogether.** Two checks are 4 s apart, `intervalSeconds` twice, and the
  outages of `fixture` are shorter. With one attempt, three of its seven outages fell between two checks; in
  the second run both did, and it read `supports`.
- **What attempts cost**, computed from the 2 s between two attempts, for a target that refuses at once: with
  `n` attempts an outage shorter than 2(n - 1) s never stops the run, one longer than 4 + 2(n - 1) s always
  does. That is 0 and 4 s with one attempt, 2 and 6 s with two, 4 and 8 s with three.
- **No false `contradicts` was seen**: 0 of 33 with two replicas, 0 of 15 with one attempt. The abrupt stop
  did lose one request in two of the eleven runs of `fixture`. A check that met it would, with one attempt,
  have read `contradicts`.

What it does not show:

- The runs of a cell are not independent draws. The first check after the first deletion came 2.0 s after it
  in all 66 runs, and the first after the second deletion 1.9 s after it in most. An outage that ends within
  2 s is missed for that reason, and another offset would give other counts.
- 0 of 15 is compatible with a rate of false `contradicts` up to about 20 percent. One node, no load, no
  other cause of a lost request: a real network or a rolling release was not measured.
- It says nothing of another interval, of another duration, or of a probe that times out rather than being
  refused.

## Answer

The mechanism of the five ADRs holds. What changed because of these runs:

| Page | Amended |
|---|---|
| ADR 0022 | where `labelMatchMode` goes; the waiting engine is confirmed with its output |
| ADR 0023 | the union, the kinds, the rounding, the budget, the reduced Role and the termination order, from read to ran; a failed probe does not exclude one more deletion |
| ADR 0024 | nothing contradicted; the `kubernetes-id` selector was run |
| ADR 0025 | a run aborted from outside shows a precondition `Passed` and a hypothesis probe `N/A`, not every probe `N/A`; the pair is no longer pending; the open point below |
| ADR 0027 | the pair was run; when a failed hypothesis probe stops the run |
| Specs | `litmus-export`: the reason given for refusing the two other kinds, and a README sentence on disruption budgets. `execution-results`: the shape of `stopped-outside` |

### For the gate

Settled since, in [the packet](../reviews/gate-3.md): the first as proposed, the second not lifted.

1. **Decision 2, `Stopped` with a failed hypothesis probe reads `contradicts`.** `pair-before-two`
   satisfies the rule word for word and **nothing was deleted**. Read as the rule stands, a
   hypothesis about a deletion is contradicted by a run without one. Proposed: the same row with
   `status.history.targets` absent reads `inconclusive`, "nothing was deleted". With targets
   present the row and its warning stay as they are, since nothing in the file separates
   `pair-fault` from `pair-before`. The price: one more field of the ChaosResult to read, whose
   meaning when absent rests on these runs and on the source of one version.
2. **Decision 13, `deployment` only until these runs.** Both other kinds passed, once per run of the
   script. The reason to keep the limit is no longer that nothing was run. It is that "one pod" of
   a StatefulSet can be its primary, and `hub-selector-0` was the pod deleted. Proposed: lift it
   for both, with a README sentence for a StatefulSet.

Decision 4, carrying the ChaosExperiment, and the bounds and `FORCE` of decision 13 are not
contradicted.

## Confidence

High on what is in the outputs: executed, on one single-node cluster, at one version. Medium on the
delays: they depend on the load of the operator. Medium on "targets absent means nothing deleted":
five cases and the source. Not run: a budget with `parallel` at 100 percent, the reduced Role on the
two other kinds, two engines on one selector, `labelMatchMode: intersection` in an experiment, a
GitOps controller, a package on a cluster whose nodes pull their images.
