---
title: "TARGET research brief: from dependencies to product impact"
description: "Source of intent for three linked studies on the real catalog: what a declared dependency means, what an outage would expose, and what that means for products and capabilities. No production change."
audience: contributors, maintainers
status: active
updated: 2027-01-01
---

# TARGET research brief: from dependencies to product impact

This brief is committed as `docs/explanation/brief-impact-research.md`. Read `CLAUDE.md`, [the build brief](brief.md), [the status](../reference/status.md), [Gate 5](reviews/gate-5.md) and this page at the start of every session.

It asks for research, not implementation, and for one answer:

> When something in the catalog becomes unavailable, what can TARGET honestly say about the products and business capabilities exposed, and what is the least it needs to say it better?

It was written against commit `d38a88e`, version 0.3.1. Where the repository differs from this page, the repository is right. Its process, conventions, agents and harness apply as they are. "TARGET needs nothing new" is an acceptable answer to any study.

## 1. One chain, three studies

The studies are linked on purpose. Each consumes what the one before it produced, and none invents its own model.

```mermaid
flowchart LR
  S1["Study 1<br/>What does a declared<br/>dependency mean?"] -->|reading table| S2["Study 2<br/>What would an outage<br/>expose?"]
  S2 -->|exposure sets| S3["Study 3<br/>Which products and<br/>capabilities?"]
  S3 -.->|a result that makes no sense| S1
  S2 -.->|a contradiction| S1
```

| From | To | The hand-over, a committed file |
|---|---|---|
| Study 1 | Study 2 | `roles.tsv`: each entity type and its role. `readings.tsv`: for each (source role, edge class, target role), whether an outage of the target **carries**, **does not carry**, or is **unknown**, with the reason and who can confirm it |
| Study 2 | Study 3 | `exposure.tsv`: for each scenario, what is removed and the set of entities exposed, under each reading |
| Study 3 | the gate | `impact.tsv`: the same scenarios by system, product and capability, with what could not be placed |

Rules of the chain:

1. **Nothing skips a link.** Study 2 assumes no semantics that `readings.tsv` does not hold. Study 3 runs no traversal: it groups the sets of Study 2.
2. **Corrections go upstream.** When Study 2 or 3 contradicts a reading, change the table of Study 1 and run everything again. Never patch a result downstream. Keep a short log of what changed and why.
3. **One command runs the chain**, from the fixture to `impact.tsv`. It lives in `spikes/impact-research/` and calls the released functions of TARGET, as `spikes/graph-research/` does.
4. **The chain has an oracle.** With every reading set to "carries", Study 2 must give TARGET's blast radius exactly, for every target. If it does not, stop.
5. **Unknown stays unknown.** Every exposure is given twice: with the unknown readings counted, and without. The gap between the two is a result, not a nuisance.

The order is 1, 2, 3, then one pass back through the chain before the synthesis.

## 2. Operator inputs

| Input | Value | Default when blank |
|---|---|---|
| Roles of the anonymized types (§4.1) | given in the session, **not committed** | every anonymized type is `unknown`, and Study 1 says what that costs |
| Which Domain type is the product and which the capability | given in the session, not committed | call them by their tokens |
| May a committed file pair a type token with a role | | yes for roles, never for original type names: the repository is public |
| Final gate | on | the next free gate number |

## 3. What is known

### 3.1 The model of this catalog

| Backstage | Means here |
|---|---|
| Domain | a product or a business capability, according to its type |
| System | an application system |
| Component | a technical component of an application |
| Resource | meant to be a technical capability of a platform. §3.3 shows that many are not |
| API | an interface, and a boundary between teams |

No new entity kind, no second catalog, no business model beside Backstage's.

**Membership is not propagation.** `partOf` says what something belongs to. A dependency says what it requires. A Resource can expose three domains and belong to none of them. Never derive one from the other.

### 3.2 What TARGET does already

Do not study these again, and do not propose them under another name.

