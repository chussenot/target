---
title: "Label stability"
description: "Study 4 of the graph research brief: how far each label is from the threshold that gave it, which condition decides, and what one declared relation more or less changes."
audience: contributors
status: complete
updated: 2027-01-01
---

# Label stability

## Question

How close is each label to the threshold that gave it, and can an engineer tell a robust one from a borderline one with what a dossier shows
([research brief](../brief-graph-research.md) §6.1, H6)?

## Method

`stability DATA 50` of `spikes/graph-research/`, on `fixtures/backstage/real-catalog` and on `generated-large`, default configuration,
commit `a3bcc66`. Margins are read off the analysis. Two things are experiments of this study, not outputs of a product:

- **one relation withdrawn**: for each "Potential SPOF", every declared pair inside its blast radius is removed in turn, and the smallest
  radius left is kept;
- **a share withdrawn**: 1, 5 or 10 percent of the declared dependencies removed at random, 50 seeds from 20270101. It shows sensitivity, and is no probability.

Outputs: [`stability-real.txt`](label-stability/stability-real.txt), [`stability-large-10k.txt`](label-stability/stability-large-10k.txt).

## Evidence

Measured on TARGET (E4), on one declared graph.

**R9 is smaller than it was feared.** "Potential SPOF" marks 344 of 6,183 targets, 5.6 percent, where the generated catalog gives 33.1.

**On the real catalog the floor decides, never the rank.** No target meets a floor and is refused by its rank. Moving `--top-percent` to 4 or 6 changes no label. On the generated
catalog it is the reverse for two labels of three: 298 fan-in hubs and 4,067 transit points meet the floor and are refused by the rank. Thresholds tuned on a generated catalog say nothing of a real one.

**Distance to the floor of 5, real catalog**

| Label | Targets | At the floor | One above | Floor 4 adds | Floor 6 removes |
|---|---|---|---|---|---|
| Potential SPOF | 344 | 18 | 7 | 16 | 18 |
| Transit point | 246 | 4 | 21 | 17 | 4 |
| Fan-in hub | 153 | 33 | 16 | 101 | 33 |
| Fan-out hub | 233 | 67 | 47 | 102 | 67 |

The transit column counts whole units above the floor. The two hub labels depend on the floor chosen; "Potential SPOF" hardly does.

**The distance to the floor is a poor guide for "Potential SPOF".** Withdrawing **one** declared relation, the worst one, takes 176 of the 344 below the floor.
The radius does not reveal them:

| Blast radius | Targets | Fall below 5 when one relation is withdrawn |
|---|---|---|
| 5 or 6 | 25 | 23 |
| 7 to 19 | 98 | 64 |
| 20 or more | 221 | **89** |

They are also the ones that go first when 5 percent of the relations are withdrawn at random: on average 11.3 percent of them lose the label, against 2.6 percent of the others.
Among those of radius 20 or more, 7.6 against 1.7. The generated catalog says the same: 11.3 against 0.8.

**What a dossier shows today.** The value, the floor and the rank: the distance to the floor is readable. It lists the direct dependents, and 91 of the 176 have
only one, which gives the case away to a careful reader. The other 85 have two or more, and nothing in the dossier says that most of the radius comes through one of them. The what-if answers
(`target whatif --remove-edge`), for whoever already suspects the edge.

## Answer

**H6 is partly confirmed.** The labels are stable enough against the choice of a floor, for "Potential SPOF" at least, and the dossier shows that margin. What it does not show is that **half of the "Potential SPOF" rest on one declared relation**.

One candidate passes §1.2 of the brief:

- Question: "which single declared relation should I check before I trust this blast radius?"
- Wording: "Without the declared relation `X`, N of the M dependents are left (upper bound)."
- It is computed from the snapshot and is a fact of the declared graph. It is no score, and says nothing of a fallback: dependencies stay conjunctive.
- It matters most before an experiment: a wrong relation means an experiment on a target that is not one.

## Confidence

High for the counts, on one catalog. **Not tested**: whether engineers want it, and how often a declared relation is wrong, which nothing here measures. The cost of computing it
for one dossier was not timed: a traversal per pair is enough for the real shape, and a dominator tree does it in near-linear time if it is not.

Stability across snapshots is **not testable today**: it needs the series of §8.

## Effect on the design

No change now. The candidate goes to the [gate](../reviews/gate-5.md), ranked P1. R9 can be restated with the real share.
