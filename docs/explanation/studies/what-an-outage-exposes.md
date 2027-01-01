---
title: "What an outage exposes"
description: "Study 2 of the impact research brief: how far the exposure moves from today's blast radius under three readings, what it does to the ranking and the labels, and the cheapest remedy."
audience: contributors
status: complete
updated: 2027-01-01
---

# What an outage exposes

## Question

With the readings of [study 1](what-a-dependency-means.md), how far does the exposure move from today's blast radius (an upper bound), and where does it matter
([research brief](../brief-impact-research.md) §5)?

**Reachable** is a fact about the graph. **Exposed** is an inference, under a stated reading. **Failed** is an observation, and there is none here.

## Method

[`exposure.tsv`](what-an-outage-exposes/exposure.tsv), by the command of study 1: 1,853 scenarios, one line for each reading, with the size by kind and role, the systems and the set. The removed entities are never in the set.

| | Scenarios |
|---|---|
| A, B, C | each Resource (1,374), Component (251) and API (102) that something requires |
| D | the Resources of one declared system (67), owner (45) or type (14), two or more |

Four readings: `today`, every edge open; `with-unknown`, without the edges that do not carry; `without-unknown`, without the unknown ones only; `carries`, those that carry only. The last two give the same result for everything that serves, so the text uses `with-unknown` and `carries`.

What is **counted** is what serves, or may (`roles.tsv`, column `counted`). An installation, a test or a tracker is crossed and not counted. Exposures are E4 by computation and E3 for what they say of an outage. Every one is an **upper bound over declared dependencies**.

## Evidence

**Half of what TARGET counts today has an end that does not serve.** Of 25,991 exposures, 7,729 come from removing an installation or a tracker, and 5,203 are of a test or an installation ([`levels.txt`](products-and-capabilities/levels.txt)). The tests make 4,628, the installations 8,132, the trackers 172. **13,059** are left; **10,741** without the unknown readings. For 675 of 950 scenarios the two last are the same.

**The ranking** ([`ranking.txt`](what-an-outage-exposes/ranking.txt)). 16 of today's first 50 leave, 19 without the unknown:

| Today's rank | Target | Today | With unknown | Without | |
|---|---|---|---|---|---|
| 1 to 4 | four `component-type-6` | 1,165 each | 8 | 0 | **leave**: 1,157 of their dependents are tests, see below |
| 5 to 10 | `resource-type-3`, `resource-type-4` | 174 to 176 | 171 to 173 | 166 | become the first |
| 11 to 13, 17 to 22, 35 to 37 | twelve `resource-type-1` | 106 to 173 | the same | 0 | **leave**: an installation is not a target |
| 31 to 33 | `resource-type-8`, `resource-type-11` | 117, 118 | the same | 0 | stay or leave with one answer of the operator |

Seven APIs, five services and four Resources that serve take the sixteen places.

**The four first rows are one fact shown four times.** Tests require two of these tools, `component-0602` (672) and `component-0412` (485). `component-1856` requires the three others and each requires it back, so the cycle gives all four the same count. TARGET labels them "Cycle member" already ([`remedies.txt`](what-an-outage-exposes/remedies.txt)).

**The labels hardly move, if only the edges that do not carry are left out**: 7 "Potential SPOF" of 344, 10 fan-in hubs of 153, 8 shared Resources of 46, 12 cluster couplings of 110, 5 transit points of 246. 33 of these 42 are trackers. The four tools **keep** "Potential SPOF": 8 dependents are left, above the floor of 5.
The labels move with the **unknown** edges: without them "Potential SPOF" falls to 180 (`without-unknown`) and fan-out hubs from 233 to 58.

**Shared Resources** ([`shared.txt`](what-an-outage-exposes/shared.txt)). Those that expose two domains or more:

| How | Today | With unknown | Without |
|---|---|---|---|
| required directly from two domains | 8 | **2** | 2 |
| through components and installations | 41 | 5 | 5 |
| only through an API | 139 | **70** | 45 |
| all | 188 | 77 | 52 |

