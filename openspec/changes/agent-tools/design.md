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
| `get-dossier` | `dossier` | `ref`, `listLimit` | `parts` and `ids` dropped, lists cut |
| `get-neighbourhood` | `graph/neighborhood` | `ref`, `depth`, `direction`, `classes`, `limit` 1 to 100 if the gap is approved | no |
| `find-path` | `graph/path` | `from`, `to` | lists cut |
| `simulate-removal` | `whatif` | `remove`, `removeEdge`, `listLimit` | lists cut |
| `list-proposals` | `proposals` | `ref`, `listLimit` | lists cut |
| `get-proposal` | `proposal` | one of `id`, `ref`, `edge`; `label` with `ref` or `edge` | no |
| `list-results` | `results` | `proposal`, `listLimit`; no `snapshot` | lists cut |

`listLimit` is 1 to 100, default 10. `recomputeBetweenness` is not offered.

## Verification

- Unit tests of the package, with a stub of the service: permission, errors, reduction, schemas.
- `mise run mcp-test`, new, outside `check`: `target serve` on fixtures, the test application, a standard MCP
  client. Parity, budget, the restricted token and the workflow.

## For the gate: ambiguities and contradictions found

- The change brief, §7: "a principal without the permission is refused by every action". True of users only.
- The change brief, §11 point 3: "every answer names its snapshot". `results` depends on none.
- The change brief, §11 point 3: "equals its route". Read as: apart from the documented reduction (§7).

## Risks / Trade-offs

R64 to R70 of `docs/explanation/risks.md`.

## Critical path and parallel work

1.1 → 1.2 → 1.3 → 1.4 → 2.2 → 2.4 → 4.1 → 4.2 → 4.3 → 4.4. Task 2.1, in Rust, waits for the gate alone. 2.3, 2.5, 3.1
and 3.2 can run beside 2.4.

## Open Questions

- Which of the two copies of an answer Claude Code counts, and whether it accepts a dot in a tool name: task 1.4.