- Five classes of edges, one canonical direction (`u → v`: *u* requires *v*), pairs merged ([Relation semantics](studies/relation-semantics.md)). Containment and ownership never create a path.
- Blast radius with its systems, domains and owners, exact, as an upper bound. A what-if on several entities and edges, with the impact by kind, system, domain and owner.
- Labels with evidence, and no severity: TARGET has no score ([ADR 0012](decisions/0012-ranking-without-score.md)). A *finding* is something the ingest noticed.
- Exclusion by type, for Components only. `library` by default.

Closed by [Gate 5](reviews/gate-5.md), unless this research brings a measurement against it: a concentration indicator, an availability figure, a stability score, sampling and incremental algorithms, and **anything that reads two paths as a fallback**. Declared dependencies are conjunctive (build brief §3.3), so this research searches for no disjoint path and no "alternative route".

### 3.3 The real catalog

Computed on 2027-01-01 from `fixtures/backstage/real-catalog`, with networkx and outside TARGET. `library` components are kept and labels approximated. **Recompute with TARGET before citing.**

| Measure | Value |
|---|---|
| Nodes and edges of the dependency projection | 6,271 and 5,831 |
| Resources that are never required and require something | 1,411 of 4,121 |
| Resources with no dependency edge at all | 1,336 |
| Edges from a Resource **to a Component** | 1,160, all toward `component-type-6`, from `resource-type-2` (672), `resource-type-5` (485) and `resource-type-20` (3) |
| First targets of the default ranking | one `library`, then **four `component-type-6`, each with a blast radius of 1,165, of which 1,160 are those same Resources** |
| The next target after them | 179 |
| Resources exposing two domains or more | **8** through direct dependents, **188** through all of them, 49 when APIs are left out |
| Of those 188 | 111 are `resource-type-1` |
| APIs with several declared providers | 9. For 7 of them, all providers require a common Resource |
| Nodes with no system | 1,320, of which 449 have a dependency |
| Nodes with no domain, those included | 1,506 |
| Domains | 28 of `domain-type-1`, each inside one of the 10 of `domain-type-2`. Every system that declares a domain declares one of `domain-type-1` |
| Systems without a domain | 18 of 106 |
| Share of the three largest domains | 47 percent of the nodes that have one |
| Dependencies between domains | 82 ordered pairs; 9 domains require each other, directly or not |

Two things follow, and the chain starts from them.

- **The top of the list may not be about outages at all.** If what depends on those four tools are not running things, their blast radius counts something other than impact. Gate 5 did not see it. It is the first question of Study 1.
- **The two kinds of Domain are two levels, not two populations.** TARGET reads the domain a system declares, so it never reports the upper one.

The fixture is one snapshot, declared, anonymized and reduced. It keeps no annotation, no label and no description, so it cannot say whether the live catalog holds more: that is a question for the operator. It proves nothing about how anything fails.

## 4. Study 1: what a declared dependency means

**Question.** Which declared dependencies would carry an outage, as far as the catalog can tell, and what is the least information that would settle the others?

Result of the study: `roles.tsv` and `readings.tsv`.

### 4.1 Start with the ends of an edge, not with the edge

The type of an entity is already in the catalog. Give each type a role:

| Role | An entity of this role |
|---|---|
| `runtime` | runs or serves while users are served: its absence can be an outage |
| `deployment` | describes or installs something that runs |
| `verification` | tests something |
| `tracking` | records work |
| `build` | is used to build |
| `unknown` | cannot be placed |

The roles are a tool of this study, to challenge and to reduce. They come from the operator for anonymized types. **Never guess one from a name, a degree or a position in the graph.**

Then read each family of edges, by class and by the roles of both ends. For each: how many edges, what the declaration literally says, and whether an outage of the required end carries to the other.

Settle in particular:

1. the 1,160 edges from a Resource to a Component;
2. the edges to and from `resource-type-1`, which stands between Components and other Resources: does an outage pass **through** it, or does it only record a link that the analysis should step over, as [ADR 0010](decisions/0010-excluded-types-pass-through.md) does for libraries?
3. an API and its provider, several providers included;
4. a component that is a part of another: containment today, never a path. Is that right when the parent stops?

