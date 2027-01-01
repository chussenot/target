---
title: "What a dependency means"
description: "Study 1 of the impact research brief: which declared dependencies would carry an outage, read from the roles of their two ends, and the least information that would settle the others."
audience: contributors
status: complete
updated: 2027-01-01
---

# What a dependency means

## Question

Which declared dependencies would carry an outage, as far as the catalog can tell, and what is the least information that would settle the others
([research brief](../brief-impact-research.md) §4)?

## Method

`spikes/impact-research/run.sh chain` on `fixtures/backstage/real-catalog`, TARGET 0.3.1 at commit `d38a88e`, default configuration. `run.sh check` does it again and compares
byte for byte. The roles come from the operator, by type. The types the operator marked as a guess are kept **unknown**, and their effect is measured apart.

An edge is read by the roles of its two ends and its class. To weigh an unknown reading or a property, its edges are closed, then opened, and the exposures that differ are counted, over the
**950 scenarios** where one required entity that serves, or may, is removed. An exposure is one entity exposed by one scenario.

Counts are E4, declared. What a reading says of an outage is E3: an argument, which no outage has tested.

## Evidence

**The oracle passes**: with every edge open, the traversal gives TARGET's blast radius (an upper bound), id for id, on its 6,183 targets ([`oracle.txt`](what-a-dependency-means/oracle.txt)).

**The brief's §3.3, computed again** ([`inventory.txt`](what-a-dependency-means/inventory.txt)). Every figure holds but four, which are differences of definition:

| Brief | TARGET | Why |
|---|---|---|
| 5,831 edges | 5,830 | an API consumed by its only provider is left out ([ADR 0014](../decisions/0014-self-consumption-and-cycles.md)) |
| 1,320 nodes with no system, 449 with a dependency | 1,261 and 401 | 59 more declare a system the catalog does not hold, 48 with a dependency |
| 82 pairs of domains | 46 by one edge, 82 through any number | the 82 are exposures, not dependencies |
| 179 after the four tools | 176 by default | `library` is counted in the first |

**The table** ([`roles.tsv`](what-a-dependency-means/roles.tsv), [`readings.tsv`](what-a-dependency-means/readings.tsv)): 24 families.

| Reading | Edges | Families |
|---|---|---|
| carries | 1,523 | both ends serve; or an end is a library, as [ADR 0010](../decisions/0010-excluded-types-pass-through.md) decided |
| does not carry | 1,286 | the source is a test (1,157), or an end records work (129) |
| unknown | 3,021 | an end installs something (2,415), or an end has no known role (606) |

Three roles are enough to read an edge: what serves, what does not, unknown. `deployment` stays apart because it is the one that is **crossed without being counted**.

**The four questions of the brief**

1. **Of the 1,160 edges from a Resource to a Component, 1,157 do not carry**: the source is a test, whatever the tool it requires is. They make 4,628 exposures in TARGET today, on 4 targets. The last 3 come from a type whose role is a guess, and stay unknown.
2. **`resource-type-1` is an installation, and the declarations about it point both ways.** 575 edges say that it requires a serving Resource, 271 that a serving Resource requires it. The first kind may lead a component to what it uses, so the analysis must keep
   crossing it; it must not count it, nor rank it. The second kind hides something: 99 databases require an installation and **nothing requires them**, and 97 of these sit beside components that require the same installation (334 pairs). TARGET gives
   them a blast radius (an upper bound over declared dependencies) of 0 ([`direction.txt`](what-a-dependency-means/direction.txt)).
3. **An API falls with its provider.** With several providers, nothing in the catalog says that one is enough or that all are needed: the reading stays "carries", the upper bound. It concerns 9 APIs, 51 edges and 1,160 exposures. All providers require a common Resource for
   7 of the 9, but that Resource serves for 3 only; for the other 4 it is an installation ([`apis.txt`](what-a-dependency-means/apis.txt)).
