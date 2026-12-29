---
title: TARGET
description: Backstage topology and structural resilience intelligence.
status: active
updated: 2026-12-29
---

# TARGET

Where should we look first when we investigate resilience? TARGET turns a Backstage
Software Catalog into a typed dependency graph, ranks the structurally important
components, APIs, resources and edges, and explains each one in a dossier. It describes
and prioritizes. It never executes anything.

Implemented so far: `target ingest` (from a catalog or from files), `target coverage`,
`target targets` (the ranked targets with their labels and evidence), `target whatif` (what
the declared graph loses without some nodes and edges; the snapshot is never changed),
`target diff` (the records added, removed and changed between two snapshots, by id) and
`target dossier` (for one target: why it stands out, its impact as an upper bound over
declared dependencies, the surfaces to probe, questions, unknowns and catalog completeness).
That is Slices 1 and 2: the analysis on the command line, held by fixtures and by a generated
catalog of 10,000 entities that `mise run bench` measures. Slice 3 is the same analysis over
HTTP: `target serve` (GET only, bearer token from `TARGET_API_TOKEN`, loopback only without
one) answers `/healthz` and `/readyz` and, under `/api/v1`, the snapshots and their diff,
coverage, targets, dossiers, the graph queries and what-if, each JSON body being the document
the matching command prints. It reads the catalog again on an interval and keeps the previous
snapshot when a refresh fails or collapses. Its contract is
[openapi/target.openapi.json](openapi/target.openapi.json), generated from the handlers.
Slice 4 is the Backstage plugin, `plugins/backstage-plugin-target`: a Targets view (the ranked
table with facets, the dossier of the selected target and a what-if from it) and a Topology
Explorer (the neighbourhood of one entity, expanded on demand, never the whole catalog). It
calls `target serve` through the Backstage proxy with `GET` only and never holds the TARGET
token; `mise run e2e` drives it in Chromium against a real service. Slice 5, verification, is
next.
See [the demo commands](docs/demo.md), [status](docs/STATUS.md) and [the brief](docs/BRIEF.md).