### 4.2 Then the properties of the edge

Candidates: interaction (calls, reads, writes, publishes, consumes), hard or soft, synchronous or asynchronous, required, propagates, timeout, protocol, encryption, authentication, origin of the evidence.

Do not rank them by argument. **Measure what each could change**: take the edges it applies to, set it to one extreme and then to the other, run Study 2's computation, and count the exposures that move on the real catalog. A property that moves nothing is rejected whatever its elegance.

For those that move something: is it in the catalog already, who knows it, for how many edges would somebody have to say it, and what does a wrong value cost? Security properties (encryption, authentication) answer another question than this one: say so and leave them.

None is inferred from topology, lifecycle or ownership.

### 4.3 The answer

The smallest set of facts that changes what TARGET says on this catalog, in this order of preference: a fact already in the catalog; a setting of TARGET; a declaration asked of teams.

## 5. Study 2: what an outage would expose

**Question.** With the readings of Study 1, how far does the exposure move from today's blast radius, and where does it matter?

Result: `exposure.tsv`.

Three words, never exchanged: **reachable** is a fact about the graph; **exposed** is an inference, under a stated reading; **failed** is an observation, and nothing here makes one.

### 5.1 Scenarios

| | Scenario | What to compute |
|---|---|---|
| A | one Resource unavailable | every Resource that something requires |
| B | one Component unavailable | every Component that something requires |
| C | one API unavailable, then one of its providers | the 9 with several providers one by one. What they share is a fact; that one replaces another is not in the catalog |
| D | several Resources at once | only groups the catalog **declares**: one system, one owner, one type. Name any other group hypothetical, or leave it out |
| E | something slow, not absent | **no computation.** One paragraph: what would have to be known |

For each scenario, under the three readings (all edges as today, without the unknown ones, carrying ones only): the exposed set, its size by kind and role, its systems. Keep the removed entity apart from what it exposes.

### 5.2 What to look at

- **The ranking.** Put today's first 50 targets beside the first 50 under each reading. Which leave, which enter, and why? Do the labels change, or only the order?
- **Shared Resources.** Separate a Resource **required directly** by several systems (few) from one that is exposed **through an API** (most). The first is shared infrastructure. The second is a private dependency of a provider others rely on. Do they call for the same action?
- **Where the unknown weighs.** The scenarios whose exposure depends most on an unknown reading are the declarations worth asking a team for, and the only ones.

Betweenness, articulation points, bridges, degree and blast radius stay what they are. None is called a single point of failure.

### 5.3 The remedy

If a family of edges distorts today's output, compare the remedies by cost, cheapest first: `--platform-entity` on the few entities concerned, which exists; an exclusion by type for Resources, as Components have; a reading of edges by role. For each: the targets it corrects on this catalog, what it hides by mistake, and its effect on labels, ranks, stored proposals and determinism.

## 6. Study 3: which products and capabilities

**Question.** How can the exposure of Study 2 be told in products and capabilities, without mistaking membership for dependency, and without a number that looks like importance?

Result: `impact.tsv`.

### 6.1 Placing an entity

- An entity belongs to a system, the system to a domain, that domain perhaps to another. Follow declarations only.
- Report both levels, and never add one to the other.
- 174 Resources also declare a domain of their own, which Backstage turns into no relation. Check whether it ever says more than their system does. If not, say so and stop there.
- What cannot be placed is **counted in every result**: no system, or a system without a domain. An impact that leaves out a quarter of the nodes in silence is wrong.

### 6.2 Counting

- An entity exposed by several paths counts once.
- A removed entity is not part of its own impact, and its own product is shown apart from the products it exposes.
- A share has a denominator that is stated, and a caution: the largest domain holds 900 nodes and others a handful. "60 percent of a domain" means nothing where a domain declares two components.
- A domain that looks unexposed may only be one that declares little. Put its coverage beside it.

### 6.3 Candidates

Take these first, each against what TARGET already gives (`by_domain` of a what-if, the domains of a dossier, the overview):

