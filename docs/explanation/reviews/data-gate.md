---
title: Data gate
description: The first run of TARGET on a real catalog, the counts of its coverage report and of its labels, the decision of the operator to continue, and what the run did not check.
audience: maintainers
status: approved
updated: 2026-12-30
---

# Data gate

**Outcome (2026-12-30): continue.** The operator ran `target ingest` on the catalog of a real
Backstage instance with a read-only token, and decided that the catalog supports the analysis.
The default thresholds stay as they are. This closes bead `tgt-1.12` and task 1.12
([Take the data gate](../../how-to/take-the-data-gate.md)).

The organisation is not named and no entity is listed: the report holds names and owners, and
this page is public. The counts below are those of `target coverage` and `target targets` on
the snapshot of that run, made by tool version 0.1.0.

## What was run

| Command | Result |
|---|---|
| `target ingest --catalog-url …` | one snapshot, over HTTPS, no change of the catalog seen during the ingest |
| `target ingest --from-file …` | the fixture directories of this repository |
| `target coverage` | the counts of the next section |
| `target targets` | the label counts below |

## What the catalog declares

10,807 entities, 6,534 of them in the snapshot: the kinds `repository`, `location`,
`airesource` and `template` are counted and not ingested, and 13 of 1,104 users are owners.

| Measure | Count |
|---|---:|
| Components in scope (88 `library` components excluded) | 1,827 |
| Components with at least one outgoing dependency edge | 1,042 (57.0%) |
| Components with at least one incoming dependency edge | 251 (13.7%) |
| Components with no dependency edge | 753 |
| Resources | 4,126 |
| Resources with no dependency edge | 1,336 |
| Resources nobody depends on | 2,749 |
| APIs | 240 |
| APIs declared with no provider, with no consumer, with several providers | 9, 136, 9 |
| API definitions parsed | 214 of 240 |
| Stored `dependsOn` edges, technical and infrastructure | 1,581 and 3,731 |
| Relation types of class unknown | 2 (`reportsTo` and `hasReport`, 4 edges each) |

## Labels under the default thresholds

| Label | Targets | Dependency edges |
|---|---:|---:|
| Potential SPOF | 345 | 0 |
| Fan-out hub | 253 | 0 |
| Transit point | 249 | 294 |
| Fan-in hub | 156 | 0 |
| Cluster coupling | 109 | 39 |
| Cycle member | 52 | 0 |
| Shared resource | 46 | 0 |
| Shared API | 38 | 0 |

"Potential SPOF" is carried by 345 of about 6,200 targets, near 6%: on the generated catalog it
was a third ([risks](../risks.md), R9).

## What the decision rests on, and what it does not

- More than half of the components in scope declare what they require. 753 declare nothing
  and nothing declares them: for those, an empty blast radius says that nothing was declared,
  not that nothing depends on them. Every output already says "declared" and "upper bound".
- Dependencies are declared from the side that requires far more often than components are
  required: 13.7% of components have a dependent, and most dependency edges go to resources.
- The thresholds were read against the label counts above and left at their defaults. Nobody
  compared a label with an incident, an on-call record or the judgement of the owning team:
  R2 is unchanged.

Not checked by this run: `target serve` refreshing from the real catalog and its memory
during a refresh (R33), a deployment on a real cluster, and the plugin installed in the real
Backstage. The anonymous copy of an earlier dump of the same catalog is the fixture
[`real-catalog`](../../../fixtures/README.md#real-catalog).
