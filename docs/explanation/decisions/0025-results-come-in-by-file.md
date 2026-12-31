---
title: "ADR 0025: A result is a file made from an exported ChaosResult, bound by the engine name, and a run stopped by a failed hypothesis probe reads as contradicts"
description: "Confirms change brief §5.8. Refines §9 on two points the study forces: the ChaosResult holds no time, and one kind of stopped run is an observation, not an abort."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0025: A result is a file made from an exported ChaosResult, bound by the engine name, and a run stopped by a failed hypothesis probe reads as contradicts

**Approved at Gate 3 on 2026-12-30**, subject to task 3.3 ([Gate 3](../reviews/gate-3.md),
decision 14). That run is done ([Litmus confirmations](../studies/litmus-confirmations.md)).
The pair writes the third row of the table as expected. Amended: the shape of a run aborted from
outside, and the labels a stopped result keeps. Amended too: a run that
deleted nothing no longer reads `contradicts` (decision 2, below). Amended on 2026-12-31: a
`supports` states its limit too.

## Context

[Change brief](../brief-experiment-proposals.md) §5.8: `target result attach` reads a
ChaosResult someone exported and writes a small result file beside the proposal; no route
receives a result. §9 lists what a result holds, among which "the time", and rules that "an
aborted or errored run is `inconclusive`, never `contradicts`".

Evidence: [Litmus pod deletion semantics](../studies/litmus-pod-delete-semantics.md),
question 7, run on 3.33.0 unless marked.

- One ChaosResult per engine and experiment, named `<engine>-pod-delete`, **overwritten by
  each run**. Its `history` counters are cumulative.
- **It holds no time of the run.** Only the engine does, in
  `status.experiments[].lastUpdateTime`.
- The engine's labels are copied to the ChaosResult, but a result stopped during the run keeps
  only `chaosUID`. One stopped by its precondition keeps them all.
- Verdicts: `Awaited` while running; `Pass`; `Fail` when a probe failed and the fault went
  on; `Stopped`; `Error`, which adds an `errorOutput`.
- **Three different runs end as `Stopped`**: a person patched `stop` (no
  probe `Failed`: the precondition `Passed`, the hypothesis probe `N/A`); a
  probe with `stopOnFailure: true` failed (that probe `Failed`, the later ones `N/A`), which
  the experiment does by patching its own engine.
- The CRD of ChaosResult accepts any content
  ([Litmus operator mode](../studies/litmus-operator-mode.md)).

## Decision

Confirm §5.8.

```text
target result attach <proposal-file> --from <chaosresult-file> [--engine <chaosengine-file>]
```

**Binding.** The ChaosResult must name, in `spec.engine`, the engine name that follows from
the proposal file given: its id and the first twelve characters of its digest
([ADR 0021](0021-lifecycle-computed-id-and-digest.md)), and `pod-delete` as experiment.
Otherwise the command refuses and says the result belongs to another proposal or another
version of this one. Labels are read as corroboration only. The result file records the id
and the whole digest.

**Time.** With `--engine`, the time of the run is the engine's `lastUpdateTime`, and the
result says it comes from the engine. Without it, the result says the time is **not known**.
`result attach` reads no clock: the same input files give the same result file, and the
commit that adds it dates the attachment.

**The result file** is `<id>.<12 characters>.result.yaml` beside the proposal, the characters
being the start of the SHA-256 of its own canonical JSON. It holds: proposal id and digest;
name, namespace and `uid` of the ChaosResult, `chaosUID`, `job-name` when present; the time
or its absence; `phase` and `verdict` as Litmus gave them; the reading; each probe with its
role, verdict and description; the code of `errorOutput`; the three counters; the SHA-256 and the file
name of the original. It does not copy the original and does not reproduce its model.

**The reading.** Each probe of a package has a role in its name
([ADR 0027](0027-http-probes-get-only.md)): precondition or hypothesis.

| Verdict | Probes | Reading | Why |
|---|---|---|---|
| any, with an `errorOutput` that is not empty | any | `inconclusive` | the experiment failed, not the hypothesis |
| `Pass` | all `Passed` | `supports` | the target kept answering through every round and the recovery |
| `Fail` | a hypothesis probe `Failed` | `contradicts` | it stopped answering after the precondition had passed |
| `Stopped` | the precondition `Passed`, a hypothesis probe `Failed`, `targets` present | **`contradicts`** | the same observation; the experiment stopped itself because of it |
| any | `targets` absent | `inconclusive` | nothing was deleted |
| `Stopped` | a precondition `Failed` | `inconclusive` | the target was not answering before the fault; nothing was deleted |
| `Stopped` | none `Failed`: the precondition `Passed` and the hypothesis probe `N/A`, or all `N/A` | `inconclusive` | aborted from outside |
| `Error` | any | `inconclusive` | the experiment failed, not the hypothesis |
| `Awaited` | | refused | the run is not finished |
| anything else, or a probe the package does not have | | `inconclusive`, with the values as given | not a combination this table knows |

**The third row refines §9**. Gate 3 accepted it subject to task 3.3 (decision 2), and the pair
has run since. Read literally, "an aborted run
is never `contradicts`" would make it `inconclusive`. Since the hypothesis probe is exported
with `stopOnFailure: true`, to limit further deletions once the target stops answering, that row is how a contradicted hypothesis normally ends: read as an abort, no run
could ever contradict.

