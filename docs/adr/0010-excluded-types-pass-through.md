---
title: "ADR 0010: Excluded types are transparent, not deleted"
description: "Conflict with brief §3.2: removing library nodes hides real dependency chains."
status: proposed
updated: 2026-12-29
---

# ADR 0010: Excluded types are transparent, not deleted

## Context

§3.2 excludes `library` components from D because a library cannot be "down". Deleting the node
also deletes every chain through it. With `service → library → database`, losing the database
would not reach the service: the "upper bound" is then an underestimate, the worst failure mode
for this product.

## Decision

An excluded node is **contracted**, not deleted: each dependent is connected to each dependency
of the excluded node (transitively through chains of excluded nodes). The excluded node is never
a target and never counted in a blast radius. A contracted edge records `via: [excluded ids]` and
is shown as "declared through `<library>`". Contracted self-loops are dropped.

## Alternatives

| Option | Price |
|---|---|
| Contract (chosen) | Synthetic edges to explain; a library's build-only dependencies are also carried (over-approximates, consistent with "upper bound") |
| Delete (brief as written) | Silently understates impact |
| Include libraries in D | Libraries rank as targets, which is meaningless |

## Consequences

Fan-in counts dependents reached through a library. The class of a contracted edge is that of its
last hop. Fixtures need a `service → library → resource` case.
