---
title: Gate 6
description: The gate of the impact research brief, the answer, one scenario from end to end, a ranked list of what is worth building, what TARGET should not build, the predictions marked, and what the operator must supply.
audience: maintainers
status: active
updated: 2027-01-01
---

# Gate 6

The gate of the [impact research brief](../brief-impact-research.md), after its phases 0 to 5. No production change was made.

## 1. The answer

TARGET can name the products and capabilities that **declare a requirement, near or far, on what becomes unavailable**, as an upper bound over what is declared, and must say how much it could not place. It can do so honestly once it stops counting what does not serve: tests are 18 percent of the
exposures it counts today and make the first four rows of its list, and installations, which the operator may choose to leave out, are 31 percent. The catalog holds the type of each entity and the operator its role; together they settle that. To say it better it needs an exclusion by type for Resources, the count of
dependents with no domain, and the upper level of domains: no new entity, property or indicator. It cannot say that a product would fail, nor that one with no exposure is safe: 1,195 of the 1,709 Resources that serve are required by nothing in the catalog.

## 2. Decisions for the operator, ranked

| # | Decision | Recommendation |
|---|---|---|
| 1 | Confirm the roles of the two test types, `resource-type-2` and `resource-type-5` | **Confirm first.** R1 rests on them alone |
| 2 | Build R1, the exclusion by type for Resources | **Yes**, after 1. Today: `--exclude-type library,component-type-6`, which also hides 24 tools and takes 21 labels, or hide the four as platform entities |
| 3 | Build R2, the count of dependents with no domain | **Yes.** It is a defect against the specification, and depends on no role |
| 4 | Confirm the guessed roles, and place `resource-type-8`, `resource-type-11` and `component-type-7` | **Yes.** Three answers weigh more than any list of questions to teams |
| 5 | Ask the team that owns the deployment tool whether a component uses, while it runs, what its installation requires | **Yes.** One answer, 2,415 edges |
| 6 | Build R3, the upper level | **After R2**, if somebody reads impacts by capability |

## 3. One scenario, from end to end

`resource-1250`, of `resource-type-3`, a role the operator gives as serving, becomes unavailable. It is the first target of today's list after the four tools. Its own lower domain is `domain-0037`, inside the upper domain `domain-0027`.

| | Today | With the unknown | Without |
|---|---|---|---|
| exposed (an upper bound) | 176 | 173: three installations are crossed, not counted | 166 |
| of which through no API | – | 11 | 4 |
| systems | 26 | 26 | 26 |
| other lower domains | 12 | 12 | 12 |
| other upper domains | 6, not reported | 6 | 6 |
| no system; a system with no domain | 9; 7, **not reported** | 9; 7 | 9; 7 |

One service requires it directly. Without APIs the exposure stays in two domains; through them it reaches thirteen. One chain, each requiring the next:

`component-0094` (`domain-0035`) → `component-0786` → `component-1425` → `api-0024` → `component-1233` → `resource-1250`

Said honestly: *the declared dependencies of 12 other lower domains, in 6 other upper ones, lead to this Resource. 16 more entities are exposed and belong to no known domain. Whether any of them would stop is not in the catalog.*

The unknown readings change the count by 7 and no domain. The result stands on the edges that carry ([`exposure.tsv`](../studies/what-an-outage-exposes/exposure.tsv), [`impact.tsv`](../studies/products-and-capabilities/impact.tsv), [the chains](../studies/products-and-capabilities/scenario-resource-1250.txt)).

## 4. What each conclusion rests on

