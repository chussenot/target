---
title: "TARGET research brief: graph analysis, resilience and chaos experiments"
description: "Source of intent for one research and validation task: what would make TARGET better at finding structural risk, choosing an experiment and reading its result. No production change."
audience: contributors, maintainers
status: active
updated: 2027-01-01
---

# TARGET research brief: graph analysis, resilience and chaos experiments

This brief is committed as `docs/explanation/brief-graph-research.md`. Read `CLAUDE.md`, [the build brief](brief.md), [the status](../reference/status.md) and this page at the start of every session.

It asks for research, not implementation, and for one answer:

> What is the smallest set of changes that would make TARGET better at finding structural risk, choosing an experiment and reading its result, without changing what TARGET is? And what should it deliberately not build?

"No change is justified" is an acceptable answer, for the whole or for any part.

It was written against commit `a3bcc66`, version 0.3.1, and merges an earlier brief on graph algorithms with an addendum on resilience and chaos engineering. Where the repository differs from this page, the repository is right. Its process, conventions, agents and harness apply as they are. No hypothesis below is established, including the ones this page favours.

## 0. Operator inputs

| Input | Value | Note |
|---|---|---|
| Scale target | 50,000 entities, 200,000 declared relations | the only scale beyond today's that [the architecture](architecture.md) §6 names |
| Machine | the session's, recorded as shared or dedicated | the operator may name a dedicated one for the decisive runs |
| Live catalog, tracing backend, clusters | no access for the agent | build brief §0: the operator runs, and shares counts |
| Task 6.6, the experiment gate | not done: no package has been run outside the harness | decides how far Track R can go (§1.3) |
| Count of workload hints on the real catalog | not shared (R39) | same |
| A real series of snapshots | not started (§8) | decides what can be said about time |
| Final gate | on | the next free gate number |

## 1. Three tracks, three closing rules

| Track | Question |
|---|---|
| **P, performance** | Is a research budget unmet at the scale target, and what is the cheapest way to meet it? |
| **A, analysis** | Can snapshots answer a question an engineer asks and the current output does not? |
| **R, resilience experiments** | What would make a proposal better chosen, or its result better understood? |

**Order.** H0 first (§4.1). Track P closes before any other algorithmic work. Tracks A and R do not wait for it, and never take its place.

### 1.1 Closing rule of Track P

An optimization is examined against a measured, unmet research budget, never for its own interest. A budget that a flag or a manifest value can meet is met that way.

Before any prototype, write five numbers, each from a committed measurement:

1. the duration, or the memory, of the phase the candidate touches;
2. its share of the whole command or request;
3. the most that could be saved if that phase were free;
4. the budget unmet, and by how much;
5. the least improvement that would meet it.

If number 3 is below number 5, or no budget is unmet, the candidate closes without a prototype. This holds for algorithms, data structures, build changes and parsing alike. A speed-up reported by a paper replaces none of the five.

### 1.2 Closing rule of Track A

An indicator survives only if it:

- is computed from snapshots alone;
- answers a question stated in one sentence, that an engineer investigating resilience would ask;
- says something the labels, the dimensions, the coverage report and the dossier do not;
- can be worded under the build brief: declared, upper bound, no score, nothing operational;
- is checked on `fixtures/backstage/real-catalog`, not only on generated graphs.

### 1.3 Closing rule of Track R

A change survives only if it alters **which experiment someone runs** or **how a reading is understood**, and is:

- an addition to the existing proposal, result or dossier, or a sentence in a document. No new subsystem;
- free of any score (ADR 0012) and of any fact TARGET cannot know;
- traced to a case: a risk of the register, a run in the harness, or the operator's run.

**No real experiment has been run yet.** Until task 6.6 is done, nothing in Track R is ranked above P1, and a change that only a real run could justify is "not testable today".

## 2. What is known

Pointers to verify, not conclusions to trust.

### 2.1 Performance

[Performance baseline](studies/performance-baseline.md), recorded with version 0.1.0. Reproduce it before comparing. One thread, 10,000 entities:

| | `generated-large` | `generated-dense` |
|---|---|---|
| Read, parse and check the snapshot | 157.7 ms | 222.5 ms |
| Betweenness | 50.4 ms | 2,071.1 ms |
| The whole analysis | 134.3 ms | 2,185.8 ms |
| `target targets`, the whole command | 420.1 ms | 2,613.5 ms |

