# Design

## Context

The design was produced and reviewed in Stage B and approved at Gate 1. It is not repeated
here: `docs/explanation/architecture.md` is the design, and each decision is an ADR in `docs/explanation/decisions/`.

## Goals / Non-Goals

**Goals:** the nine questions of brief §1 answered on fixtures and through a real proxy path
(brief §15); byte-identical output for the same snapshot, tool version and configuration.

**Non-Goals:** runtime sources, a database, per-user permissions, write endpoints,
notifications, trends, multi-tenancy, any form of fault injection (brief §2).

## Decisions

| Decision | ADR |
|---|---|
| Rust, petgraph 0.8.3, rustworkx-core 0.18.1 | 0001 |
| Two crates, IO-free core | 0002 |
| Frontend plugin through the proxy backend | 0003 |
| by-query, read-only token, two passes, zero and collapse guards | 0004 |
| Snapshot files, id over canonical content | 0005 |
| Cytoscape.js canvas with dagre | 0006 |
| Two views | 0007 |
| Whole graph visible to every signed-in user | 0008 |
| Hand-written deterministic betweenness | 0009 |
| Excluded types pass through, masked | 0010 |
| "Upper bound over declared dependencies" | 0011 |
| No composite score; rank plus floor thresholds | 0012 |
| Parsed operations stored, definitions not | 0013 |
| Self-consumption is not a cycle | 0014 |
| Cluster coupling by `separated` | 0015 |
| Relation mapping beyond the five pairs | 0016 |

## Decisions settled while specifying

The spec writers found gaps in the architecture. Each was settled as follows; Gate 2 lists them.

| Topic | Decision |
|---|---|
| Zero-entity failure | Zero entities of the ingested kinds |
| `catalogUrl` | In `meta`, outside the id (ADR 0005 amendment); the literal `file` for file input |
| "Newest" snapshot | By last-seen time, ties by id |
| Diff | Added, removed and changed records, by id |
| Self-relation | Stored as an edge with a finding; left out of D and U |
| Operation cap reached | Status `partial` |
| `consumesApi` or `providesApi` to a non-API | No dependency edge; finding `relation-target-kind-mismatch` |
| Coverage shares | Excluded types are outside the denominator and listed apart |
| Threshold defaults | top percent 5; fan-in, fan-out, transit and potential-SPOF floors 5; `s` 5 |
| Transit floor | Betweenness before normalization, so tiny graphs label nothing |
| Rank | 1 plus the number of members with a strictly greater value |
| Label counts | In `targets` output |
| Dossier subject | Entities only. A labelled edge appears in the targets edge list and as a surface in its endpoints' dossiers |
| Confidence | Four pass/fail checks; all pass `high`, one failure `medium`, more `low`; inputs printed |
| Entity search | `q` on the targets endpoint, which lists every unmasked D node; no new endpoint |
| Pinned snapshot not in memory | `404`; a cursor for it, `410` |
| Non-GET on `serve` | `405` |
| Data gate | A bead, `tgt-1.12`, for the operator; it does not block Slice 2 because the operator asked for every bead to be worked through |
| What-if over the concurrency bound | `503` with `Retry-After` |
| `/api/v1/*` before the first snapshot | `503` problem document |
| `openapi.json` | Needs the token, like every `/api/` path |

## Risks / Trade-offs

See `docs/explanation/risks.md`. The ones that shape the task order: R1 (sparse catalog) puts coverage in
the first slice; R24 (id stability against a live backend) is tested in the first slice against
`backstage/`; R23 (Cytoscape inside Backstage) is the first task of the plugin slice.

## Critical path and parallel work

Critical path: 1.1 → 1.2 → 1.4 → 1.5 → 1.8 → 1.9 → 1.10 → 1.11 → 2.1 → 2.2 → 2.5 → 2.7 → 2.10 →
2.12 → 3.1 → 3.4 → 3.2 → 3.5 → 3.6 → 4.1 → 4.2 → 4.3 → 4.5 → 4.6 → 5.2 → 5.1 → 5.4.

Work that can run beside it: 1.3 (fixtures) and 1.7 (catalog client) beside 1.2 to 1.6;
1.6 (store) beside 1.4 and 1.5; 2.3, 2.4, 2.5 and 2.6 beside each other; 2.8 and 2.9 beside
2.7; 3.3 beside 3.2; 4.4 (explorer) beside 4.2 and 4.3; 5.3 beside 5.1 and 5.2. Tasks that
share the Rust workspace are still done one at a time by one agent to keep commits clean.

## Open Questions

None that changes what gets built. Label thresholds keep their defaults until the operator has
run the coverage report on the real catalog.