| Conclusion | Level, kind | Links of the chain | Falls if |
|---|---|---|---|
| The first four rows are not about outages | E4 declared for the count; E3 for the meaning | the role of two types → "a test does not carry" | these tests serve somebody, or block something that does. Two of the four tools have tests; the others share the count by a declared cycle, whose edges are read as unknown |
| Half of today's exposures have an end that does not serve | E4; E3 | roles → what is counted | `resource-type-1` is not an installation: it is 8,132 of the 12,932 left out. Its edges are **unknown**; leaving it out of the count is a choice of study 1 |
| An exclusion by type gives the counts of a reading by role, with the unknown counted | E4 | the oracle; excluded types are crossed | a type holds entities of two roles |
| 2,318 exposures rest on an unknown, and four answers settle most | E4 | the unknown readings, closed then opened; 214 are left after the four answers | the three types do not serve: the total changes, not the number of questions |
| Exposure crosses domains through APIs: 70 Resources of 77 | E4; E3 | "an API falls with its provider", and "a consumer requires it" | consumers go on without the interface: 8,309 exposures rest on it |
| One exposure in seven has no domain, and TARGET does not say it | E4 | membership only | – no reading is used |
| Nine domains that require each other are seven and two | E4; E3 | "a test does not carry" | as the first |

Hard or soft is the assumption under all of it: if no edge that carries did, 10,627 exposures of 13,059 would go.

## 5. Ranked list

| | Item and question | Measured effect here | Cost | Determinism, stored proposals | Risk of a false conclusion | Accepted when |
|---|---|---|---|---|---|---|
| **P0, R1** | `--exclude-type` accepts `resource:TYPE`. *What should I look at first?* | the four first targets go from 1,165 to 8; 4 of the 50 first change; 4 labels are lost; no target that something requires is hidden. **The sum of the exposures falls by 18 percent**, 25,991 → 21,363, and twelve installations stay in the first 50. Excluded too, with the trackers: 16 of 50, half of the sum, and "Potential SPOF" 344 → 212 | small in the analysis, wide in the words: the mask, the counts of excluded entities and the coverage report read Components only; "component types" is in the title of four documents, the status of a proposal, the banner of the plugin, the OpenAPI and proposal schemas, the page of the tools for agents. To settle: a component type may already be spelled `resource:x`. The [build brief](../brief.md) §3.2 asks for "kinds and types" already | the default is unchanged, so are ids, digests and outputs. Used, `proposal status` says that the configuration changed, as today | a type excluded by mistake is crossed, not cut: what is behind it is still counted. Its own rows vanish: a serving type excluded by mistake is no longer a target, and only the line of exclusions says so | on `real-catalog`, excluding the two types gives the figures of remedy 3; without the option every output is today's, byte for byte |
| **P1, R2** | a what-if and a dossier count the dependents with no domain, as the specification asks and the overview does. *Is that all?* | 487 of 1,727 targets have some, 283 have only those | the analysis has the count and drops it. A field beside `undeclaredSystem`, a line in two documents, two panels of the plugin, both generated clients, recorded test data | deterministic. Proposals do not hold it. A strict reader of an older version refuses the new field | none found: it removes one | on `resource-1250`, the counts by domain and the new one add up to 176 |
| **P2, R3** | the upper domain of each domain exposed. *Which capabilities?* | 13 domains read as 7; 157 of 167 scenarios that leave their domain leave the upper one too | a second count, for a catalog that nests its domains; two levels never added | as R2 | read as a second population, if added to the first | both levels on `resource-1250`, each with its unplaced |
| **P2, R4** | two sentences in [How to read what TARGET says](../reading-the-output.md). *Is zero safe?* | 1,195 of 1,709 Resources that serve have a blast radius (an upper bound) of 0, and 97 databases sit beside components that share their installation | two sentences | none | none | they cite study 1 |
| **P3, R5** | nothing in TARGET: decisions 4 and 5 | up to 1,675 and 935 exposures settled | a message to each | none | a role given wrongly | `roles.tsv` has no guess left |

R1 is P0 because the output misleads at its first row, and the count is E4. That it misleads is E3, resting on decision 1.

## 6. What TARGET should not build