**What the runs of the pair showed.** The target made to stop answering by the deletion, and a
hypothesis probe that failed one second before the deletion for a reason of its own, give the same
ChaosResult and the same engine but for the text of the failed request: `Stopped`, precondition
`Passed`, hypothesis probe `Failed`. A `Continuous` probe starts before the fault, a failed one
does not stop the run at once, and no field holds the time of a probe. Every `contradicts`
therefore says that the file does not show whether the probe failed before or after the first
deletion ([R53](../risks.md)).

**Decided after the runs.** `status.history.targets` is written when pods are selected for
deletion. Where it is absent, nothing was deleted: a proposal of two probes gave the third row
that way. The reading is then `inconclusive`, "nothing was deleted", because a hypothesis about a
deletion is not contradicted by a run without one. It costs one more field to read, whose meaning
when absent rests on five runs and the source of one version. With `targets` present nothing
changes.

**An error under another verdict**, decided on 2026-12-31. `updateResultAttributes` of litmus-go 3.33.0
(`pkg/result/chaosresult.go`) writes `Stopped` over the phase and the verdict of a run that ended in an
error with a failed probe, or `Completed_With_Probe_Failure` and `Fail` without `stopOnFailure`. Only
`errorOutput` still says that the experiment failed, so it is read first, whatever the verdict. This is
read in the source and was not run. The reason it holds is a text of the cluster, which can hold an
address or a credential: the result keeps the code when it has the form of one, and nothing else.

**The workloads Litmus says it selected**, decided on 2026-12-31. The result keeps the kind and the name
of each item of `status.history.targets`, as `workloads`, and says that a person has to check them. They
change no reading: the proposal names a selector, which gives no name to compare with, so TARGET cannot
tell a run on another workload that carries the same label. An item without a well-formed kind and name is
ignored and counts for no target.

**A result file is consistent with itself, and that is all that is checked**, decided on 2026-12-31. A
reader refuses a file whose reading its own verdict and probes deny, and one whose explanation holds a
line TARGET never writes for that reading: both would be shown as the words of TARGET. It refuses `supports` and
`contradicts` beside an `errorOutput` too. The first version read `contradicts` from some errored runs; it
recorded the error beside it, so these files are refused, and the run is attached again. A file that does not
record the error of its run cannot be told apart from a sound one. A sentence that is replaced stays
in the list, so that older files are read. A consistent file written by hand is still read: the review
of the change that adds it remains the only control.

**What a `supports` does not show**, decided on 2026-12-31. A workload of one pod whose replacement
answers in time gives the same ChaosResult as a workload of two: the file holds no number of pods, and
neither an outage between two checks nor one covered by a later attempt. One replica read `supports` in 18
of 33 runs ([Litmus confirmations](../studies/litmus-confirmations.md#attempts-of-a-check)). Every
`supports` therefore says that the file does not show how many pods served the target, nor a check that was
missed or passed at a later attempt ([R61](../risks.md)). The reading rule does not change: `supports` is
about continuity of service, not about a second pod. The name of a result file follows from its content,
so a run attached before this line and attached again gives a second file beside the first, for one run.

A reading says what was observed once, in one environment. `contradicts` means the probe
failed during the run, after the precondition passed; it does not show that the deletion
caused it. `supports` does not remove "Potential" from "Potential SPOF". No reading changes
a label, a rank or a dimension ([ADR 0012](0012-ranking-without-score.md)).

## Alternatives

| Option | Price |
|---|---|
| A file from the exported ChaosResult; time from the engine or absent; `Stopped` with a failed hypothesis probe is `contradicts` (chosen) | A result without `--engine` has no time. TARGET cannot tell an exported ChaosResult from one written by hand: the review of the change that adds the file is the only control. Since Litmus overwrites the ChaosResult, a run nobody exported before the next one is lost. A rule of brief §9 is refined |
| Record the wall-clock time of the attachment | Every result has a time. It is the time of a command, shown where a reader expects the time of a run, and two attachments of one file differ |
| Require `--engine` | Every result has the time of its run. The engine is gone when someone deleted it, and `result attach` then refuses a real result |
| Every `Stopped` is `inconclusive`, as §9 reads | No refinement. With `stopOnFailure: true` on the hypothesis probe no run contradicts; with `false`, deletion goes on after the target stopped answering |
| A route that receives results | Results arrive by themselves. A write route, and an identity the proxy does not forward ([ADR 0020](0020-proposals-are-files.md)) |
| Read the ChaosResult from the cluster | Nothing to export by hand. TARGET would hold a kubeconfig, which ADR 0017 excludes |
| Bind by labels | No name to parse. A `Stopped` result has lost them |

## Consequences

- The package README gives the two export commands: `kubectl get chaosresult
  <engine>-pod-delete -n <ns> -o yaml`, and the same for the engine, to run before the engine
  is started again.
- The ChaosResult file is untrusted input: it is read by closed types of TARGET's own, with
  the limits of the YAML reader, and an unknown verdict is kept as text and read as
  `inconclusive`.
- A result whose digest is not the one of the stored file is shown as "of another version",
  never hidden.
- The plugin shows a result beside the label, in its own block, with the reading and the
  words above; it never changes how the label is drawn.
- Dependent tolerance, when it is built, adds probe roles to this table and nothing else.
