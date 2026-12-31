---
title: Two kinds of evidence
description: Why what the catalog declares and what a run showed are never merged, and what the readings supports, contradicts and inconclusive mean and do not mean.
audience: everyone
status: active
updated: 2026-12-31
---

# Two kinds of evidence

TARGET holds two kinds of evidence about one target. They answer different questions, so they stay two
documents.

| | Structural | Experimental |
|---|---|---|
| Comes from | what the teams declared in the catalog | one run of one experiment, exported by a person |
| Says | who is declared to require the target; its blast radius is an upper bound | whether the target kept answering while its pods were deleted |
| Holds for | every declared dependency of one snapshot | one hypothesis, one environment, one moment |
| Cannot see | replicas, failover, anything nobody declared | the dependents, another load, another fault, the number of pods |
| Where | the label, the dossier | the result file, beside the proposal |

## Why they are never merged

- **A run does not change what is declared.** The label "Potential SPOF" says that many entities are
  declared to require this one, across systems or owners. That is as true after a run as before it.
- **They are not on one scale.** A blast radius is a count and an upper bound; a reading is one
  observation. A number made of both would be neither, for the reason there is
  [no score](reading-the-output.md).
- **They age differently.** A snapshot is replaced at each change of the catalog. A result stays what was
  seen that day, on a workload that may have changed since.

So a result changes no label, no rank and no dossier, whatever it reads. The alternative, a label that a
passed run removes, would hide a target after one good minute in a test environment.

## What a reading means

A reading compares the outcome with the hypothesis of the proposal. It supports or contradicts it; it
never proves anything.

### `supports`

No check failed, from before the first deletion to the end of the run. It is about **continuity of
service, not about a second pod**. A workload of one pod whose replacement answers in time gives the same
file, and a short outage can fall between two checks ([risks](risks.md), R61). How many pods were ready
is known only to whoever counted them before the start.

It does not say that the target is no SPOF, nor that it would hold in another environment, under another
load, or for the loss of the whole service.

### `contradicts`

A probe that watches the hypothesis failed during the run, after its precondition had passed. It is **a
failed probe, not a cause**: the file does not show whether the failure came before or after the first
deletion ([risks](risks.md), R53). The order is in `experiment.log`, the
log of the experiment that the README of the package has followed to a file during the run: the abort deletes
the pod and its log ([risks](risks.md), R62). The cause is to look for in the logs of the target.

### `inconclusive`

The run says nothing about the hypothesis: the target was not answering before the fault, nothing was
deleted, the run was stopped from outside, the experiment itself failed, or the file holds something
TARGET does not know. It is not a weak
`contradicts`. The result says which case it is; the answer is to correct it and run again.

## What nobody can tell from the file

TARGET reads an exported file and talks to no cluster. It cannot tell a file Litmus wrote from one
written by hand, nor whether anybody agreed to the run. The review of the change that adds the result is
the only control ([ADR 0025](decisions/0025-results-come-in-by-file.md)).

The rule that gives each reading: [Experiment proposals](../reference/experiment-proposals.md#how-a-run-is-read).
How to read the structural side: [How to read what TARGET says](reading-the-output.md).