1. products and capabilities exposed by one scenario, each with its exposed systems;
2. the upper level, which nothing reports today;
3. Resources required directly by several products;
4. which product requires which, and the group of domains that require each other.

Add a candidate only if it answers a question someone would ask, in one sentence, that none of these answers. Reject what repackages a count that exists.

### 6.4 What it must not become

An exposure is not an importance. A product with more exposed components is not more important, more at risk or more expensive to lose. There is no revenue, customer, recovery objective or service level in the catalog, and none is invented: no score, no weight, no criticality. List what would have to come from elsewhere, and from whom.

## 7. Evidence

Levels and kinds as in [the graph research brief](brief-graph-research.md) §3. On this catalog, a count is E4 and **declared**. An exposure is E4 for its computation and E3 for what it says about an outage: write both.

Every number in a page comes from a raw output committed beside it, with its command and commit. Same input, same bytes: sorted rows, no dependence on a map's order.

Say of each conclusion whether it holds for this catalog or for any. Nothing is extrapolated to another size or another organization.

## 8. Predictions

Written before the work, to mark right or wrong. They carry no authority.

1. The roles of the two ends of an edge change today's output more than any property of the edge.
2. They change the first rows of the ranking and almost none of the labels.
3. No property of §4.2 can be filled from what the catalog holds today.
4. Most exposure across products goes through APIs, not through shared infrastructure.
5. Study 3 ends with reporting the upper level and what could not be placed, and with no new indicator.
6. The remedy worth building first fits in one option of the command line.

## 9. Scope

Nothing changes in production code, algorithms, public APIs, snapshots, dependencies, the plugins or the deployment. No OpenSpec change and no implementation bead for an idea that has not passed the gate. A defect is recorded with a case that reproduces it, and not fixed.

Do not propose: a kind of entity, an ontology of dependencies, a catalog beside Backstage, a score, a chaos engine, runtime state in a snapshot, or a semantic deduced from the shape of the graph. No synthetic catalog supports a conclusion; a small hand-made one may illustrate a reading.

Nothing committed names an original type, an entity of the live catalog, or what a token stood for.

## 10. Deliverables

Studies as the repository writes them ([Write a study](../how-to/write-a-study.md)): two pages each, raw outputs beside the page. The repository has no `docs/research/` and gets none. The inventory of the fixture is not a study: it is the first raw output, and §3.3 corrected.

| | Page | Hands over |
|---|---|---|
| 1 | `studies/what-a-dependency-means.md` | `roles.tsv`, `readings.tsv` |
| 2 | `studies/what-an-outage-exposes.md` | `exposure.tsv` |
| 3 | `studies/products-and-capabilities.md` | `impact.tsv` |

**Phases**

- **0. Baseline.** Check §3 with TARGET and correct it. Build the chain with every reading at "carries", and pass the oracle of §1.
- **1, 2, 3.** The studies, in order. At the end of each, one line: what the next may rely on, and what it may not.
- **4. Back through the chain.** With the results of Study 3 in hand, read the table of Study 1 again. Correct, run, compare.
- **5. Independent review**, by an agent with a fresh context, that also follows one number from `impact.tsv` back to the fixture.
- **6. The gate.**

**The gate** is the synthesis, in `docs/explanation/reviews/`, as build brief §12.2 describes:

- the answer to the question at the top of this page, in five sentences at most;
- one scenario told from end to end: what is removed, what is exposed, under which readings, which products and capabilities, what could not be placed;
- for each conclusion, the links of the chain it rests on, and which would fall if a reading were wrong;
- recommendations P0 to P3, each with the question it answers, its measured effect on this catalog, its cost, its effect on determinism and stored proposals, its risk of a false conclusion, and a criterion to accept it. P0 is for what makes today's output misleading, with E4 evidence;
- what TARGET should not build, and why;
- what the operator must supply;
- the predictions, marked.

Stop there.

**Done when** the oracle passes; one command gives the three hand-overs again, byte for byte; every exposure is given with and without the unknown; every impact says what it could not place; no result of Study 3 uses a semantic absent from Study 1; no file changed outside `docs/`, `spikes/` and what the documentation check requires.
