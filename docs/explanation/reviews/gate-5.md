---
title: Gate 5
description: The gate of the graph research brief, a verdict for every hypothesis and question, a ranked list of what is worth building, what TARGET should not build, the predictions marked, and what the operator must supply.
audience: maintainers
status: active
updated: 2027-01-01
---

# Gate 5

The gate of the [research brief](../brief-graph-research.md), after its four phases. No production change was made.

**Since.** The operator accepted decision 3 on 2027-01-01: S1, S2 and E3 are written. The other decisions are open.

**The answer.** One addition to the code is worth considering, and it waits for a real run: a result records **how many pods were ready** before it. The rest is a few sentences of documentation and one line of a
status. Nothing is P0. No algorithm is worth changing: the analysis takes 24 ms on the real catalog and under a
second at 50,000 entities. What holds TARGET back is not in the code: **no experiment has been run by the operator, and no series of snapshots is kept.**

## 1. Decisions for the operator, ranked

| # | Decision | Recommendation |
|---|---|---|
| 1 | Start the daily series of snapshots now | **Yes.** It is the only item that gets worse by waiting, and H3 depends on it. How: [brief §8](../brief-graph-research.md#8-a-real-series), with the precisions of [study 5](../studies/indicators-and-time.md) |
| 2 | Run task 6.6 before anything of Track R is built | **Yes.** Every Track R item is argued from the harness. The first reader of a real result may ask for something else |
| 3 | Write the documentation items S1, S2 and E3 now | **Yes.** They are sentences, and S1 tells a reader how to check a label that in seven cases of ten rests on one declared relation |
| 4 | Keep the image on musl | **Yes.** It is half as fast and costs no budget. glibc is faster, and under the same limits takes the service to 1,002 MB of 1,049 at 10,000 entities; at 50,000 it is killed at 3 Gi where musl holds. Reopen if latency during a refresh becomes a budget |
| 5 | Confirm or drop the provisional budgets 3 and 4 | **Drop them as requirements.** They are met by 1.3 to 18 times, the least by `targets` over HTTP with the image at 50,000 entities, and no user has asked for them |

## 2. Verdicts

A cost has a level and no kind of §3: it is measured on TARGET, and observes no system.

| | Verdict | Level, kind | Study |
|---|---|---|---|
| R26 | explained: `memcpy` of musl on one thread, the lock of its allocator on several | E4; for the service, the lock as the cause is by argument | [2](../studies/unexplained-costs.md) |
| R31 | explained: 1.6 is the direction of the second pass, 1.4 the machine | E4 | [2](../studies/unexplained-costs.md) |
| R32 | measured: 3 ms on the real catalog, half a second at 50,000 entities | E4 | [2](../studies/unexplained-costs.md) |
| R14 | measured: a command peaks at 1.29 GB at most at 50,000 entities, dense shape aside | E4 | [1](../studies/performance-at-scale.md) |
| R33 | measured: 449 MB at most at 10,000, 2.24 GB at 50,000, where 3 Gi holds | E4, a lower bound: stub definitions | [1](../studies/performance-at-scale.md) |
| H1 exact headroom | rejected: no budget unmet | E4 | [3](../studies/graph-algorithms.md) |
| H2 sampling | rejected | E5, from E1 and E4 | [3](../studies/graph-algorithms.md) |
| H4 memory of reachability | rejected: a manifest value does it | E4 | [3](../studies/graph-algorithms.md) |
| H5 incremental metrics | rejected | E5, from E1 and E4 | [3](../studies/graph-algorithms.md) |
| H6 label stability | partly confirmed: stable against the floor, but 240 of 344 "Potential SPOF" rest on one declared relation | E4, declared | [4](../studies/label-stability.md) |
| H3 time | partly confirmed; validation not testable today | E4 on synthetic evolutions | [5](../studies/indicators-and-time.md) |
| H7 concentration | rejected: all 62 carry the hub label | E4, declared | [5](../studies/indicators-and-time.md) |
| Q1 a missing property | rejected | E4 and E1, declared | [5](../studies/indicators-and-time.md) |
| Q2 choosing | partly confirmed: stop a useless run. The second hypothesis is not testable today | E4 for the counts, E3 for the use | [6](../studies/choosing-an-experiment.md) |
| Q3 reading | confirmed for one fact, the ready pods | E4, experiment, harness only | [7](../studies/reading-an-experiment.md) |
| Q5 load | partly confirmed, by argument: no change | E3 | [7](../studies/reading-an-experiment.md) |
| Q4 traces | not testable today: one count is missing | E3; E2, traced, for the asymmetry | [8](../studies/declared-and-observed.md) |

**Track P is closed.** No research budget is unmet on the fixtures, and no candidate was prototyped. A real ingest, with whole API definitions, could reopen the one on memory.

## 3. Ranked list

**P0: nothing.** No E4 finding shows TARGET wrong or unusable today.

### Structural analysis

| | Item | Benefit, bounded | Cost | Determinism and contracts | Accepted when |
|---|---|---|---|---|---|
| **P2, S1** | [Find potential SPOFs](../../how-to/find-potential-spofs.md) says: check the incoming relation the dossier lists first, then ask `target whatif --remove-edge` | 240 of 344 "Potential SPOF" of the real catalog lose the label without one declared relation; the sentence points at it in 207 | two sentences | none | they are true of [`stability-real.txt`](../studies/label-stability/stability-real.txt), and one example shows it |
| **P2, S2** | The page of the manifests says that 1 Gi is for 10,000 entities, and that 3 Gi held for 50,000 with stub API definitions | avoids a pod killed before its first snapshot | a sentence | none | the page cites study 1 |

### Preparing and tracing experiments

| | Item | Benefit, bounded | Cost | Determinism and contracts | Accepted when |
|---|---|---|---|---|---|
| **P1, E1** | `target result attach` takes the ready pods counted before the start, and the explanation uses it | separates "one pod, replaced" from "one of several": 18 of 33 runs on one pod read `supports` in the harness | an option, an optional field, two sentences | the reading never changes. No change to proposals or digests. An older `target` refuses a result that has the field or its sentence | on the recorded run of one replica, the explanation names the one pod; without the option the file is byte for byte today's; every result stored today is still read |
| **P2, E2** | `proposal status` says when two stored proposals name one workload | 36 of 151 entities on the real catalog have two drafts, from two targets | a comparison of files already read | deterministic; a line more in the status | a pair of fixtures, an API and its provider, shows it on both |
| **P2, E3** | [Complete a draft](../../how-to/complete-a-draft-and-store-it.md) opens with two questions: how many pods serve it, and who tolerates its absence? | an experiment whose outcome is known is not prepared | two sentences | none | they come before the first field to fill in |

E1 and E2 wait for task 6.6.

### Optional use of traces

| | Item | Benefit, bounded | Cost | Determinism and contracts | Accepted when |
|---|---|---|---|---|---|
| **P3, T1** | Nothing in TARGET: the operator runs [the one count](../studies/declared-and-observed.md#the-one-count) | settles Q4 for good | an afternoon on the operator's side, by estimate | none | three numbers are shared |

### Interesting and not justified

- **Walking the outgoing edges in the second pass of Brandes.** A third less time for betweenness, E4. It saves milliseconds on the real catalog, and could change last digits, which proposals and ranks read.
- **Another C library or allocator in the image.** glibc is twice as fast for twice the memory; mimalloc on musl 1.2 to 1.5 times, for a dependency: decision 4.
- **A field of the dossier for the relation a label rests on.** The dossier shows it in 207 of 240 cases; the field would serve 33.
- **A sentence on the load in every result.** Argued, not measured (E3), and an older `target` would refuse every new result.
- **Betweenness of a what-if on several threads.** Saves 3 ms on the real catalog.
- **The dependent tolerance hypothesis.** The one that speaks of a blast radius (an upper bound); it needs an outage somebody accepts, and a first run of the first hypothesis.
- **Labels gained and lost between two snapshots.** One owner that starts declaring moves 3 to 105 labels with nothing changed in production.

## 4. What TARGET should not build

- **Sampling, decomposition or incremental betweenness.** The exact values cost 4 ms. An approximation would trade determinism for nothing.
- **An availability figure.** On the catalog it is a function of the exposure. On traced graphs, where there is more to read, the two studies err at low failure by about 10 points and disagree on the **sign**: optimistic in
  [2512.12314v1](https://arxiv.org/abs/2512.12314) (Table 2), pessimistic in [2506.11176v2](https://arxiv.org/abs/2506.11176) (Table 1).
- **Anything that reads two paths as a fallback.** Declared dependencies are conjunctive.
- **A concentration or stability score.** The counts are there; a score would hide which relation to check.
- **A finding for "declared and never seen".** The traces may have missed it.
- **An order of experiments.** What orders them elsewhere, traffic and fallbacks, is in no catalog.
- **Load generation, or a field for the load.** The evidence is an argument.

## 5. The predictions of §11

| # | Marked | Why |
|---|---|---|
| 1 | right | 0.3 to 0.8 s against 16; 2.7 canonical edges per entity against 4 declared relations. Touched by §2.2 before the work |
| 2 | right on the shapes that bind, wrong on the dense one | on the large shape R26 hides 286 ms, and every paper together could save 37. On the dense shape betweenness alone is 1,511 ms |
| 3 | right | a path drawn at random meets a node of value 5 once in 7.9 million draws, and the largest once in 7,500, against 6,271 traversals. Touched by §2.2 before the work |
| 4 | right | 24 ms in a refresh of 0.7 s |
| 5 | wrong, as we rank it | Track A gives a sentence, and the one addition to the code is of Track R. The stability of R9 is the finding that changes most how a label is read |
| 6 | right | none of the candidates of §6.3 passes, and the relation a label rests on is in the dossier already |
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
- Three papers were added, where §5 allows one only if it changes a verdict, and none did: [2510.15490v2](https://arxiv.org/abs/2510.15490) (study 8) is cited as support; [2412.01416v2](https://arxiv.org/abs/2412.01416) and Kesim et al. 2020 were read for Q2.
- CERES could be read, from a preprint of its authors ([PDF](https://aet.cit.tum.de/research/publications/speth2026ceres.pdf)). Esen et al. could not, and supports nothing here.
- Statements of the brief that do not hold as written: the range of samples of KADABRA, the deletions covered by two of the dynamic methods, "nothing to remove" (all in [study 3](../studies/graph-algorithms.md)); the replica count as the fact that
  changes the model most ([study 7](../studies/reading-an-experiment.md)); in §5.3, timeouts are not a ranking factor at Netflix, and "no catalog holds them" is the inference of the brief. None changes a verdict.

## 8. Open risks

[R14, R26, R31, R32, R33, R9 and R55](../risks.md) carry the figures of this research. R33 stays open until a real ingest is measured.

## 9. Independent review

An agent with a fresh context read the brief, the eight studies, their raw outputs, the programs and this page, and edited nothing. It gave 1 blocker, 11 major and 14 minor findings. All but one were accepted.
**It has not seen the resolutions.** They were checked by the author alone.

| Finding | Resolution |
|---|---|
| Blocker: the dossier already shows the relation of S1, in 82 of the 85 cases called hidden | confirmed by our own count, 207 of 240. S1 goes from P1, a field, to P2, a sentence. Predictions 5 and 6 marked again |
| "176 of 344" tests half of the rule of the label | confirmed: 240 with the rule on systems and owners. Program, study, R9 and this page corrected |
| the image ran with two CPUs, glibc with the whole machine | measured again under the same limits. The gap holds: 7 to 9 s against 1.2 to 1.4 |
| E1 understated its break with older versions, and the load sentence is E3 | the cost is written, the criterion covers stored results, the load sentence is dropped |
| "3 digits differ" does not show an effect of direction | withdrawn: not measured |
| budgets "met by 2 to 20 times"; the five numbers not on the worst shape | corrected: 1.3 to 18 times; the filled shape |
| raw outputs without commands; `diff` and musl at 50,000 missing | `spikes/graph-research/run.sh` holds them all; both measured |
| memory conclusions firmer than a lower bound allows | 3 Gi was run as a limit, on two shapes. "On stub definitions" is written beside each |
| minor: a label left out, units, sample sizes, "upper bound", stale rows of the register, the papers added, and others | corrected. Studies 1 and 2 stay some 60 words over two pages. R55 keeps its likelihood: two stored proposals are common, two engines at one time were not observed |
| minor, not taken: a kind for each cost | §3 gives kinds to evidence about a system; a cost of TARGET has none. Said above the table |

Not checked by the reviewer: the benchmarks were not run again by it, and some locators of papers (KADABRA, SILVAN, 1406.4173, CERES R-F-015, 2606.04047, 2508.11571) were not looked up. The table of 2510.15490 that it could not read was checked since: the text says it
for two benchmarks of three.
