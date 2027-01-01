---
title: "Where it can break"
description: "What can be predicted from the declared graph alone: how small it gets without changing an answer, how far a prediction holds, and which ten faults would test most of them."
audience: contributors
status: complete
updated: 2027-01-01
---

# Where it can break

## Question

The operator asked, on 2027-01-01: leave out of the graph everything that cannot be predicted, predict from what is left where things
could break, and say where an experiment should be run. With what the literature on graphs and prediction offers, if it is simple.

## Method

[`measure.txt`](where-it-can-break/measure.txt), from `spikes/predictive-research/run.sh`, on `fixtures/backstage/real-catalog`. An edge is kept when
[study 1 of the impact research](what-a-dependency-means.md) reads it as carrying. The traversal was written again, in another language, and gives the
exposures of [study 2](what-an-outage-exposes.md) for 743 targets of 743.

A *prediction* is a pair: "if `v` is unavailable, `w` may be hit". There are **10,741**, each part of an upper bound over declared dependencies. **None was compared with an outage.**

## Evidence

**1. The graph gets nine times smaller and answers the same** (E4)

| Step | Nodes | Edges |
|---|---|---|
| everything that can have a dependency | 6,271 | 5,831 |
| edges that carry, and their ends | 1,184 | 1,524 |
| a cycle is one node | 1,138 | 1,374 |
| same requirements and same dependents: one node | 666 | 805 |
| edges that others imply left out | 666 | **671** |

