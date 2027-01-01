---
title: Gate 5
description: The gate of the graph research brief, a verdict for every hypothesis and question, a ranked list of what is worth building, what TARGET should not build, the predictions marked, and what the operator must supply.
audience: maintainers
status: active
updated: 2027-01-01
---

# Gate 5

The gate of the [research brief](../brief-graph-research.md), after its four phases. No production change was made.

**The answer.** The smallest set worth considering is two additions, both P1 and neither urgent: the dossier says when a blast radius **rests on one declared relation**, and a result
records **how many pods were ready** before the run. Nothing is P0. No algorithm is worth changing: the analysis takes 24 ms on the real catalog and under a
second at 50,000 entities. What holds TARGET back is not in the code: **no experiment has been run by the operator, and no series of snapshots is kept.**

## 1. Decisions for the operator, ranked

| # | Decision | Recommendation |
|---|---|---|
| 1 | Start the daily series of snapshots now | **Yes.** It is the only item that gets worse by waiting, and H3 depends on it. How: [brief §8](../brief-graph-research.md#8-a-real-series), with the precisions of [study 5](../studies/indicators-and-time.md) |
| 2 | Run task 6.6 before anything of Track R is built | **Yes.** Every Track R item is argued from the harness. The first reader of a real result may ask for something else |
| 3 | Build S1, the single declared relation in the dossier | **Yes, after a trial by hand** on ten real "Potential SPOF": if checking the relation named changes nobody's mind, drop it |
| 4 | Keep the image on musl | **Yes.** It is half as fast and costs no budget. glibc is faster and would take the service to 947 MB of its 1 Gi at 10,000 entities. Reopen if latency during a refresh becomes a budget |
| 5 | Confirm or drop the provisional budgets 3 and 4 | **Drop them as requirements.** They are met by 2 to 20 times and would only need upkeep |

## 2. Verdicts

| | Verdict | Level, kind | Study |
|---|---|---|---|
| R26 | explained: `memcpy` of musl on one thread, the lock of its allocator on several | E4; the service under requests by argument | [2](../studies/unexplained-costs.md) |
| R31 | explained: 1.6 is the direction of the second pass, 1.4 the machine | E4 | [2](../studies/unexplained-costs.md) |
| R32 | measured: 3 ms on the real catalog, half a second at 50,000 entities | E4 | [2](../studies/unexplained-costs.md) |
| R14 | measured: a command peaks at 1.29 GB at most at 50,000 entities, dense shape aside | E4 | [1](../studies/performance-at-scale.md) |
| R33 | measured: 449 MB at most at 10,000, 2.24 GB at 50,000. The limit needed there is 3 Gi | E4, a lower bound | [1](../studies/performance-at-scale.md) |
| H1 exact headroom | rejected: no budget unmet | E4 | [3](../studies/graph-algorithms.md) |
| H2 sampling | rejected | E5, from E1 and E4 | [3](../studies/graph-algorithms.md) |
| H4 memory of reachability | rejected: a manifest value does it | E4 | [3](../studies/graph-algorithms.md) |
| H5 incremental metrics | rejected | E5, from E1 and E4 | [3](../studies/graph-algorithms.md) |
| H6 label stability | partly confirmed: stable against the floor, but 176 of 344 "Potential SPOF" rest on one relation | E4, declared | [4](../studies/label-stability.md) |
| H3 time | partly confirmed; validation not testable today | E4 on synthetic evolutions | [5](../studies/indicators-and-time.md) |
| H7 concentration | rejected: all 62 carry the hub label | E4, declared | [5](../studies/indicators-and-time.md) |
| Q1 a missing property | rejected | E4 and E1, declared | [5](../studies/indicators-and-time.md) |
| Q2 choosing | partly confirmed: stop a useless run. The second hypothesis is not testable today | E4 for the counts, E3 for the use | [6](../studies/choosing-an-experiment.md) |
| Q3 reading | confirmed for one fact, the ready pods | E4, experiment, harness only | [7](../studies/reading-an-experiment.md) |
| Q5 load | partly confirmed: one sentence | E3 | [7](../studies/reading-an-experiment.md) |
| Q4 traces | not testable today: one count is missing | E3; E2, traced, for the asymmetry | [8](../studies/declared-and-observed.md) |

**Track P is closed.** No research budget is unmet, and no candidate was prototyped.

## 3. Ranked list

**P0: nothing.** No E4 finding shows TARGET wrong or unusable today.

### Structural analysis

| | Item | Benefit, bounded | Cost | Determinism and contracts | Accepted when |
|---|---|---|---|---|---|
| **P1, S1** | The dossier names the declared relation whose withdrawal leaves the fewest dependents, and how many are left | on the real catalog, 176 of 344 "Potential SPOF" would show one relation to check. 85 of them have several direct dependents and show nothing today | one analysis function, one optional field, one sentence | deterministic, ties by edge id. New bytes in a dossier; no label, no rank, no proposal changes | it gives the 176 of [`stability-real.txt`](../studies/label-stability/stability-real.txt); p95 of a dossier grows by less than 10 percent on the real catalog |
| **P2, S2** | The page of the manifests says that 1 Gi is for 10,000 entities, and 3 Gi for 50,000 | avoids a pod killed before its first snapshot | a sentence | none | the page cites study 1 |

### Preparing and tracing experiments

| | Item | Benefit, bounded | Cost | Determinism and contracts | Accepted when |
|---|---|---|---|---|---|
| **P1, E1** | `target result attach` takes the ready pods counted before the start, and the explanation uses it. With it, the sentence on the load | separates "one pod, replaced" from "one of several": 18 of 33 runs on one pod read `supports` in the harness | an option, an optional field, three sentences | the reading never changes. No change to proposals or digests. An older `target` refuses a result that has the field | on the recorded run of one replica, the explanation names the one pod; without the option the file differs from today's by the sentence on the load alone |
| **P2, E2** | `proposal status` says when two stored proposals name one workload | 36 of 151 entities on the real catalog have two drafts, from two targets | a comparison of files already read | deterministic; a line more in the status | a pair of fixtures, an API and its provider, shows it on both |
| **P2, E3** | [Complete a draft](../../how-to/complete-a-draft-and-store-it.md) opens with two questions: how many pods serve it, and who tolerates its absence? | an experiment whose outcome is known is not prepared | two sentences | none | they come before the first field to fill in |

E1 and E2 wait for task 6.6.

### Optional use of traces

| | Item | Benefit, bounded | Cost | Determinism and contracts | Accepted when |
|---|---|---|---|---|---|
| **P3, T1** | Nothing in TARGET: the operator runs [the one count](../studies/declared-and-observed.md#the-one-count) | settles Q4 for good | an afternoon on the operator's side, by estimate | none | three numbers are shared |

### Interesting and not justified

- **Walking the outgoing edges in the second pass of Brandes.** A third less time for betweenness, E4. It saves milliseconds on the real catalog, and changes last digits, which proposals and ranks read.
- **glibc or mimalloc in the image.** Twice as fast for twice the memory: decision 4.
- **Betweenness of a what-if on several threads.** Saves 3 ms on the real catalog.
- **The dependent tolerance hypothesis.** The one that speaks of a blast radius; it needs an outage somebody accepts, and a first run of the first hypothesis.
- **Labels gained and lost between two snapshots.** One owner that starts declaring moves 3 to 105 labels with nothing changed in production.

## 4. What TARGET should not build

- **Sampling, decomposition or incremental betweenness.** The exact values cost 4 ms. An approximation would trade determinism for nothing.
- **An availability figure.** On the catalog it is a function of the exposure. On traced graphs, where there is more to read, the two studies err at low failure by about 10 points and disagree on the **sign**: optimistic in
  [2512.12314v1](https://arxiv.org/abs/2512.12314) (Table 2), pessimistic in [2506.11176v2](https://arxiv.org/abs/2506.11176) (Table 1).
- **Anything that reads two paths as a fallback.** Declared dependencies are conjunctive.
- **A concentration or stability score.** The counts are there; a score would hide which relation to check.
- **A finding for "declared and never seen".** It proves nothing.
- **An order of experiments.** What orders them elsewhere, traffic and fallbacks, is in no catalog.
- **Load generation, or a field for the load.** One sentence is what the evidence supports.

## 5. The predictions of §11

| # | Marked | Why |
|---|---|---|
| 1 | right | 0.3 to 0.8 s against 16; 2.7 canonical edges per entity against 4 declared relations. Touched by §2.2 before the work |
| 2 | right on the shapes that bind, wrong on the dense one | on the large shape R26 hides 286 ms, and every paper together could save 37. On the dense shape betweenness alone is 1,511 ms |
| 3 | right | by 9 orders of magnitude for a value of 1, and still for the largest node. Touched by §2.2 before the work |
| 4 | right | 24 ms in a refresh of 0.7 s |
| 5 | right, as we rank it | S1 comes first. No user has confirmed it, and it came from looking at one relation, not at the thresholds |
| 6 | right | none of the candidates of §6.3 passes. S1 is stability information |
| 7 | partly | ready pods are the first addition. They belong to the result, not to the proposal, and the status line E2 is worth having too |
| 8 | right, on paper | untested until T1 |

## 6. What the operator must supply

1. The run of task 6.6, with the ready pods counted and `experiment.log`.
2. A daily snapshot, with a ledger.
3. The count of workload hints (R39): `mise run hints-count`, on the real catalog.
4. The one count of study 8.
5. The peak memory of a real ingest: API definitions are stubs in the fixtures, so the figures here are lower bounds.

## 7. Departures from the brief

- Files outside `docs/` and `spikes/`: `mkdocs.yml`, without which the check of the documentation fails, and the export of the beads. `CLAUDE.md` was left alone, so it does not name this brief.
- Three papers were added: [2510.15490v2](https://arxiv.org/abs/2510.15490) (study 8) is cited; [2412.01416v2](https://arxiv.org/abs/2412.01416) and Kesim et al. 2020 were read for Q2 and changed nothing.
- CERES could be read, from a preprint of its authors ([PDF](https://aet.cit.tum.de/research/publications/speth2026ceres.pdf)). Esen et al. could not, and supports nothing here.
- Statements of the brief that do not hold as written: the range of samples of KADABRA, the deletions covered by two of the dynamic methods, "nothing to remove" (all in [study 3](../studies/graph-algorithms.md)); the replica count as the fact that
  changes the model most ([study 7](../studies/reading-an-experiment.md)); in §5.3, timeouts are not a ranking factor at Netflix, and "no catalog holds them" is the inference of the brief. None changes a verdict.

## 8. Open risks

[R14, R26, R31, R32, R33, R9 and R55](../risks.md) carry the figures of this research. R33 stays open until a real ingest is measured.

## 9. Independent review

REVIEW
