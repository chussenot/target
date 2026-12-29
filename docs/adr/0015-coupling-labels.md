---
title: "ADR 0015: Cluster coupling needs two non-trivial sides"
description: "Refines brief §6 and §7.1."
status: proposed
updated: 2026-12-29
---

# ADR 0015: Cluster coupling needs two non-trivial sides

## Context

On U, every edge to a leaf is a bridge and every node with a leaf neighbor is an articulation
point. On a sparse catalog, most nodes would carry `cluster coupling`.

## Decision

Compute articulation points and bridges by the standard definitions. Apply the `cluster
coupling` **label** only when removal leaves at least two components of at least `k` nodes each
(default `k = 3`, configurable, printed in the evidence with the component sizes).

## Alternatives

| Option | Price |
|---|---|
| Size threshold (chosen) | One more parameter; needs a block-cut tree size pass |
| Label every articulation point | Label loses meaning |
| Community detection | Non-obvious, harder to make deterministic and to explain |
