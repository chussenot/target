---
title: "ADR 0009: Hand-written deterministic betweenness"
description: "Required by brief §6 determinism."
status: proposed
updated: 2026-12-29
---

# ADR 0009: Hand-written deterministic betweenness

## Context

rustworkx-core parallel betweenness is not bit-stable across runs (up to 2.7e-14 relative,
[study](../studies/graph-engine.md)). §6 requires byte-identical output.

## Decision

Chunked Brandes (64 fixed source chunks, summed in order) computing node and edge values in one
pass, directed, endpoints excluded, on D with parallel edges merged. rustworkx-core is the test
oracle (tolerance 1e-6). Node and edge insertion order is canonical. Values are serialized
rounded to 12 significant digits, so library or architecture drift does not show as noise.

## Alternatives

| Option | Time at 50k/200k (node + edge) | Price |
|---|---|---|
| Hand-written (chosen) | 12.6 s | About 70 lines to own and test |
| rustworkx, sequential | 127 s | No code; too slow for refresh |
| rustworkx, parallel plus rounding | about 61 s | Rounding cannot guarantee stability at a rounding boundary |

## Consequences

An edge's betweenness belongs to the `(source, target)` pair; class edges between the same pair
share it. Computed once per snapshot, off the request path.
