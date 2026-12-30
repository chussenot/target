---
title: Metrics
description: Every value computed for a target, the projection it is computed on, its name in the options and its field in the JSON.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Metrics

The dimensions are never combined. The names of `--sort` and of the HTTP parameter `sort` are the
same.

| Dimension | Counts | JSON field of a target |
|---|---|---|
| `blast-radius` | the nodes that can reach the target: an **upper bound** over declared dependencies | `blastRadius.count` |
| `exposure` | the nodes the target can reach | `exposure.count` |
| `fan-in` | the distinct nodes that directly require it | `fanIn.direct` |
| `fan-out` | the distinct nodes it directly requires | `fanOut.direct` |
| `depth-above` | the edges of the longest chain of dependents that ends at it | `depth.above` |
| `depth-below` | the edges of the longest chain of dependencies that starts at it | `depth.below` |
| `betweenness` | the share of the shortest declared dependency chains between other nodes that pass through it | `betweenness.value` |
| `dependent-systems` | the distinct declared systems among its transitive dependents | `sharing.transitive.systems` |
| `dependent-owners` | the distinct declared owners among its transitive dependents | `sharing.transitive.owners` |

## Rules for all of them

- They are computed on projection D, with parallel edges of different classes merged.
- The target is never in its own count.
- Nodes of an excluded type are crossed and not counted. `fanIn.viaExcluded` and
  `fanOut.viaExcluded` count the nodes reached only through them.
- Depth contracts each cycle to one step.
- Betweenness is directed and normalized, end points left out, rounded to 12 significant digits.
  `beforeNormalization` holds the raw value. Edges have one too, in the list of edges.
- The command line sorts greatest first. Ties are in the order of the entity refs. Over HTTP,
  `sort=<name>` is ascending, `sort=-<name>` descending, and the default is `-blast-radius`.

## On projection U

Islands, articulation points and bridges are computed on the undirected projection. They appear
only in the label [`cluster-coupling`](labels.md) and in the result of a what-if, and say nothing
of impact.

How they are computed: [Architecture](../explanation/architecture.md#6-metric-catalogue) §6.
