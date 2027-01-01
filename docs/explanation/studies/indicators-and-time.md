---
title: "Indicators and time"
description: "Study 5 of the graph research brief: no new structural indicator passes §1.2, and a comparison of labels over time cannot yet tell a change of architecture from a change of declaration."
audience: contributors
status: complete
updated: 2027-01-01
---

# Indicators and time

## Question

Does any indicator, structural or over time, pass the closing rule of the [research brief](../brief-graph-research.md) §1.2 (H3, H7, Q1)?

## Method

Each candidate is listed against what TARGET already reports, with the counts of [Label stability](label-stability.md). For time, `evolve DATA` of `spikes/graph-research/`
changes the real catalog in ways that change **nothing in production**, and compares the labels before and after
([`evolve.txt`](indicators-and-time/evolve.txt)). Those evolutions are synthetic: they exercise an indicator and validate none.

## Evidence

### Structure

| Candidate | Already covered by | Verdict |
|---|---|---|
| Concentration (H7) | `fan-in-hub`, the sort by fan-in | 62 targets, 1 percent, receive 45.5 percent of the declared pairs, and **all 62 carry the label**. One of them receives 11.5 percent. Nothing to add |
| Bottlenecks, articulation points, bridges, cycles | `transit-point`, `cluster-coupling`, `cycle-member` | covered |
| Loss of one entity or relation | the what-if | covered |
| Loss of several at once | the what-if, which takes several | the 20 largest blast radii (upper bounds) sum to 7,424 and their union is 1,352, where the largest alone is 1,165: they are one region, seen 20 times |
| Redundant or alternative paths | none, on purpose | closed: dependencies are conjunctive ([brief](../brief.md) §3.3). Two paths are two ways for a failure to arrive |
| Availability simulated on the catalog | the exposure | closed: with independent failures of probability *p* and *k* entities required, it is (1 − *p*)^*k* (E1, under that assumption). The dossier gives *k* |

The first, third and fourth rows are measured on TARGET (E4), on one declared graph.

The stability of labels gives no new indicator either: the dossier shows the fact, and a sentence can say where ([Label stability](label-stability.md)).

### Time

`target diff` compares two contents. Running the analysis on two snapshots and comparing the labels needs no new computation: `target targets --snapshot` twice. The difficulty is
to read the difference.

| What changed, with nothing changed in production | Labels that move |
|---|---|
| 1 to 600 unconnected components added | none on this catalog, where the floor decides |
| one entity renamed, 5 cases | 3 or 4 lost under the old name and gained under the new |
| one owner, of the 20 that declare most, starts to declare its dependencies | **3 to 105 gained**, median 59. For 13 of the 20 owners, targets of other owners change too |

So "59 new labels this month" can mean that one team filled in its descriptors. A temporal output would have to show, beside its value: the relations gained by declaring
owner, the change of coverage, the refs that vanished and appeared, the two configurations and the two tool versions. The snapshots hold all of it except the sense of a rename.

The published work does not help: a vocabulary without a threshold, whose authors leave it to the next step "to measure the actual dynamics of nodes over time"
([2606.25949v1](https://arxiv.org/abs/2606.25949), §V); and one benchmark of 42 services, in 6 releases of which some share one architecture
([2606.04047v1](https://arxiv.org/abs/2606.04047), §3 and §5), by the lead author of [2508.11571v1](https://arxiv.org/abs/2508.11571) on the same system. E3 at most.

## Answer

- **Q1 and H7 are rejected**: no structural indicator passes §1.2. What the addendum asked for exists under another name or carries no information.
- **H3 is partly confirmed, and not testable further today.** Two snapshots can be compared; no indicator over time is validated, and the exercise shows how the obvious one misleads.
  Missing: a series of comparable real snapshots.

## The series (§8), checked against the code

The statements of §8 hold, with three precisions:

- Retention keeps the snapshots **last seen**, and an unchanged catalog moves `last-seen` without adding one. So 30 is 30 *distinct* contents: the first is dropped when the thirty-first distinct one comes.
- The id is of the content alone. The tool version is in `meta`, of the first ingest only: the ledger is the only place that says which version read a given day.
- `scripts/anonymise.py` numbers names in the order of a hash of each ref. One entity added shifts the numbers of others. Its `--map` gives the old names back, and must stay outside the repository.

**Missing:** no command writes the ledger. Until one is asked for, it is a script of the operator around `target ingest` and `target coverage --format json`.

## Confidence

High for the structure, on one catalog. For time, the size of the effect comes from withdrawing all the relations of an owner, the extreme case.

## Effect on the design

None. The operator starts the series, and the question is asked again with at least two comparable real snapshots.
