---
title: Attach the result of a run
description: From the two files somebody exported after a run to a result file beside the proposal, read with its limits.
audience: users
status: active
updated: 2026-12-31
---

# Attach the result of a run

Somebody ran the package of a proposal and exported two files. Turn them into one result file beside
the proposal, and read what it does and does not say.

**TARGET reads files and talks to no cluster.** It cannot tell a file Litmus wrote from one written by
hand: the review of the change that adds the result is the only control.

## Before you start

- The `target` binary on your path: [Install and build](install-and-build.md).
- The proposal, exactly as it was when the package was exported:
  [Export a proposal and hand over the package](export-a-proposal.md).
- The two files the README of the package exports once the run has ended: the ChaosResult and the
  ChaosEngine. They are exported before the engine is started again, which overwrites the ChaosResult.
- `experiment.log`, the log the README has followed during the run. Nothing attaches it. When a
  probe that watches the hypothesis fails, the pod is deleted with its log: this file is then the only copy.

The steps use fixtures and run from the root of the repository. With a run of your own, skip step 1.

## Steps

1. Put a proposal in a proposals directory, and take the two exported files:

   ```sh
   mkdir -p proposals
   cp fixtures/proposals/complete.yaml proposals/hub-selector.yaml
   cp fixtures/litmus/pass.yaml chaosresult.yaml
   cp fixtures/litmus/engine-complete.yaml chaosengine-after.yaml
   ```

2. Attach the run:

   ```sh
   target result attach proposals/hub-selector.yaml --from chaosresult.yaml --engine chaosengine-after.yaml
   ```

   ```text
   attached: proposals/tgt-hub-selector-97126965a5.671b43f20c31.result.yaml
   reading: supports
   Litmus selected: deployment hub-selector
   time of the run: 2026-12-30T21:45:22Z, from the ChaosEngine

   The outcome supports the hypothesis. It was observed once, in one environment.
   Every probe passed, from before the first deletion to the end of the run.
   A person has to check that the workloads Litmus says it selected are the one of the proposal: its selector gives no name to compare with.
   The file does not show how many pods served the target, nor a check that was missed or passed at a later attempt: one pod replaced in time gives the same result.
   A result changes no label, no rank and no dossier.
   ```

   Without the ChaosEngine file, leave `--engine` out: the time of the run is then `not known`.

3. Check that the run was on the workload the proposal means. `Litmus selected:` gives the kind and the
   name of what Litmus says it selected. The proposal holds a selector and no name, so TARGET compares
   nothing. Compare it yourself:

   - with the pods counted before the start, under "Count the pods first" in the README of the package, whose names start with
     that of their Deployment;
   - with the Deployment that carries the labels of `workload.selector`:
     `kubectl get deployment -n <namespace> --show-labels`, asked of the owner if you have no access.

   Another name, or a second one, means that the run deleted pods of something else: the selector matched
   too much. The reading is then not about this target alone, whatever it says: say so in the review, and
   correct the selector before another run.
   `none named` means that Litmus selected nothing: nothing was deleted.

4. Read the reading with its limit:

   | Reading | It says | It does not say |
   |---|---|---|
   | `supports` | every probe passed while pods were deleted, once, in one environment | that it holds in another environment, under another load, or for the loss of the whole service. Nor that a second pod was there: it is about continuity of service, and one pod replaced in time gives the same file. Ask how many pods were ready before the start. The label stays "Potential SPOF" |
   | `contradicts` | a hypothesis probe failed during the run, after its precondition had passed | that the deletion caused it: the ChaosResult does not show whether the probe failed before or after the first deletion. Compare in `experiment.log` the time of the first `Killing the following pods` with that of the first `probe has been Failed`, and look at the logs of the target |
   | `inconclusive` | nothing about the hypothesis. The lines below the reading say why | that the target answered, or that it did not. Correct what stopped the run, and run it again |

   An `inconclusive` that says `The experiment itself ended with an error.` is about the experiment, not
   the target, even when the verdict of Litmus is `Stopped` or `Fail`. The result file keeps the code of
   the error, in `errorOutput.errorCode`. Compare it with `status.experimentStatus.errorOutput` of
   `chaosresult.yaml`, which also holds the reason, and with the end of `experiment.log`. The reason can hold an
   address or a credential of the cluster: it is not copied, and stays out of the review.

5. Ingest the catalog, and ask the status of the directory:

   ```sh
   target ingest --from-file fixtures/backstage/workload-hints/entities.yaml --data-dir ./target-data
   target proposal status proposals --data-dir ./target-data
   ```

   The table has one row for each proposal:

   ```text
   File               Target                          Label           Completeness  Origin   Results
   -----------------  ------------------------------  --------------  ------------  -------  --------
   hub-selector.yaml  component:default/hub-selector  Potential SPOF  complete      current  supports
   ```

   Completeness, origin and results are three facts. A result says nothing of the origin, and an
   origin that reads `changed` says nothing against the result:
   [How to read what TARGET says](../explanation/reading-the-output.md#the-status-of-a-stored-proposal).
   Why a result stays beside the label: [Two kinds of evidence](../explanation/two-kinds-of-evidence.md).

6. Put the result file under review with the proposal, as you received it. An edited result is no
   longer read: its name follows from what it holds.

## Check it worked

The directory holds the proposal and one result:

```sh
ls proposals
```

```text
hub-selector.yaml
tgt-hub-selector-97126965a5.671b43f20c31.result.yaml
```

Run step 2 again: the first line starts with `already attached`, and no file changes.

## What commonly goes wrong

A refusal writes nothing.

| Message | Do |
|---|---|
| `belongs to another version of this proposal` | The proposal changed after the export. Attach the run to the file as it was exported, from the history of your repository, then bring the result file beside the current one: the status shows it as of another version |
| `belongs to another proposal` | Give the proposal whose engine the message names |
| `the run is not finished` | Wait for the end of the run, and export the ChaosResult again |
| `the file is not a ChaosResult` | Give the ChaosResult to `--from`, and the ChaosEngine to `--engine` |
| `an engine created again under the same name` | The ChaosEngine is of a later run. Leave `--engine` out |
| `cannot follow from the verdict and the probes that the file holds`, in the status | The result was edited, or an earlier version wrote it from a run that ended with an error. Attach the exported file again |
| `the name of the file does not follow from what it holds`, in the status | The result was edited or renamed. Attach the exported file again |

The options: [Command line](../reference/cli.md#target-result-attach). The document and the whole
reading table: [Experiment proposals](../reference/experiment-proposals.md#results).
