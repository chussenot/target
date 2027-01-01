---
title: "Products and capabilities"
description: "Study 3 of the impact research brief: how an exposure can be told in the two levels of domains, what cannot be placed, and why no new indicator is needed."
audience: contributors
status: complete
updated: 2027-01-01
---

# Products and capabilities

## Question

How can the exposure of [study 2](what-an-outage-exposes.md) be told in products and capabilities, without mistaking membership for dependency, and without a number that looks like importance
([research brief](../brief-impact-research.md) §6)?

## Method

[`impact.tsv`](products-and-capabilities/impact.tsv) groups the lines of `exposure.tsv` by declared membership: entity → system → domain → the domain that one is a part of. It opens no edge of the graph. Two side outputs do, [`products.txt`](products-and-capabilities/products.txt) and [the chains of one scenario](products-and-capabilities/scenario-resource-1250.txt), with the readings of study 1. Only what serves, or may, is counted; `today` counts everything, as TARGET does. Same
command, fixture and commit as [study 1](what-a-dependency-means.md). Counts over the file: [`levels.txt`](products-and-capabilities/levels.txt).

The two levels are called by their tokens: the **lower** one is `domain-type-1` (28 domains), the **upper** one `domain-type-2` (10). They are never added.

Memberships and counts are E4, declared. That a domain would suffer is E3. Every exposure is an upper bound over declared dependencies.

## Evidence

**Most scenarios expose no other domain.** Of 950 scenarios that remove one entity that serves, or may, 167 expose a domain other than its own (for 16 of them the removed entity has none), and 129 do without the unknown. Of the 167, 157 expose another upper domain: what leaves a lower domain nearly always leaves
its upper one too. The number of other domains has two humps: 99 scenarios expose one or two, 50 expose eight or more.

**One exposure in seven cannot be placed.** Of 13,059, 379 are of an entity with no system, and 1,552 of one whose system has no domain; for 32 of these, the catalog does not hold the system at all. 262 of the 950 scenarios expose something unplaced, and for 159 **nothing** exposed can be placed.

**TARGET leaves them out in silence.** A what-if and a dossier count the dependents by domain and say how many declare no system and no owner, but not how many have no domain. The specification asks that they be [grouped apart](https://github.com/chussenot/target/blob/main/openspec/specs/graph-analytics/spec.md), domains included, and
the overview does so: it is a defect, recorded and not fixed. Of 1,727 targets that something requires, 487 have dependents missing from the
counts by domain, and 283 have all of them missing. To reproduce it, on a snapshot of the fixture:

```sh
target whatif --remove resource:default/resource-1250 --format json |
  jq '.data.impact | {count, placed: ([.byDomain[]] | add), undeclaredSystem}'
# {"count": 176, "placed": 160, "undeclaredSystem": 9}
```

The 7 others have a system without a domain. Output: [`whatif-resource-1250.json`](products-and-capabilities/whatif-resource-1250.json).

**The domain a Resource declares for itself says nothing more.** Of 174, 171 repeat the domain of their system and 3 fill a gap. None contradicts it. Stop there ([`own-domain.txt`](products-and-capabilities/own-domain.txt)).

**A domain that is never exposed from outside may only be one that declares little** ([`products.txt`](products-and-capabilities/products.txt), part 3). Ten of the 24 lower domains that hold an entity are never exposed from outside. In one of them 44 of 466 entities have a dependency, and in another 0 of 2.
In others nearly all do: 38 of 43, 21 of 24. Four lower domains hold nothing.

### The candidates

| | Candidate | What TARGET gives today | Measured | Verdict |
|---|---|---|---|---|
| 1 | domains exposed by one scenario, with their systems | `byDomain` and `bySystem` of a what-if, the breakdown of a dossier | right, but for the unplaced | **keep what exists, and count the unplaced** |
| 2 | the upper level | nothing; the snapshot holds the relation | 13 lower domains become 7 upper ones for the widest scenarios; 157 of 167 scenarios cross it | **worth a line, where the lower level is shown** |
| 3 | Resources required directly from several domains | the dossier lists direct dependents; "Shared resource" counts systems | 8, of which 2 serve: [`products.txt`](products-and-capabilities/products.txt), part 1 | rejected: a list of two |
| 4 | which domain requires which | the overview, by domain | 46 ordered pairs, **39 without the edges that do not carry** | rejected: it exists. It is distorted by the tests, and the remedy of study 2 corrects it |
| 4b | the domains that require each other | nothing | one group of nine and one of two today. Without the tests the nine become **seven and two** | rejected: a group of seven names no action, and 9 of the 39 pairs rest on one edge |
| 5 | a share of each domain | nothing | the largest holds 900 entities, the smallest 2 | rejected: a share of 2 means nothing |

No other candidate was found that answers a question in one sentence and is not one of these.

## Answer

**By naming the domains at both levels, and by saying how much could not be placed.** TARGET has the first half already. Two things are missing: the count of dependents with no domain, which is an omission, and the upper level, which is a convenience. Neither is an indicator, and none is needed.

**What this must not become.** The widest scenarios name 13 domains because a service deep in the graph is behind many APIs, not because they matter more. To speak of importance, these would have to come from elsewhere:

| Fact | From whom |
|---|---|
| which entity serves a user directly | the owner of each product |
| revenue, customers or contracts touched | product and finance |
| how long an absence is acceptable | the business, with each owner |
| what still works without a dependency | the provider and the consumer, edge by edge |
| what happened in past outages | the incident process |

**The next step may rely on** the names of the domains and on the unplaced counts. **It may not rely on** the number of entities exposed in a domain as a measure of harm.

## Confidence

The levels, and the absence of contradiction, hold for this catalog: another one may nest domains further, or not at all. Two ways of saying the same thing agree: for `resource-1250` the counts by domain of `impact.tsv` under `today` are those of TARGET's what-if. Whether the unplaced
entities belong to a product is not in the catalog.

## Effect on the design

Two recommendations for the gate: count the dependents with no domain; name the upper domain.
