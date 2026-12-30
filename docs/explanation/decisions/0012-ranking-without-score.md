---
title: "ADR 0012: No composite score"
description: "Decides brief §7.2."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0012: No composite score

## Decision

No composite. The table shows each dimension and sorts by any; default order is blast radius
descending, then entity ref. Each label prints its rule, threshold, value, rank and population.
Thresholds are configurable. Operators can mark platform entities: they are badged and
filterable, never dropped and never re-weighted. Platform marking is not in the brief; it is
listed as a departure at Gate 1.

## Alternatives

| Option | Price |
|---|---|
| No composite (chosen) | The reader weighs dimensions; big platform resources dominate the default view until filtered |
| Weighted composite | Weights cannot be justified: no validation exists of structural metrics against incident impact ([prior art](../studies/prior-art.md)) |

## Label thresholds

A rank-based label needs **both** a rank within the top `p` percent of D nodes and an absolute
floor. Percentile alone always labels something, even in a catalog with three edges; a floor
alone does not adapt to catalog size. Both values are configuration and appear in the evidence.
