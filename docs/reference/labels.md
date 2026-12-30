---
title: Labels
description: Every label TARGET can put on a target or a dependency edge, with its rule, its default thresholds and the evidence it carries.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Labels

Eight labels, each one rule on the declared graph. A target carries any number of them, and they
are never combined into a score. The source is
[`labels.rs`](../../crates/target-core/src/analysis/labels.rs).

| Id | Text | On | Rule | Default threshold | Evidence kind |
|---|---|---|---|---|---|
| `cluster-coupling` | Cluster coupling | targets, edges | Its removal splits an island of projection U, and separates at least `s` nodes from the largest piece. Connectivity only | `--separated-floor` 5 | `separation` |
| `cycle-member` | Cycle member | targets | It belongs to a declared dependency cycle | none | `cycle` |
| `fan-in-hub` | Fan-in hub | targets | Direct fan-in in the top `p` percent **and** at least the floor | `--top-percent` 5, `--fan-in-floor` 5 | `rank` |
| `fan-out-hub` | Fan-out hub | targets | Direct fan-out in the top `p` percent **and** at least the floor | `--top-percent` 5, `--fan-out-floor` 5 | `rank` |
| `potential-spof` | Potential SPOF | targets | Blast radius (upper bound) at least the floor, **and** transitive dependents in at least 2 declared systems or with at least 2 declared owners | `--potential-spof-floor` 5 | `blastRadius` |
| `shared-api` | Shared API | APIs | Consumers in at least 2 declared systems or with at least 2 declared owners | fixed at 2 | `sharing` |
| `shared-resource` | Shared resource | Resources | Direct dependents in at least 2 declared systems or with at least 2 declared owners | fixed at 2 | `sharing` |
| `transit-point` | Transit point | targets, edges | Betweenness in the top `p` percent **and**, before normalization, at least the floor. A target also needs a fan-in and a fan-out of at least 1 | `--top-percent` 5, `--transit-floor` 5 | `transit` |

## Rank

- The rank of a value is 1 plus the number of members of the population with a strictly greater
  value: equal values share a rank.
- The top `p` percent ends at rank `max(1, ceil(p × population / 100))`. Rank 1 is always inside.
- Targets are ranked among the targets, edges among the `(source, target)` pairs. Filters do not
  change the population.

## What no label counts

- The nodes of an excluded type. They carry no label either.
- The systems and owners that are not declared.
- The target's own system and owner, unless a dependent declares them too.

## Evidence

Every label in JSON has `id`, `displayText`, `rule` and `evidence`. The fields of `evidence`:

| Kind | Fields |
|---|---|
| `separation` | `separated`, `pieces`, `floor`, `island`, `islandSize`, `edgeIds` |
| `cycle` | `group`, `size`, `excludedTypeMembers`, `throughMultiProviderApi` |
| `rank` | `metric`, `value`, `floor`, `topPercent`, `topRank`, `rank`, `population`, `ids` |
| `blastRadius` | `value`, `qualifier`, `floor`, `systems`, `owners`, `throughMultiProviderApi` |
| `sharing` | `systems`, `owners`, `ids` |
| `transit` | `betweenness`, `beforeNormalization`, `floor`, `topPercent`, `topRank`, `rank`, `population`; `fanIn` and `fanOut` on a target, `edgeIds` on an edge |

A list in the evidence is an exact `total` and a `sample` of at most 10. The schema is
`Evidence` in [the OpenAPI document](../../openapi/target.openapi.json).

To change what they mark: [Tune the label thresholds](../how-to/tune-label-thresholds.md). Why
the rules are these: [ADR 0012](../explanation/decisions/0012-ranking-without-score.md) and
[ADR 0015](../explanation/decisions/0015-coupling-labels.md).
