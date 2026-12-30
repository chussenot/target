# Proposal

## Why

A Backstage Software Catalog declares who depends on whom, but nothing turns it into an answer
to "where should we look first when we investigate resilience?". TARGET builds that answer:
a typed dependency graph, a ranked list of structurally important targets, and a dossier for
each. Intent is in `docs/explanation/brief.md`; Gate 1 approved the architecture and ADRs 0001 to 0016.

## What Changes

- Read-only ingestion of a Backstage catalog into immutable, content-addressed snapshot files.
- A canonical graph model with typed, directed edges and provenance.
- A catalog coverage report, the basis of the data gate.
- Graph analytics on two projections, labels with evidence, ranking without a composite score.
- Target dossiers in JSON and Markdown, what-if removal, snapshot comparison.
- A read-only HTTP API (GET only) with an OpenAPI contract.
- A Backstage frontend plugin with two views, calling the API through the proxy backend.

Nothing here executes, injects or modifies anything outside TARGET's own snapshot files.

## Capabilities

### New Capabilities

- `catalog-ingestion`: reading entities from the Backstage catalog API or from files, safely and completely.
- `canonical-graph-model`: turning entities and relations into canonical nodes, edges, definitions and findings.
- `snapshot-management`: storing, identifying, listing, selecting, retaining and comparing snapshots.
- `catalog-coverage`: reporting how complete the catalog is, overall and by owner and system.
- `graph-analytics`: projections, metrics, labels, ranking, reachability, paths and what-if removal.
- `target-dossier`: the per-target document in JSON and Markdown, with surfaces, questions, unknowns and confidence.
- `http-api`: the read-only service, its endpoints, authentication, refresh and contract.
- `topology-visualization`: the Backstage plugin with the Targets view and the Topology Explorer.

### Modified Capabilities

None.

## Impact

- New Rust workspace: crates `target-core` (no IO) and `target-cli` (binary `target`).
- New package `plugins/backstage-plugin-target` under the npm scope `@internal`.
- New `fixtures/` with hand-computed expected properties.
- Reads `GET /api/catalog/entities/by-query` with a token restricted to `catalog.entity.read`.
- No database, no write endpoint, no runtime data source.
