---
title: "Choosing an experiment"
description: "Study 6 of the graph research brief: what the path from a label to an experiment lacks, and what a second hypothesis would need."
audience: contributors
status: complete
updated: 2027-01-01
---

# Choosing an experiment

## Question

What would make someone run a better experiment than the drafts of today ([research brief](../brief-graph-research.md) §7.1, Q2)?

## Method

`drafts.py TARGET DATA` of `spikes/graph-research/` asks `target proposal draft` about each of the 693 labelled targets of
`fixtures/backstage/real-catalog` ([`drafts.txt`](choosing-an-experiment/drafts.txt)), commit `a3bcc66`. The rest is read: the contract, the register, and the papers in full
text. No experiment was run, and **none has been run by the operator yet** (task 6.6).

## Evidence

**What the labels give today** (E4, declared)

| Target | Draft | Refused |
|---|---|---|
| Component | 151 | 142: 134 labels that give none, 8 in a cycle |
| API | 36 | 52 |
| Resource | 0 | 312, of which 296 for want of a Kubernetes selector |

The fixture kept no annotation, so the last figure says nothing of the real catalog: the count is the operator's (R39).

**1. The second hypothesis, dependent tolerance.** "The dependents keep answering while the target is unavailable" is the one that speaks of a blast radius. 98 drafts come from a
"Potential SPOF". Their declared dependents that are components are 5 at the median, 11 at 90 percent, 28 at most; 48 of the 98 have more than five. It would need:

- a probe for each dependent watched, with an address that only a person knows. A choice of two or three has to be made by hand, and the result then says nothing of the rest;
- a fault on every pod. The contract stops at 99 percent, on purpose: this is an outage that someone accepts;
- an environment where that outage is allowed.

The dossier already asks its question: "Which of them fail open, serve cached data or treat it as optional?" Most answers need no fault. **Not testable today.**

**2. When not to run.** At Netflix "only experiments which have a positive score will be run", and a missing fallback makes the score negative
([1905.04648v1](https://arxiv.org/abs/1905.04648), §VII.B); gathering the facts found defects "without even needing to run" an experiment (§IX.G). E2 there, E3 here. Two answers settle a
draft of TARGET before anyone completes it:

- *How many pods serve the target?* One: the outcome is known, and adding a pod is the work.
- *Which dependents tolerate its absence?* None: a passed run changes little, because the target stays what every one of them requires.

The README of a package asks the first, after the draft was completed, reviewed and exported. [Complete a draft](../../how-to/complete-a-draft-and-store-it.md) could ask both at its first step.

**3. Two proposals on one workload (R55) are common, not rare.** The 187 drafts delete pods of 151 entities. **Each of the 36 drafts of an API falls on a component that has a draft of its own**, and 94
targets carry several labels that give one. `target proposal status` lists the proposals one by one and compares none. It reads files that hold the environment, the namespace, the kind and the
selector: it can say "names the same workload as `<id>`". A proposal already answered is not a gap: the status shows its results, for this version or another.

**4. Order.** None beyond the current sort. Sorting by blast radius (an upper bound) gives one region twenty times ([Indicators and time](indicators-and-time.md)), which argues for reading the systems and owners, both sortable today. Netflix orders by
traffic share, retries and the type of the dependency (§VII.A): no catalog holds them. No source read orders experiments by something a service catalog holds.

**Other faults**, without a field:

- **Latency or loss on a link.** Called for by `transit-point` and `cluster-coupling` on an edge. It would need the two workloads and the port: the catalog has neither.
- **Loss of a managed resource.** 296 refusals, the largest group. It would need to know which service runs it and how it fails over. That is the operation of a provider, outside Kubernetes.
- **Cold start of a cycle.** Called for by `cycle-member`. It needs every member stopped at once: an outage of a whole group.
- **Loss of a zone or a node.** No label calls for it: the catalog places nothing.
- **CPU or memory pressure.** No label calls for it either: nothing declared speaks of capacity.

## Answer

**Q2 is partly confirmed.** TARGET can help by stopping a useless run, not by proposing more runs. Two additions alter what someone runs: two questions at the start of the how-to, and one line in the status when two
stored proposals name one workload. The second hypothesis is **not testable today**: nobody has run the first.

## Confidence

High for the counts, on one catalog without annotations. Low for what people do with a draft: one operator, no run.

## Effect on the design

R55 was rated of low likelihood; the count says otherwise for stored pairs, and nothing for two engines at one time. Both additions go to the [gate](../reviews/gate-5.md), at P2.
