---
title: "ADR 0009: Hand-written deterministic betweenness"
description: "Required by brief §6 determinism."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0009: Hand-written deterministic betweenness

## Context

rustworkx-core parallel betweenness is not bit-stable across runs (up to 2.7e-14 relative,
[study](../studies/graph-engine.md)). §6 requires byte-identical output.

## Decision

Chunked Brandes (64 fixed source chunks, summed in order) computing node and edge values in one
pass, directed, endpoints excluded, on D with parallel edges merged. rustworkx-core is the test
oracle (tolerance 1e-6). Node and edge insertion order is canonical.

Normalization: node values by `1/((n-1)(n-2))`, edge values by `1/(n(n-1))`, where `n` counts
unmasked D nodes including isolated ones (ADR 0010); skipped when `n ≤ 2`.

The stored value is rounded to 12 significant digits, and **ranking, tie-breaking and label
thresholds use the rounded value**. Symmetric nodes can differ in the last bit; rounding first
makes them tie, and the tie is broken by entity ref. Rounding is not what makes runs identical
(the fixed summation order does); it keeps ties and cut-offs free of noise.

## Alternatives

| Option | Time at 50k/200k (node + edge) | Price |
|---|---|---|
| Hand-written (chosen) | 12.6 s | About 70 lines to own and test |
| rustworkx, sequential | 127 s | No code; too slow for refresh |
| rustworkx, parallel plus rounding | about 61 s | Rounding cannot guarantee stability at a rounding boundary |

## Consequences

An edge's betweenness belongs to the `(source, target)` pair; class edges between the same pair
share it, and the edge targets table lists each pair once. The 64 partial sums cost about
64 × (n + m) × 8 bytes: 128 MB at 50k/200k. Computed once per snapshot, off the request path.
