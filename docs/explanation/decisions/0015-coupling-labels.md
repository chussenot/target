---
title: "ADR 0015: Cluster coupling is measured by what gets separated"
description: "Refines brief §6 and §7.1."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0015: Cluster coupling is measured by what gets separated

## Context

On U, every edge to a leaf is a bridge and every node with a leaf neighbor is an articulation
point. On a sparse catalog most nodes would carry `cluster coupling`.

## Decision

Articulation points and bridges are computed by the standard definitions and all are reported.
The **label** uses one number, `separated`: remove the node (or bridge), look only at the pieces
its **own** island breaks into, and count the nodes outside the largest piece. Label when
`separated ≥ s` (default 5, configurable). The evidence prints `separated`, the piece sizes
and `s`.

| Case | `separated` | Labelled at `s = 5` |
|---|---|---|
| Node with one leaf neighbor | 1 | no |
| Middle of a 7-node chain | 3 | no |
| Link between clusters of 6 and 40 | 6 | yes |
| Database shared by 50 two-node groups | 98 | yes |

Other islands of U never count. A bridge of U maps to every D edge between its two nodes, in
both directions and all classes; the label lists those edge ids.

## Alternatives

| Option | Price |
|---|---|
| `separated` (chosen) | One parameter; a block-cut tree size pass, hand-written |
| "Leaves two components of at least `k` nodes" | Wrong when U has several islands, and misses a node that shatters its island into many small pieces. Found by the Gate 1 review |
| Label every articulation point | Label loses meaning |
| Community detection | Hard to make deterministic and to explain |