Unfolded, the last graph gives the 743 answers back, with no difference. This is reachability preserving compression ([Fan et al. 2012](https://homepages.inf.ed.ac.uk/wenfei/papers/sigmod12.pdf), §3.1): merge what
"share the same ancestors and descendants". The test is the one of causal abstraction: a smaller model is right when it predicts the same for every intervention allowed
([1906.11583](https://arxiv.org/abs/1906.11583), definition 2.5). The first step does most of the work, and it is the roles of the types, not an algorithm.

**2. Distance decides what is predictable.** Half of the predictions are more than three links long, and every link has to carry:

| Links | Share of the predictions, so far | True if a link carries 9 times in 10 | 7 in 10 | 5 in 10 |
|---|---|---|---|---|
| 1 | 14% | 90% | 70% | 50% |
| 2 | 33% | 81% | 49% | 25% |
| 3 | 46% | 73% | 34% | 12% |
| 6 | 76% | 53% | 12% | 2% |
| 10 | 94% | 35% | 3% | 0% |

The probabilities are **assumptions**, tried to see what depends on them, along the shortest chain. At 7 in 10, 97 percent of the predictions more likely than not are within three links. So the detail to drop is the far one.

**3. A wider level is steadier, and often says nothing.** With one edge in ten hidden, 17 percent of the targets that hit more than five keep the exact same list of entities, and 80 percent the same list of lower-level domains. But 129 of these
240 targets name no domain but their own. Systems are the useful level: 70 percent keep the same list, and 172 of 240 name another.

**4. Where it can break.** In the first 20 whatever the probability of a link:

| | Entities |
|---|---|
| **Hurts the most when it is lost** | `api-0047`, `component-1425`, `api-0052`, `component-0786`, `api-0024`, `component-1233` |
| **Most likely to be hit by the failure of another** | `component-0404`, `component-0351`, `component-1384`, `component-0078`, and eight APIs, all of `domain-0013` |

The second row supposes that everything fails as often as everything else. The catalog holds nothing on that: no age, change, incident or replica.

**5. Ten faults would put 73 percent of the predictions to the test.** A prediction is put to the test when it falls if the links of the target broken do not carry. A Component and the APIs it alone provides are one fault.

| Order | 1 fault | 5 | 10 | 20 |
|---|---|---|---|---|
| chosen for it | 27% | 62% | **73%** | 80% |
| betweenness, **in TARGET today** | 27% | 48% | **68%** | 76% |
| fan-in | 0% | 29% | 55% | 62% |
| blast radius (an upper bound), the order of the list today | 2% | 8% | **17%** | 32% |
| at random | 0% | 2% | 4% | 9% |

The first row is the best a simple greedy choice finds, by construction. The blast radius is a poor guide because its first rows repeat one region: they share the same dependents. Betweenness finds the passages.

| | Break | Through | Links shown | Predictions that rest on it | So far |
|---|---|---|---|---|---|
| 1 | `component-0656` | `api-0057` | 4 | 2,903 | 27% |
| 2 | `component-1384` | 15 APIs | 39 | 1,633 | 42% |
| 3 | `component-1425` | `api-0190` | 12 | 1,969 | 50% |
| 4 | `component-1877` | `api-0047` | 33 | 2,894 | 56% |
| 5 | `component-1108` | 6 APIs | 17 | 2,361 | 62% |
| 6 | `api-0118` | – | 10 | 390 | 66% |
| 7 | `component-0560` | 2 APIs | 9 | 651 | 68% |
| 8 | `component-1552` | `api-0163` | 16 | 1,010 | 70% |
| 9 | `component-1233` | 2 APIs | 9 | 1,194 | 72% |
| 10 | `component-0783` | – | 12 | 137 | 73% |

The choice is steady: with one edge in ten hidden, eight of the ten are chosen again, and the ten first chosen do as well as new ones within a point. Counting the unknown edges too, seven stay.

**6. The drafts of today do not test this.** A draft deletes **one pod** and asks whether the target still answers. That says nothing of its dependents. What is needed is the second hypothesis, "the dependents keep answering while the target is unavailable", which
[the earlier study](choosing-an-experiment.md) set aside: it needs a full outage and a probe for each dependent. Its cheaper form is a **question**: 161 links stand behind the ten, out of 1,524. Ask their owners first "does it keep serving without this?", and break only where nobody knows, or to check an answer.

## What the literature gives

| Paper | What it says | Here |
|---|---|---|
| [1508.01775](https://arxiv.org/abs/1508.01775) | failures of a power grid spread along a graph "dramatically different" from the physical one | a declared graph says where a failure **may** go. Only cascades say where it goes |
| [2609.27069](https://arxiv.org/abs/2609.27069) | locating a cause with a graph network or without: 0.867 against 0.864, no reliable effect | no graph neural network. It would need labelled incidents and telemetry too |
| [2202.06145](https://arxiv.org/abs/2202.06145) | network metrics of dependencies improve the prediction of defects in 5 settings of 9, sometimes marginally | position is a weak hint of **what fails**. It is not used here |
| [2109.04893](https://arxiv.org/abs/2109.04893) | 5 of 13 public outages of a cloud provider came from a dependency. How strong one is is read from traces | the question is worth asking, and a catalog does not hold the answer |
| [2103.03649](https://arxiv.org/abs/2103.03649) | the service that reports an outage is not the one that causes it in over 52 percent of them | predict who is hit, not only who fails |
| [2506.11176](https://arxiv.org/abs/2506.11176) v1 | simulation on a traced graph: 0.161 predicted, 0.186 measured, on one benchmark | works with replicas and the mix of requests, which the catalog lacks |
| [1908.06466](https://arxiv.org/abs/1908.06466) | reusing the result of each fault takes 321 injections to 39, on one benchmark | **the idea to take**: one result settles other questions |
| [2504.03122](https://arxiv.org/abs/2504.03122) | choose the experiment that could settle the most unknown edges | the count of point 5, on another problem |
| [1907.03902](https://arxiv.org/abs/1907.03902), [2312.06608](https://arxiv.org/abs/2312.06608) | fewer, wider nodes can carry more information; the variables to keep are those that predict the future | the operator's idea, named. Both need the dynamics, which nobody has measured here |

Every figure was read in the text of its paper. Of 2103.03649, 2109.04893, 2202.06145 and Fan et al., only the passages cited and their surroundings were read. No paper read predicts failures from a service catalog alone.

## Answer

**What fails first cannot be predicted from the catalog. Who may be hit can, up to about three links, and what to test first can be chosen well.** TARGET holds the right order already: betweenness. Nothing needs a learned model.

## Recommendations, ranked

| | What | Cost | Risk |
|---|---|---|---|
| **P0** | Choose experiments with `target targets --sort betweenness --kind component --exclude-type library,component-type-6`, not with the default order. The type excluded is that of the tools that tests require | none | the order ignores what an installation means, as the default does |
| **P1** | **Score the predictions on past incidents.** One line for each: what failed, who was hit. About a hundred links seen give the share that carries within ten points | the operator's: a table kept outside this repository | incidents that hit nobody are not written down, so the share comes out too high |
| **P1** | Ask the owners behind the ten targets, 161 links, before any fault | a few questions for each team | an answer is an opinion until a fault checks it |
| **P2** | Show the distance: "1, 2, 3 links, farther" beside the blast radius (an upper bound) | one field, the contracts and the plugin | read as a probability, which it is not |
| **P2** | An order "what rests on it" | a dimension of the analysis | 73 percent against 68: not worth it before P1 |
| **No** | A probability of failure in an output, or a graph neural network | – | a number with nothing behind it |

One decision is the operator's: to learn from results, a link shown not to carry would have to leave the next prediction. [ADR 0017](../decisions/0017-litmus-resources-as-files.md) forbids it today: a result changes no label and no rank. A separate document, predictions beside results, would keep the rule.

## Confidence

High for the counts, on one catalog. Medium for the choice of the ten: it rests on the roles of the types, "proposed, to confirm". **None for the truth of a prediction**: nothing here was compared with an outage, and a dependency nobody declared is in no row.

## Effect on the design

None. Nothing of the product changed.
