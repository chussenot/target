# Design

## Context

`docs/explanation/architecture.md` §13 holds the design, ADRs 0029 to 0033 the decisions, and
`docs/explanation/studies/actions-registry-and-mcp.md` the evidence. This page holds what they do not.

## Goals / Non-Goals

- Goal: each of the ten questions of the change brief §1 is answered by a path through the tools.
- Non-goal: a second TARGET. An action that would need a computation is a gap for the service.

## Decisions

| Action | Route | Parameters beside `snapshot` | Reduced |
|---|---|---|---|
| `get-snapshot` | `snapshots` | none | no |
| `get-coverage` | `coverage` | `listLimit` | lists cut |
| `list-targets` | `targets` | `sort`, `kind`, `system`, `domain`, `owner`, `label`, `q`, `limit` 1 to 25, `cursor` | `facets`, `groups`, `rule` and `evidence` dropped |
| `get-dossier` | `dossier` | `ref`, `listLimit` | `parts` and `ids` dropped; the route cuts, the plugin cuts `surfaces.apis` and `surfaces.resources` |
| `get-neighbourhood` | `graph/neighborhood` | `ref`, `depth`, `direction`, `classes`, `limit` 1 to 100 | no |
| `find-path` | `graph/path` | `from`, `to` | no |
| `simulate-removal` | `whatif` | `remove`, `removeEdge`, `listLimit` | lists cut |
| `list-proposals` | `proposals` | `ref`, `listLimit` | lists cut |
| `get-proposal` | `proposal` | one of `id`, `ref`, `edge`; `label` with `ref` or `edge` | no |
| `list-results` | `results` | `proposal`, `listLimit`; no `snapshot` | lists cut |

`listLimit` is 1 to 100, default 10; the rules and the reason of each are in ADR 0033. `recomputeBetweenness` is not offered.

## Fixtures

- The stored proposal `complete` has the id `tgt-hub-selector-97126965a5`. The tests serve a directory that holds
  `fixtures/proposals/complete.yaml` alone: served whole, `fixtures/proposals` lists that id among its duplicates.
- "Across a refresh" uses `workload-hints`, then `workload-hints-changed`, from a mock catalog the test switches.

## Verification

- Unit tests of the package, with a stub of the service: permission, errors, reduction, schemas.
- `mise run mcp-test`, new, outside `check`: `target serve` on fixtures, the test application, a standard MCP
  client. Parity, budget, the restricted token and the workflow.

## For the gate: ambiguities and contradictions found

- The change brief, §7: "a principal without the permission is refused by every action". True of users only.
- The change brief, §11 point 3: "every answer names its snapshot". `results` depends on none.
- The change brief, §5.7: "each call is logged". A call the registry refuses never reaches the plugin.
- The change brief, §7: every error says refine, wait or stop. A user without the permission gets "not found" from the registry.
- The change brief, §11 point 3: "equals its route". Read as: apart from the documented reduction (§7).

## After Gate 4

The gate was answered on 2026-12-31 (`docs/explanation/reviews/gate-4.md`, "Outcome"). What it adds to this design:

- The gap is approved: a delta on `http-api` holds the optional `limit`, and task 2.1 builds it. A value outside 1 to
  500 is refused with `400`, as `depth` is.
- The budget is confirmed at 30,000 characters by task 1.4. That is about 13,300 tokens on the answer measured, not
  10,000. The size at which Claude Code cuts an answer was not reached, so the margin is not known.
- The permission closes the tools, not the proxy: a user the policy denies still reads the service through the
  interface. The how-to and the security model say so.
- An instance leaves `target:list-proposals`, `target:get-proposal` and `target:list-results` out with
  `backend.actions.filter.exclude`. The how-to shows it; the plugin has no code for it.
- Reading `backend.auth.externalAccess` is a step of the how-to, not a condition of the build.

## Risks / Trade-offs

R64 to R71 of `docs/explanation/risks.md`.

## Critical path and parallel work

1.1 → 1.2 → 1.3 → 1.4 → 2.2 → 2.4 → 4.1 → 4.2 → 4.3 → 4.4. Task 2.1, in Rust, waited for the gate alone:
the gate approved the gap, and it can start beside 1.2. 2.3, 2.5, 3.1 and 3.2 can run beside 2.4.

## Open Questions

- Settled by task 1.4 (study, 7b): Claude Code gives the model one copy of an answer, and shows the dot of a tool name as `_`.
- Still open: from which size it cuts an answer or saves it to a file. 29,883 characters arrived whole.