Six of the 8 are installations. The two kinds do not call for the same action. A Resource required directly is shared infrastructure: its owner has several customers to warn. A Resource behind an API is a private dependency of a provider: the question goes to the **provider**, and the API is the
contract to look at, not the Resource.

**APIs with several providers** (scenario C, [`apis.txt`](what-a-dependency-means/apis.txt)). Losing one provider exposes at least what losing the API does, by the conjunctive reading. Whether one provider is enough is not in the catalog, and nothing here says it.

**Where the unknown weighs** ([`weights.txt`](what-a-dependency-means/weights.txt), part 4). 50 of 950 scenarios hold 1,516 of the 2,318 exposures that rest on an unknown, and 10 hold 776. Nine of these ten are Resources of `resource-type-8` or `resource-type-11`: **one question about two types, not fifty to teams.**

**Slow, not absent** (scenario E). Nothing is computed. One would have to know, for each call, its timeout and its retries, whether the caller waits, how many requests it can hold open, and the usual latency. None is in the catalog, and a slow dependency can expose more than an absent one, so the sets here
bound nothing about it.

## The remedies

The 1,157 tests make the first rows of today's list. Each remedy was computed with TARGET ([`remedies.txt`](what-an-outage-exposes/remedies.txt)).

| | Remedy | Corrects | Hides by mistake | Labels lost | Cost |
|---|---|---|---|---|---|
| 1 | `--platform-entity` on the four, and `--platform hide` | removes four rows, no count | nothing | none | none: it exists |
| 2 | `--exclude-type library,component-type-6` | the four rows leave | 24 tools as targets, some of which may serve | 21: 5 "Potential SPOF", 5 transit points, 4 cycle members, 3 cluster couplings, 3 fan-in hubs, 1 shared API | none: it exists |
| 3 | **exclude the two test types of Resource** | the four drop from 1,165 to 8 | nothing: no edge leads to a test | 2 fan-in hubs, 2 transit points | the option accepts a kind |
| 4 | the same, with the two tracking types | as 3 | nothing that serves | 8 shared Resources, 7 "Potential SPOF", and others | as 3 |
| 5 | the same, with `resource-type-1` | **every count is that of `with-unknown`, for all 3,970 targets left** | the 876 installations as targets | "Potential SPOF" 344 → 212, fan-out hubs 233 → 95 | as 3 |
| 6 | a reading of edges by role | as 5, and it alone can give the count **without** the unknown | nothing | 7 "Potential SPOF" with the unknown, 173 without | a table to configure, in every output and proposal |

An excluded type is crossed and never counted ([ADR 0010](../decisions/0010-excluded-types-pass-through.md)). That is what "does not carry" and "crossed without being counted" both need: nothing requires a test, so nothing is reached through it. So 5 gives the counts of the reading **with the unknown**, not those without: 13,059, never 10,741. Remedy 6 is rejected at that price: the second count is worth four questions, not a model of edges.
Remedy 3 alone takes the sum of the exposures from 25,991 to **21,363**, 18 percent; twelve installations stay in the first 50.

**Recommended: 3**, as an option: `--exclude-type` accepts `resource:TYPE` beside a component type. The default does not change, so no output and no stored proposal does either. An output states the exclusion, as now. An operator who uses it makes the status of older proposals say that the configuration changed, as with any exclusion.
Remedies 4 and 5 are then the operator's choice, with the same option. Until then, remedy 1 or 2.

## Answer

**The exposure halves. A third of the fall is the tests, all of it on the first four rows; most of the rest is a choice about installations.** The labels are nearly untouched by the first, and depend on the second. One option of the command line corrects the first, and lets the operator decide the second.

**Study 3 may rely on** the sets of `exposure.tsv`, under each reading. **It may not rely on** their size as an importance, nor on an entity that is not there: silence is not safety.

## Confidence

The computation was checked by the oracle, and by TARGET's own analysis for remedies 2 to 5; an exclusion of Resources is simulated by giving them to TARGET as components of an excluded type. The twelve installations leave by their role alone. This catalog only: another one may have no test in it.

## Effect on the design

One recommendation for the gate: `--exclude-type resource:TYPE`.
