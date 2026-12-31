---
title: "ADR 0033: Ten actions, one per route, with answers cut by one rule"
description: "Confirms the list of change brief §5.3, defines the reduction of §5.5 and raises one gap."
audience: contributors
status: proposed
updated: 2026-12-31
---

# ADR 0033: Ten actions, one per route, with answers cut by one rule

## Context

As served, five of the ten answers exceed the budget on `real-catalog`, one of them 22 times ([the study](../studies/actions-registry-and-mcp.md), sizes).

## Decision

**The ten actions of the change brief**, unchanged: each question of its §1 has a path, none needs an eleventh.

**Budget:** 30,000 characters of compact JSON, counted on one copy of the answer.

**Three steps, in one function:**

1. Drop fields, a fixed list per action, named in its description. `list-targets`: `facets`, `groups`, and
   `rule` and `evidence` of each label. `get-dossier`: `parts` and `ids` of a question or an unknown, which
   repeat its `text`. Nothing elsewhere.
2. Cut every list to `listLimit`, default 10. While the answer is over budget, halve the limit.
3. Add `cut`: for each list, its path, the number returned and the total; and the `listLimit` applied.

Nothing is recomputed, reordered or summarized. `list-targets` pages with `limit`, default 10 and at most 25, and the
cursor of its route. Where the budget and not the caller lowered `listLimit`, the answer says so, since asking for more will not help.

**One gap, for the gate:** `GET /api/v1/graph/neighborhood` gets an optional `limit`, 1 to 500, default 500. Cutting
nodes outside the service would leave edges without ends and wrong `hiddenNeighbors`. The action asks for 100.

**The output schema** of the registry is an open object: the types come from the OpenAPI document, the MCP backend does not
send the schema, and a second description by hand would drift.

## Alternatives

| Option | Price |
|---|---|
| Fixed drops, one cut, one route parameter (chosen) | The whole list of dependents of a hub cannot be read through the tools: the count is exact, the names are not all there |
| A budget of 50,000 characters | More in one answer; past the size at which Claude Code warns |
| Cut the neighbourhood in TypeScript | No change of the service; graph logic outside it, against change brief §1 |
| Leave the neighbourhood uncut | No change of the service; 126,210 characters for a hub, over four times the budget |

## Consequences

- `get-coverage` gives every count and the first entities of each list. The whole lists stay in `target coverage`.
- `list-results` names no snapshot: its route depends on none. Acceptance point 3 of the change brief is read with that exception.
- `http-api` gets one modified requirement, "Neighborhood cap and truncation marker", if the gate approves the gap.