The study calls `generated-dense` "not a likely catalog". Nothing was ever run at the scale target. The manifests run the service with `--threads 2` and 1 Gi, sized for 10,000 entities.

### 2.2 The real dependency graph

Computed on 2027-01-01 from the relations of `fixtures/backstage/real-catalog`, with networkx and outside TARGET: `library` components kept, labels not computed. **Recompute it with TARGET before citing it.**

| Measure | Value |
|---|---|
| Nodes and edges of projection D | 6,271 and 5,831; 2,164 nodes have no edge |
| Nodes with both a dependency and a dependent | 506. Only these can have a betweenness above zero |
| Edges visited by one traversal from every source | about 44,000, against 36.6 million for nodes times edges |
| Largest strongly connected component | 19 nodes |
| Largest betweenness before normalization | 5,246. The floor of `transit-point` is 5 |
| Value at the top 5 percent rank | 1.5, below that floor: on this catalog the floor decides the label, not the rank |
| Blast radius of 5 or more | 561 nodes, of which 83 at 5 or 6 |
| Edges that point to the top 1 percent of nodes | 46 percent |

If TARGET confirms the third line, exact betweenness on the real shape costs close to nothing, and H1, H2 and H5 close on that shape by number 1 of §1.1.

### 2.3 Experiments

- The proposal already holds most of what the addendum asked for: hypothesis, target, fault, environment, precondition and hypothesis probes, abort conditions, recovery, the label and evidence it comes from, a digest. A result is a separate file, and a reading `supports`, `contradicts` or is `inconclusive` ([Experiment proposals](../reference/experiment-proposals.md)).
- The mapping from a label to an experiment exists: four labels give a draft, every other case a typed refusal. One hypothesis is built, `replica-tolerance`. A second one, dependent tolerance, is named in the change brief §4.2 and not built.
- Structural and experimental evidence are kept apart ([Two kinds of evidence](two-kinds-of-evidence.md)).
- The known weaknesses of a reading are in [the register](risks.md): R47 and R61 (the number of pods is unknown), R51 (the selector can match another workload), R53 (a probe can fail before the fault).
- No tracing integration exists. Runtime sources are out of scope of the MVP (build brief §2).

## 3. Evidence

Two independent axes. Every claim carries both.

| Level | Means |
|---|---|
| E1 | a theorem, with its assumptions |
| E2 | measured by a paper's authors. At most E3 for TARGET |
| E3 | relevant to TARGET by argument, not measured here |
| E4 | measured on TARGET, command and raw output committed |
| E5 | rejected, with the reason. "Unsupported" is not E5: it is an open question |

| Kind | Says |
|---|---|
| declared | what teams wrote in the catalog |
| traced | what was seen, in a window, under a load, where instrumentation exists |
| simulated | what a model gives under its assumptions |
| experiment | what one run showed, once, in one environment |
| production | what an incident showed |

One kind is never presented as another. P0 needs E4. Nothing below E4 justifies a production change.

## 4. Hypotheses and questions

The addendum numbered its questions R8 to R12. Those are ids of the risk register, with other meanings. They are Q1 to Q5 here.

### 4.1 H0 first

No algorithmic candidate is examined before these close. The register holds observations, not explanations: assume no cause.

For each: the observation reproduced, the execution path, a measured explanation or a plain "unknown" with what was ruled out, the most that fixing it could bring, the smallest experiment that would confirm a fix.

| Risk | Observation | Closes when |
|---|---|---|
| R26 | the image binary is about twice as slow, four threads no faster than one | both binaries are timed on one machine, the cause is measured or unknown, a remedy is priced |
| R31 | betweenness takes 2,071 ms where the spike measured 939 ms, on another graph of the same shape | both are timed on the **same** graph |
| R32 | a what-if recomputes betweenness on one thread | its cost is measured on the real shape and at the scale target |
| R14 | memory at the scale target is unknown | the peak of every command is measured there |
| R33 | memory of the service during a refresh was never measured | it is measured at both sizes; the output is the limit the manifests need |

### 4.2 The others