- **A reading of edges by role.** With the unknown counted, exclusions give the same counts. Only a reading by role gives them without, and four answers make that second count nearly useless: 214 exposures of difference.
- **Properties on edges.** Hard or soft could move the most, and would take 1,523 statements. Nobody has them today.
- **A default that excludes test types.** Types are free text: TARGET would have to guess a role from a name.
- **Containment as a path.** 241 exposures from membership alone.
- **A count, share or rank of products exposed, or an importance.** A service deep in the graph names 13 domains, and the largest domain holds 900 entities, the smallest 2.
- **An edge from a database to the components that share its installation.** It would be deduced from the shape of the graph. The finding goes to the teams.
- **A simulation of slowness.** None of what it needs is in the catalog.

## 7. What the operator must supply

1. The roles marked as guesses, and the three types of decision 4.
2. The answer of the team that owns the deployment tool.
3. Whether the live catalog holds more than the fixture: an annotation, a label or a description that says what a dependency is. The fixture keeps none, so this research cannot tell.
4. Which entities serve a user directly, if impacts on products are ever to mean more than a name.

## 8. The predictions

| # | Marked | Why |
|---|---|---|
| 1 | partly | roles change today's output: 25,991 exposures to 13,059. But hard or soft, if it were known, could still move 10,627 of what is left |
| 2 | partly | right when tests and trackers are left out: 4 of 50 rows, and 7 "Potential SPOF" of 344. Wrong when installations are excluded too: 132 |
| 3 | wrong for two | the origin of a relation is kept already, and the type of an API says `asyncapi` for 97 edges. Neither says whether an outage carries |
| 4 | right | 70 Resources of 77 expose two domains only through an API |
| 5 | right | the upper level and the unplaced |
| 6 | right | `--exclude-type resource:TYPE` |

They were written by the author of the brief after computing §3.3, which touches 1, 2 and 4.

## 9. Departures from the brief

- Four readings instead of three: "without the unknown" and "carrying only" differ in theory. They never do for what serves.
- `exposure.tsv` and `impact.tsv` hold what TARGET counts today beside what serves. The second is a choice of study 1, written in `roles.tsv`.
- Two anonymized types of API, 17 entities, were read as serving from their kind. The operator gave no role for them.
- `impact.tsv` comes from no traversal, as asked. Two side outputs of study 3 do open edges, with the readings of study 1.
- Timeout and protocol were set aside by argument, not measured.
- Studies 1 and 2 are longer than two pages.
- Files outside `docs/` and `spikes/`: `mkdocs.yml`, without which the documentation check fails, and the export of the beads.

## 10. Open risks

[R72 and R73](../risks.md): the first rows of the ranking, and the dependents with no domain. Both stay open until R1 and R2 are decided. R1 brings one of its own: a type that serves, excluded by mistake, disappears from the list.

## 11. Independent review

An agent with a fresh context read the brief, the studies, the raw outputs, the code and this page, and edited nothing. With its own program it found every row of `impact.tsv` it compared, 6,908, equal, and followed `resource-1055` by hand from its 24 exposed entities to the fixture.
It gave no blocker in the computation, 8 major and 12 minor findings. All were accepted. **It has not seen the resolutions.**

| Finding | Resolution |
|---|---|
| a comment of the code hinted at what a token stood for | removed, and the commit rewritten before any push |
| "the exposure halves, mostly at the first rows" is false | corrected: the tests are a third of the fall |
| the answer said "half" where R1 removes 18 percent | both figures given, here and in study 2 |
| 4,800 exposures on 23 targets were given to the wrong edges | corrected: 4,628 on 4 |
| the four first rows are one declared cycle, and no page said it | added to study 2 and to §4 |
| "a reading by role buys nothing" holds only with the unknown counted | the price is stated, the rejection kept |
| the cost of R1 and R2 left out the coverage, the documents, the plugins and the schemas | rewritten. R2 is a defect against the specification |
| minor: roles of two API types, chains that were not the shortest, systems the catalog does not hold, "a sixth", the labels of remedy 2, a claim with no output, "upper bound", this risk section, properties not measured, and others | corrected, or declared in §9 |

Not checked by the reviewer: the scenarios of group D beyond their sums, the weights of the properties, the labels of remedies 4 and 5, and whether the roles are the operator's words.