4. **A part does not fall with its parent, as far as the catalog says.** 239 components are parts of 29 parents; one pair also declares a dependency. Reading it as a path would add 241 exposures to 26 parents, from membership alone. Containment stays what it is; a part that stops
   with its parent can declare that it depends on it ([`containment.txt`](what-a-dependency-means/containment.txt)).

**Who can settle the unknown** ([`weights.txt`](what-a-dependency-means/weights.txt)). 2,318 of 13,059 exposures rest on an unknown reading.

| Question | To whom | Edges | Exposures that move | Scenarios whose domains move |
|---|---|---|---|---|
| the role of the unplaced types | the operator | 606 | 1,675 | 127 |
| of which `resource-type-8` | | 351 | 999 | 72 |
| `resource-type-11` | | 25 | 673 | 25 |
| `component-type-7` | | 105 | 462 | 43 |
| does a component use, while it runs, what its installation requires? | the team that owns the deployment tool | 2,415 | 935 | 23 |

The rows overlap. **Four answers settle most of it**: if these three types serve, and the installation question is answered either way, 214 exposures rest on an unknown instead of 2,318. Confirming the operator's guesses alone takes the exposures that rest on an unknown from 2,318 to 1,197. **Without any role from the operator** they would be 22,233 of 25,991, and nothing could be read as not carrying
([`roles-compared.txt`](what-a-dependency-means/roles-compared.txt)).

**The properties of an edge**, on the edges that carry:

| Property | Edges | Exposures that move | In the catalog? |
|---|---|---|---|
| hard or soft, required, propagates: one fact under three names | 1,523 | **10,627** | no |
| synchronous or not | 97 on an API typed `asyncapi` | 2,759 | **the type says the style**, not whether the consumer can go on |
| interaction, on a Resource: reads, writes, publishes | 575 | 854 | no |
| origin: declared by the required side | 612 | 9,326 | **yes**, TARGET keeps it. It says who wrote the relation, not whether it is true |
| timeout | – | not measured | no. It answers "slow", not "absent" |
| protocol | – | not measured | partly, by the type of an API. It says no more than the style, by argument |
| encryption, authentication | – | not measured | another question, left |

## Answer

**The roles of the two ends settle 2,809 of 5,830 edges, and no property of an edge is needed for that.** The smallest set of facts, in order:

1. **In the catalog already**: the type of both ends.
2. **A setting**: which types only test, record or install. Five types of Resource today.
3. **Asked of people**: the role of three types; one answer about the deployment tool. That is four answers, for most of what is unknown.

Whether a dependency is hard or soft could change more than everything else together, and would take 1,523 statements from the teams. It is not worth asking for everywhere. It is a question to ask about one edge, when one scenario matters.

**Study 2 may rely on** the three readings, and on roles to say what is counted. **It may not rely on** the direction of an edge that touches an installation, or on a blast radius (an upper bound) of 0: 1,195 of the 1,709 Resources that serve are required by nothing.

## Corrections to the table

| When | What changed | Why | Effect |
|---|---|---|---|
| after Study 2 | 28 edges to or from a library: unknown → carries | the exposure without the unknown fell below what ADR 0010 accepts: a library is code inside its consumer | without the unknown, 10,481 → 10,741 exposures. With it, none ([`before-correction.txt`](what-a-dependency-means/before-correction.txt)) |
| after Study 3 | nothing | two readings were challenged and kept: several providers, and `asyncapi`. In both the catalog does not say that the consumer goes on | – |

## Confidence

The readings that do not carry hold for any catalog where a type only tests or records. The counts hold for this one. The roles are the operator's, "proposed, to confirm", but for APIs: two of their types are
anonymized, 17 entities, and were read as serving from their kind. If `resource-type-2` and `resource-type-5` ran in production, the 1,157 edges
would become unknown and today's ranking would stand. Types are as coarse as people made them: one may hold several roles.

## Effect on the design

None alone: see [study 2](what-an-outage-exposes.md).