| | Statement | Track | Starting point |
|---|---|---|---|
| H1 | Exact betweenness has headroom worth taking | P | §2.2 says not on the real shape. Examine only if a budget is unmet |
| H2 | Sampling can screen candidates | P | §5.1: the error of the published runs is larger than every value in the real graph |
| H4 | Reachability can use less memory | P | bit rows over the condensation exist. What remains is R14 and R33 |
| H5 | Metrics can be updated incrementally | P | bounded by the cost of a full analysis |
| H3 | Snapshots support temporal analysis | A | §6.2 |
| H6 | Labels need stability information | A | §6.1 |
| H7 | Concentration is under-explained | A | with Q1 |
| Q1 | Some resilience property of the catalog graph is not yet reported | A | §6.3 |
| Q2 | TARGET could help choose the next experiment | R | §7.1 |
| Q3 | A reading could be made less ambiguous | R | §7.2 |
| Q4 | Traces could show where the catalog is wrong | R | §7.3, on paper only |
| Q5 | The load during a run matters to its reading | R | §7.2, one question |

Each ends confirmed, partly confirmed, rejected, or not testable today with the missing evidence named.

## 5. Literature

Most of the reading was done on 2027-01-01. The notes are leads, with the version read. **Verify in the text every statement that carries a verdict, and give its section, table or theorem.** Do not write cards for papers this page drops. Add a paper only if it changes a verdict, three at most.

### 5.1 Graph algorithms

