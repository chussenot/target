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

- **one relation withdrawn**: for each "Potential SPOF", every declared pair inside its blast radius is removed in turn, and the whole rule of the
  label is applied to what is left: 5 dependents, of 2 systems or 2 owners;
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
| Cluster coupling | 110 | – | – | 54 | 33 |

The transit column counts whole units above the floor. The hub labels and the cluster coupling depend on the floor chosen; "Potential SPOF" hardly does.

**The distance to the floor is a poor guide for "Potential SPOF".** Withdrawing **one** declared relation, the worst one, takes the label from **240 of the 344**. For
176 the radius falls below 5; for 64 more the dependents left are of one system and one owner. The radius does not reveal them:

| Blast radius (upper bound) | Targets | Radius below 5 | Label lost |
|---|---|---|---|
| 5 or 6 | 25 | 23 | 25 |
| 7 to 19 | 98 | 64 | 83 |
| 20 or more | 221 | 89 | **132** |

They are also the ones that go first when 5 percent of the relations are withdrawn at random: on average 10.0 percent of them lose the label, against 0.1 percent of the others.
The generated catalog says the same: 1,562 of 3,001, and 11.1 percent against 0.4.

**The dossier shows the relation already, without saying so.** It lists the declared relations of the target, the greatest betweenness first. Among the incoming ones:

| A relation whose withdrawal takes the label is | Targets |
|---|---|
| the only one | 91 |
| the first listed of several | 116 |
| elsewhere: further down, or not a relation of the target itself | 33 |

So 207 of 240 can be read today, by someone who knows where to look. The commands agree: `target whatif --remove-edge` on the incoming relation each dossier lists first takes 207 labels
([`first-listed.txt`](label-stability/first-listed.txt)).

## Answer

**H6 is partly confirmed.** "Potential SPOF" is stable against the choice of a floor, and the dossier shows that margin. It is not stable against the catalog: **seven in ten rest on one declared relation**.

**No new indicator passes §1.2.** "Which single declared relation should I check before I trust this blast radius?" is a good question, but for 207 of 240 the dossier holds the answer, which the third condition of
§1.2 excludes. What is missing is a sentence that says where to read it: in the incoming relation listed first, checked with a what-if. That is documentation. A field in the dossier would serve the 33 others.

## Confidence

High for the counts, on one catalog. **Not tested**: whether engineers want it, and how often a declared relation is wrong, which nothing here measures.

Stability across snapshots is **not testable today**: it needs the series of §8.

## Effect on the design

No change now. The sentence goes to the [gate](../reviews/gate-5.md), ranked P2. R9 is restated with the real share.
