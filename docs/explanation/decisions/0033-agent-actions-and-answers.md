---
title: "ADR 0033: Ten actions, one per route, with answers under one budget"
description: "Confirms the list of change brief §5.3, defines the reduction of §5.5 and raises one gap."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0033: Ten actions, one per route, with answers under one budget

## Context

As served, five of the ten answers exceed the budget on `real-catalog`, one of them by 22 times ([the study](../studies/actions-registry-and-mcp.md), sizes).

## Decision

**The ten actions of the change brief**, unchanged: each question of its §1 has a path, none needs an eleventh.

**Budget:** 30,000 characters of compact JSON, counted on one copy of the answer. [Gate 4](../reviews/gate-4.md)
accepted it as provisional; task 1.4 confirmed it. Claude Code 2.1.358 gives the model one copy, and an answer of 29,883
characters arrived whole ([the study](../studies/actions-registry-and-mcp.md), 7b). It cost 13,230 tokens, 2.26 characters a
token: more than the 10,000 the budget was meant to stand for, and about half of the 25,000 at which the client limits.

**What is left out, always,** and named in the description. `list-targets`: `facets`, `groups`, and `rule` and `evidence` of
each label. `get-dossier`: `parts` and `ids` of a question or an unknown, which repeat its `text`. Nothing elsewhere.

**What is cut,** by who knows the whole list, so that a total is never the length of a part:

| Action | Rule |
|---|---|
| `list-targets` | rows are never cut. `limit` goes to the route, default 10, at most 25, with its cursor. Over budget, the route is asked again with half the rows |
| `get-dossier` | `listLimit`, 1 to 100, default 10, goes to the route, which gives the exact count beside each list. The plugin cuts `surfaces.apis` and `surfaces.resources` only, which come whole. Over budget, asked again with half |
| `get-coverage`, `simulate-removal`, `list-proposals`, `list-results` | the route gives whole lists; the plugin cuts each to `listLimit`, halved while over budget |
| `get-neighbourhood` | `limit` of the route, below |
| `get-snapshot`, `find-path`, `get-proposal` | never cut: half a path or half a proposal is wrong |

Two lists of these routes are not whole. The members of a group of `whatif` are a sample beside its `total`: cut further, it
keeps that total. The reasons of an unread file of `proposals` stop at ten, and the last entry says so: they are not cut.
Past 1,000 unread files, the list of them may not be whole either: `cut` then gives `atLeast` in place of `total`, and the last
item, which says how many files come after it, is kept.

**One call, 50 seconds in all,** whatever the number of times the route is asked: an MCP client waits 60 by default. Each request
keeps its 35 seconds. Past the deadline, the error says to ask for less.

The answer carries the limit applied, whether the budget lowered it, and `cut`: for each list the plugin cut, its
path, the number returned and the total.

**What still does not fit is withheld:** an error gives the size, and the route and command that give it whole. Expected
for a stored proposal of more than 30,000 characters, and for a service older than the plugin.

Nothing is recomputed, reordered or summarized.

**One gap, for the gate:** `GET /api/v1/graph/neighborhood` gets an optional `limit`, 1 to 500, default 500. Cutting
nodes outside the service would leave edges without ends and wrong `hiddenNeighbors`. The action asks for 100, which is about 27,000
characters. If the gate refuses, the action keeps `depth`, `direction` and `classes`, and a neighbourhood over budget is withheld.
Gate 4 approved the gap on 2026-12-31. A `limit` outside 1 to 500 is refused with `400`, as `depth` is.

**The output schema** of the registry is an open object: the types come from the OpenAPI document, the MCP backend does not
send the schema, and a second description by hand would drift.

## Alternatives

| Option | Price |
|---|---|
| Fixed drops, cuts by whoever holds the whole list, one route parameter (chosen) | The whole list of dependents of a hub cannot be read through the tools: the count is exact, the names are not all there |
| A budget of 50,000 characters | More in one answer; about 22,000 tokens, near the 25,000 at which Claude Code limits, and at the 50,000 characters past which it saves to a file |
| One cut for every list of every answer | Simplest. Drafted first and rejected by the independent review: it gave the length of a list the service had already cut as its total, skipped rows between pages and broke paths |
| Cut the neighbourhood in TypeScript | No change of the service; graph logic outside it, against change brief §1 |
| Leave the neighbourhood uncut | No change of the service; 126,210 characters for a hub, over four times the budget |

## Consequences

- A dossier can still be withheld. The largest hub of `generated-large`, 10,000 synthetic entities, holds about 62,900 characters at
  a `listLimit` of 1, about 30,000 of them in `unknowns`, where a sentence of the service names every API with several
  providers. Cutting that sentence would hide what the reader must not miss, so the refusal stands. None of the 166 largest hubs of
  `real-catalog` is withheld. If a real catalog meets it, the service shortens that sentence, not the plugin.
- `get-coverage` gives every count and the first entities of each list. The whole lists stay in `target coverage`.
- `list-results` names no snapshot: its route depends on none. Acceptance point 3 of the change brief is read with that exception.
- The generated types of both plugins change with the OpenAPI document; no code of the frontend does.
- `http-api` gets one modified requirement, "Neighborhood cap and truncation marker": its delta is in the change, and task 2.1 builds it.
