---
title: The set litmus
description: The exported ChaosResult and ChaosEngine files the tests of the experiment results read, the run each one is derived from, what was edited in it, and the golden result files.
status: active
updated: 2026-12-30
---

# The set `litmus`

What `kubectl get -o yaml` gives for a run somebody else executed: ChaosResults and one ChaosEngine. A
scenario of the spec `execution-results` names a file by its name without the extension.

They are derived from the kept outputs of the study
[Litmus confirmations](../../docs/explanation/studies/litmus-confirmations.md), under
`docs/explanation/studies/litmus-confirmations/outputs/`. **In every file these were edited**, so that
the run is one of the package of [`complete`](../proposals/README.md):

- the names of the engine and of the ChaosResult, the namespace (`shop`), the labels
  `target.internal/proposal-id` and `target.internal/proposal-digest`, and `chaosUID`, which is the uid
  of `engine-complete`;
- the names of the probes (`answers` and `a` are `hub-selector`), and the address in their
  descriptions: the host is `hub-selector.shop`, the path `/health`.

| File | Derived from | Edited besides |
|---|---|---|
| `pass` | `pair-pass` | |
| `fail-hypothesis` | `fail-nostop`, run with `stopOnFailure: false`, which the export never writes | |
| `stopped-hypothesis` | `pair-fault` | |
| `stopped-no-target` | `pair-before-ramp` | |
| `stopped-precondition` | `pair-precondition` | |
| `stopped-second-precondition` | `pair-precondition`, for the proposal `two-probes` | the values seen on the harness cluster on 2026-12-30, whose output was not kept: four probes in the order of the export, `probeSuccessPercentage` `"25"` |
| `stopped-outside` | `pair-aborted` | |
| `error` | `error-recovery` | |
| `stopped-error`, `fail-error` | `stopped-hypothesis`, `fail-hypothesis` | **derived from the source, not run**: `updateResultAttributes` of `pkg/result/chaosresult.go` in litmus-go 3.33.0 writes over the phase `Error` of a run with a failed probe, `Stopped` and the verdict `Stopped`, or `Completed_With_Probe_Failure` and `Fail` without `stopOnFailure`, and keeps `errorOutput`. Its code and its reason are made up |
| `awaited` | `pass` | composed from the values the [study of pod deletion](../../docs/explanation/studies/litmus-pod-delete-semantics.md) gives for a run in progress; no output of one was kept |
| `verdict-unknown` | `pass` | the verdict is `Skipped`, which Litmus is not known to write |
| `fail-probes-passed` | `fail-hypothesis` | the hypothesis probe is `Passed`, the phase `Completed`, the percentage `"100"`: never obtained from Litmus |
| `extra-probe` | `pass` | a third probe, which no package has |
| `other-engine` | `pass` | it names the engine of `one-inferred`, another proposal |
| `stopped-hypothesis-retitled` | `pair-fault` | it names the engine of `complete-retitled`, another version of `complete` |
| `engine-complete` | the ChaosEngine of `pair-pass` | its timings are those of that run, not those of `complete` |

`crates/target-litmus/tests/run_fixtures.rs` reads every file and holds the values a reading depends on.

## Golden results

`results/<file>/` holds the one result file that attaching `<file>` gives, under its real name: to
`complete`, or to the proposal the table names. `awaited` and `other-engine` give none. The test
`golden_results` of `crates/target-litmus/tests/run.rs` compares bytes and never writes a golden file by
itself; `crates/target-cli/tests/result_attach.rs` holds the command to the same files. The name follows
from the content, so a change of a text renames the file. After a change that is meant, write them again
and read the diff:

```sh
TARGET_UPDATE_GOLDEN=1 mise x -- cargo test --locked -p target-litmus --test run golden_results
```
