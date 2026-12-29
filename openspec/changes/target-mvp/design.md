# Design

## Context

The design was produced and reviewed in Stage B and approved at Gate 1. It is not repeated
here: `docs/architecture.md` is the design, and each decision is an ADR in `docs/adr/`.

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

## Risks / Trade-offs

See `docs/risks.md`. The ones that shape the task order: R1 (sparse catalog) puts coverage in
the first slice; R24 (id stability against a live backend) is tested in the first slice against
`backstage/`; R23 (Cytoscape inside Backstage) is the first task of the plugin slice.

## Open Questions

None that changes what gets built. Label thresholds keep their defaults until the operator has
run the coverage report on the real catalog.