| Paper | Read | What it gives, and what stops it |
|---|---|---|
| [1209.6007](https://arxiv.org/abs/1209.6007) Sarıyüce et al. | full text | Exact reductions. Measured on undirected graphs only; the conclusion says some techniques would need "a complete modification" for directed ones. About 59 percent less time on average over 21 graphs, of which a plain breadth-first node ordering gives about 20. In real graphs, cutting at articulation points rarely splits the graph in comparable parts |
| [1406.4173](https://arxiv.org/abs/1406.4173) Brandes++ | full text | Defined for undirected graphs, and needs a partition as input. The reported speed-ups are for **200 chosen target nodes**, in Python. The version for all nodes multiplies the main step by the square of the number of parts and has no experiment. Graphs without small cuts, such as hub-dominated ones, gain little |
| [1708.08739](https://arxiv.org/abs/1708.08739) Chehreghani et al. | full text | Exact betweenness of one node in a directed graph. TARGET needs all of them. Its tables are the useful part: KADABRA at an error of 0.01 drew 13,618 to 19,908 samples and returned 0 for all 40 randomly chosen nodes, whatever their true value |
| [1604.08553](https://arxiv.org/abs/1604.08553) KADABRA, [2106.03462](https://arxiv.org/abs/2106.03462) SILVAN | abstracts | Absolute error on the normalized value. On 6,271 nodes an error of 0.01 is about 393,000 before normalization. The largest value in the real graph is 5,246, and the label is decided at 5 |
| [1311.2147](https://arxiv.org/abs/1311.2147) Nasre et al. | full text | Edge insertion or weight decrease only. **No deletion**, and a refresh of a catalog removes as well as adds. Keeps distances and path counts for every pair, and one shortest-path graph per source |
| [1510.07971](https://arxiv.org/abs/1510.07971), [1506.05783](https://arxiv.org/abs/1506.05783) dynamic betweenness | abstracts | For networks of millions of edges, and a theoretical bound |
| [2311.12314](https://arxiv.org/abs/2311.12314) sparsification | abstract | An experiment on 14 graphs, not a guarantee. A graph of fewer edges than nodes has nothing to remove |

One page closes this: confirm §2.2 with TARGET, redo the arithmetic, give the verdicts. If the exact computation is as cheap as §2.2 suggests, no prototype is written for H1, H2 or H5, and no top-k recall is measured: there is nothing to approximate.

### 5.2 Structure over time

| Paper | Read | What it gives, and what stops it |
|---|---|---|
| [2606.25949](https://arxiv.org/abs/2606.25949) The Dependency Black Hole | full text | One industrial case of 267 microservices, observed once. A vocabulary and three hypotheses. No threshold, no metric, no measured evolution; the authors call it an initial validation, not a statistical proof. Its evidence includes libraries and issue-tracker links. Its "magnets" are what `fan-in-hub` and `transit-point` already name |
| [2606.04047](https://arxiv.org/abs/2606.04047) temporal communities | full text | Six releases of the train-ticket benchmark, 42 services, two communities. Random starts, and the seventh release could not be fitted. **Same system and same lead author as 2508.11571: not independent evidence** |
| [2508.11571](https://arxiv.org/abs/2508.11571) temporal networks | abstract | A research summary: 7 instants, 42 services at most |
| [2501.15387](https://arxiv.org/abs/2501.15387) technical debt | abstract | Fan-in and fan-out of classes, not of services |
| [2501.11778](https://arxiv.org/abs/2501.11778) change impact | full text | Rebuilds an architecture from Java source. Nothing on incremental graph metrics |
| [2105.00419](https://arxiv.org/abs/2105.00419) robustness survey | abstract | Mostly connectivity measures: projection U, never impact |

### 5.3 Resilience and chaos engineering

| Paper | Read | What it gives, and what stops it |
|---|---|---|
| [2506.11176](https://arxiv.org/abs/2506.11176) Krasnovsky, model discovery | full text of v1, abstract of v2 | Availability by simulation from a traced graph. Version 2 changed the title from "Alternative to" to "**Gateway to** Chaos Engineering": cite that one. The model needs replica counts, the services each endpoint requires and the mix of requests. The catalog has none. Replicas on five services moved the prediction from 0.161 to 0.305 |
| [2512.12314](https://arxiv.org/abs/2512.12314) Krasnovsky, asynchronous semantics | full text | 16 services. The model is about **10 points too optimistic when few services fail**, which is the case of one failure, and 12 too pessimistic when most do; error per endpoint 17 to 28 percent. The null result on Kafka follows from its success rules, which name no consumer, and the author calls it specific to the demo. The traced graph had 22 to 30 edges from one run to the next, with every request traced |
| [1905.04648](https://arxiv.org/abs/1905.04648) Basiri et al., Netflix | full text, **added** | The only source here on choosing experiments. The order comes from traffic share, retries, fallbacks and timeouts: no catalog holds them. An experiment expected to fail, for instance on a call without fallback, is **not run**: it is already something to fix. Gathering the facts in one view found defects before any run. Self-service alone found few users |
| CERES, Speth et al., ICSA 2026, [DOI](https://doi.org/10.1109/ICSA66085.2026.00022) | **not read**: the PDF could not be fetched | An eight-page short paper, with a [replication package](https://zenodo.org/records/18635970). Supports nothing until read |
| [Esen et al. 2026](https://doi.org/10.1016/j.csi.2025.104116) | abstract | A review of 31 articles. Use it to find sources |

**Dropped.** CHESS ([2303.07283](https://arxiv.org/abs/2303.07283), read): evaluates self-healing systems; its experiment template, steady state then action, is what a proposal already has. ChaosMachine ([1805.05246](https://arxiv.org/abs/1805.05246)): `try`-`catch` blocks in the JVM. Transitive reduction ([2504.18161](https://arxiv.org/abs/2504.18161)): removes declared edges, and no question here needs it.

## 6. Track A

### 6.1 Label stability (H6)

The data gate found 345 targets with "Potential SPOF" on the real catalog, near 6 percent. The third reported by R9 is of the generated one. Start from that: the problem may be smaller than it was thought to be.

- How far is each label from the threshold that gave it? How many sit at the floor?
- Which condition decides in practice: the rank or the floor?
- What changes when a floor moves by one, and when a share of declared edges is removed?
- Could an engineer tell a robust label from a borderline one with what a dossier shows today?

Prefer margins read off the analysis to anything sampled. Edge removal is a seeded experiment for the study, never a product output and never a probability. Stability **across snapshots** needs the series of §8 and is not testable today.

"The labels are stable enough" and "the dossier already shows it" are valid conclusions.

### 6.2 Time (H3)

Three different things: `target diff` compares contents and exists; a temporal analysis would run the existing analysis on two snapshots and compare the results; incremental computation is H5 and is not implied by either.

An indicator is **defined**, then **exercised** on synthetic evolutions, then **validated** on comparable real snapshots. Nothing is called validated today. Each one reports beside its value what could explain it otherwise: a team that started declaring its dependencies, a change of coverage, a renamed entity, another configuration, another tool version.

Community detection is not pursued: its published form is randomized, and nothing maps a community to a business domain without metadata.

### 6.3 Structural resilience indicators (Q1, H7)

List the candidates against what exists. Expect most to be covered: concentration by `fan-in-hub`, bottlenecks by `transit-point`, articulation points, bridges and cycles as themselves, removal by the what-if.

Two families are closed here, for the study to check:

- **Redundant or alternative paths.** Declared dependencies are conjunctive (build brief §3.3). Two paths are two ways for a failure to arrive, not a fallback.
- **Availability simulated on the catalog.** If every declared dependency is required and entities fail independently with probability *p*, an entity that requires *k* others, directly or not, keeps all of them up with probability (1 − *p*)^*k*. That is a function of its exposure, which is already reported. The simulation would add a number and no information.

What remains is removing several entities at once, which the what-if already accepts, and how to word concentration (46 percent of the edges on 1 percent of the nodes).

## 7. Track R

### 7.1 Choosing an experiment (Q2)

Do not redo the mapping from a label to a draft. Study what it lacks.

1. **The second hypothesis.** "Potential SPOF" is about dependents. `replica-tolerance` watches the target. What would dependent tolerance need: which dependents to probe and how many, a fault that deletes every pod when the contract stops at 99 percent, which environments? A probe already names the entity it observes.
2. **When not to run.** From Basiri: an experiment whose failure is expected is work to do, not an experiment. Which questions of a dossier, answered by a person, should come before a draft is completed?
3. **Redundant experiments.** Two proposals on one workload (R55), or one already answered for the same digest. What can `proposal status` say that it does not?
4. **Order.** Which existing dimensions help someone pick among the labelled targets, without a score? "None beyond the current sort" is an answer.

Faults other than pod deletion get one paragraph each: which label would call for it, what the catalog would have to know. No contract field.

### 7.2 Reading an experiment (Q3, Q5)

Take every risk about a reading and ask which **one fact, supplied by a person**, would remove the ambiguity.

- First candidate: the number of ready pods before the start. It separates "one of several" from "the only one" (R47, R61), and replica count is the fact that changes the model most in 2506.11176.
- Second: the load during the run (Q5). Would two readings of one proposal, under two loads, be comparable without it? A sentence in the result may be enough. TARGET generates no load and evaluates no SLO.

For each candidate: where it would live, who knows it, what a missing value means, what it changes in an existing reading, and its cost for the contract (a new field changes the schema, and digests).

### 7.3 Declared and observed (Q4)

A study on paper. No backend, no dependency, no format decided.

**The two directions are not worth the same.** An edge seen in traces and absent from the catalog is a fact about the catalog. An edge declared and never seen proves nothing: the sampling, the instrumentation, the window or the load may explain it. 2512.12314 saw its own graph change between runs on 16 services. The study keeps the first direction and says why the second is not a finding.

Answer:

- How would an observed service be matched to an entity, and how many entities carry the key? The fixture kept no annotation: this is a count for the operator.
- What does a message broker do to an edge, given that a catalog declares a topic, a broker or nothing?
- What is the smallest exchange that would do: a file of observed pairs with its window and origin, exported by someone, as results are?
- Which output would change: a coverage finding, an unknown of the dossier, or nothing?

Then write the one count that would settle it, for the operator to run: of the service pairs observed in a week, how many are declared? [Prior art](studies/prior-art.md) found no published measure of it.

## 8. A real series

Each day not collected is lost, and this is an operator action. The agent checks the statements below against the code, and reports what is missing.

- One `target ingest` a day into a data directory of its own, on persistent storage. Never that of a running service: the store assumes one writer (R27).
- `--retention` at least the number of days to keep: the default of 30 drops the first day on the thirty-first.
- A ledger beside it, one line a day: date, snapshot id, entity and edge counts, coverage headline, tool version. An unchanged catalog gives the same id and only moves `last-seen`, so the store alone cannot give the timeline back.
- Snapshots hold real names and are never committed. `scripts/anonymise.py` renumbers names at each dump, so an anonymized series would lose the identity of entities.

## 9. Budgets

| # | Operation and boundary | Value | Status |
|---|---|---|---|
| 1 | The analysis in memory, benchmark binary, four threads, at the scale target | about 16 s (architecture §6, an estimate on the dense shape) | **research budget**, binding on the catalog shape and the real shape |
| 2 | Memory of the service container, a refresh included | 1 Gi (the manifests, sized for 10,000 entities) | **research budget** at that size. At the scale target the output is the limit needed |
| 3 | `target targets`, the whole command, at the scale target | 20 s | provisional |
| 4 | HTTP `targets`, `dossier`, what-if without betweenness, warm, p95 | 250 ms, 1 s, 3 s | provisional. Today 31, 14 and 123 ms at 10,000 entities |
| 5 | The analysis with the image binary and `--threads 2`; a refresh; cold start; a what-if with betweenness | none | report only |

Only an unmet research budget opens Track P. A provisional value opens nothing until the operator confirms it, and becomes no requirement by being written here. A budget missed on the dense shape alone is reported and opens nothing. "Warm" is what `mise run bench` measures: one request at a time, no refresh. Raise `--whatif-requests` before reading a p95 of 20 requests.

## 10. Rules for measuring

- Record the machine, its load, the commit, the version, the build, the seed. A difference below the run-to-run spread is not a result. What cannot be measured is written "unavailable".
- Every number in a page comes from a raw output committed beside it, with its command.
- **Determinism.** Same snapshot, version and configuration give the same bytes on any number of threads: not negotiable. Between versions, a change of bytes is a decision: a last bit can move a rank, a label, its evidence, and turn a stored proposal to "drifted". List what reads those bytes before proposing one. A seeded random result is reproducible, not deterministic in that sense.
- Prototypes live in `spikes/` and are disposable.

## 11. Predictions

Written before the agent's work, to be marked right or wrong at the gate. They carry no authority.

Registered on 2026-12-31, unedited. Numbers 1 and 3 have since been touched by the calculation of §2.2; say so when marking them.

1. At the scale target, the analysis meets its budget on the catalog shape, and the real catalog is sparser than `generated-large`.
2. R26 and R31 together hide more time than every listed paper could save.
3. At TARGET's node counts, sampling with an error small enough to decide a label needs more traversals than the exact computation.
4. A full analysis is cheap enough that incremental computation has nothing to save.
5. The most useful outcome is in Track A: stability information for R9.

Registered on 2027-01-01:

6. No new structural indicator passes §1.2.
7. The one addition to proposals worth making is the number of ready pods.
8. Comparing with traces is useful in one direction only, and the matching of names is what limits it.

## 12. Scope

No change to production code, public APIs, snapshot or serialized formats, dependencies, the plugins, the Litmus export or the deployment. No OpenSpec change and no implementation bead for an unvalidated idea. A defect found on the way is a bead, not a fix. Two changes are open, `experiment-proposals` and `agent-tools`: work on a branch of your own and measure on a named commit.

Do not propose: a rewrite, a graph database, machine learning, a resilience score, an availability figure, an execution or load engine, a required tracing backend, a generic experiment abstraction, or any Datadog integration.

## 13. Deliverables

Studies as the repository writes them: one closed question, two pages at most, raw output beside the page ([Write a study](../how-to/write-a-study.md)).

| Study | Question |
|---|---|
| 1. Performance at scale | Which budgets are unmet, and where do time and memory go, on the real shape and at the scale target? |
| 2. Unexplained costs | What causes R26, R31 and R32? |
| 3. Graph algorithms | Does any technique of §5.1 pass §1.1? One page if §2.2 holds |
| 4. Label stability | §6.1 |
| 5. Indicators and time | §6.2 and §6.3: does anything pass §1.2? |
| 6. Choosing an experiment | §7.1 |
| 7. Reading an experiment | §7.2 |
| 8. Declared and observed | §7.3 |

**Phases.** 0: register this page, check §2, §8 and the operator inputs. 1: studies 1 and 2. 2: study 3, then close Track P. 3: studies 4 to 8, in parallel where possible. 4: the gate.

**The gate**, in `docs/explanation/reviews/`, as build brief §12.2 describes:

- one row per hypothesis and question: verdict, level and kind of evidence, study;
- a ranked list, P0 to P3, under four headings: structural analysis; preparing and tracing experiments; optional use of traces; interesting and not justified. Each item gives its bounded benefit, cost, effect on determinism and contracts, and a measurable acceptance criterion;
- what TARGET should not build, and why;
- the predictions, marked;
- what the operator must supply to settle the rest.

Stop there.

**Done when** every hypothesis and question has a verdict; every number has a command; every statement that carries a verdict has a locator; no candidate was prototyped without its five numbers; nothing is called validated on one snapshot, nor proven by one run; no file changed outside `docs/` and `spikes/`.
