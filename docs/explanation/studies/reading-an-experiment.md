---
title: "Reading an experiment"
description: "Study 7 of the graph research brief: for each known ambiguity of a reading, the one fact a person could supply, and whether it is worth a field."
audience: contributors
status: complete
updated: 2027-01-01
---

# Reading an experiment

## Question

Which fact, supplied by a person, would make a reading less ambiguous, and does the load matter to it
([research brief](../brief-graph-research.md) §7.2, Q3 and Q5)?

## Method

Read: every risk of the [register](../risks.md) about a reading, the contract of a [result](../../reference/experiment-proposals.md#results), the README of a package, the runs recorded
in [Litmus confirmations](litmus-confirmations.md), and the papers in full text. Nothing was run.

## Evidence

**What is ambiguous, and who could say**

| Risk | The ambiguity | The fact that removes it | Where it is today |
|---|---|---|---|
| R47, R61 | `supports` from a workload of one pod | **the ready pods counted before the start** | asked by the README, written nowhere in the result |
| R51 | the pod deleted was of another workload | the workload selected | `workloads` of the result, since Litmus names it. Covered |
| R53, R62 | `contradicts` although the check failed before the deletion | the order of the first failure and the first deletion | in `experiment.log`, when someone followed it; the how-to compares the two times |
| R55 | another run on the same workload | whether another engine was active | nowhere. Better prevented: [Choosing an experiment](choosing-an-experiment.md) |
| R54 | none: a budget that does not protect is a risk of the run | | the README |

### Candidate 1: the ready pods

The case is measured: on kind, a workload of **one** replica read `supports` in 18 of 33 runs ([confirmations](litmus-confirmations.md#attempts-of-a-check)). E4, kind: experiment, in the harness only. Elsewhere,
replicas moved the measured availability of five services from 0.1775 to 0.3054 when 30 percent of the containers were killed
([2506.11176v2](https://arxiv.org/abs/2506.11176), Table 1; E2). CERES lists "the number of healthy pods" among what an experiment must export (requirement R-F-015 of its
[package](https://zenodo.org/records/18635970); E3).

| | |
|---|---|
| Where | an optional field of the **result**, given at `target result attach`. Not of the proposal: the count is of the day of the run |
| Who knows | whoever started the engine, a minute before |
| Missing | "not stated": the sentence of today stays. Never a default |
| Changes | the explanation, never the reading. With 1: "One pod was ready, as supplied by a person: the run tested its replacement, not a second pod." With 2 or more: the count, in the same way |
| Costs | no change to a proposal, its digest or the export. One optional field: an older `target` refuses a result that has it, since an unknown field makes the document unreadable. It also refuses an explanation whose sentences it does not know, so the new sentence is written only with the field |

The case against it: the README already says not to start below two ready pods, so a careful operator never needs the field. It serves the **next** reader, who has the file and not the operator.

### Candidate 2: the load (Q5)

Two readings of one proposal under two loads are not comparable, and neither file says so. CERES states it as a principle, "faults should not be interpreted without workload context" (§III.B), and reports
effects of combined load and fault **without a number** (§V.B.2). No source read compares two readings of one experiment under two loads. So E3, and nothing below E4 justifies a change. The result already says "It was
observed once, in one environment", and the [explanation page](../two-kinds-of-evidence.md) speaks of the load. A sentence on the load in every result would make each of them unreadable to an older `target`.

### Candidate 3: the order of failure and deletion

It would turn some `contradicts` into `inconclusive`: a person's statement would then change a reading, which no supplied fact does today. The log that holds it is lost when nobody followed it. Left to the how-to, until a real
`contradicts` shows that it is not enough.

## Answer

- **Q3 is confirmed for one fact**: the number of ready pods, in the result, as supplied.
- **Q5 is partly confirmed**: the load matters to what a reading means, by argument. The documentation says it; no field and no new sentence.

## Confidence

The ambiguity is measured in the harness. That it misleads someone is **not**: no operator has read a result. Hence P1 at most, and built only after task 6.6 has shown what its first reader asks.

Correction to the brief: §7.2 says that replica count is the fact that changes the model most in 2506.11176. The paper varies replicas and the failure rate only, and the failure rate moves the result more (v2, Table 1).

## Effect on the design

None now. The field goes to the [gate](../reviews/gate-5.md).
