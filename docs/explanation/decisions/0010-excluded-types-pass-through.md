---
title: "ADR 0010: Excluded types pass through, they are not deleted"
description: "Conflict with brief §3.2: removing library nodes hides real dependency chains."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0010: Excluded types pass through, they are not deleted

## Context

§3.2 excludes `library` components from D because a library cannot be "down". Deleting the node
also deletes every chain through it. With `service → library → database`, losing the database
would not reach the service: the "upper bound" becomes an underestimate, the worst failure mode
for this product.

## Decision

A node of an excluded type **stays in D as a pass-through node**. Its declared edges are kept
unchanged, so reachability crosses it. It is **masked**:

- never a target, never labelled, never ranked;
- never counted in a blast radius, an exposure, a fan-in, a fan-out or a sharing count;
- not a source or a destination of the paths betweenness counts, and not in its normalization.

Fan-in and fan-out are reported as two numbers: `direct` (unmasked neighbors) and `viaExcluded`
(unmasked nodes reached only through a chain of masked nodes). Rank-based labels use `direct`.
Paths and what-if results show the masked node, marked as an excluded type. A cycle that
contains a masked node is reported with that node marked.

No synthetic edge exists, so edge ids, provenance and `removeEdge` keep their meaning. A what-if
may remove a masked node like any other.

## Alternatives

| Option | Price |
|---|---|
| Pass-through and mask (chosen) | Dependency depth counts the hop through a library. Every metric needs the mask; one property test asserts a masked node never appears in a count |
| Contract into synthetic edges | Edge ids collide when a direct and a through-library edge join the same pair; up to m × n synthetic edges per library; "direct dependents" becomes false. Found by the Gate 1 review |
| Delete (brief as written) | Silently understates impact |
| Include and rank libraries | Libraries appear as targets, which is meaningless |

## Consequences

A library's build-only dependencies are carried as if required at run time. That over-approximates,
consistent with "upper bound over declared dependencies". Fixtures need `service → library →
resource`, and a pair joined both directly and through a library.
