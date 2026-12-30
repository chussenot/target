---
title: Decisions
description: The architecture decision records, one per decision, each with its alternatives priced.
audience: contributors
status: active
updated: 2026-12-30
---

# Decisions

One record per decision, each pricing its alternatives and not only naming the winner
([brief](../brief.md) §14). Gate 1 approved 0001 to 0016 ([packet](../reviews/gate-1.md)).

| ADR | Decision | About the brief | Status |
|---|---|---|---|
| [0001](0001-rust.md) | Rust with petgraph and rustworkx-core | Confirms brief §4.1. | Approved |
| [0002](0002-one-binary-pure-core.md) | One binary, IO-free core | Confirms brief §4.2. | Approved |
| [0003](0003-plugin-and-proxy.md) | Frontend plugin through the proxy backend | Confirms brief §4.3. | Approved |
| [0004](0004-catalog-access.md) | Catalog access through by-query with a read-only static token | Confirms brief §4.4 with four safeguards found by the spike. | Approved |
| [0005](0005-snapshot-files.md) | Snapshot files with a content-derived id | Confirms brief §4.5 and resolves a contradiction between §4.5 and §5. | Approved |
| [0006](0006-cytoscape.md) | Cytoscape.js canvas with dagre | Confirms brief §4.6, picks the layout. | Approved |
| [0007](0007-two-views.md) | Two views | Confirms brief §4.7. | Approved |
| [0008](0008-service-token-visibility.md) | Every signed-in user sees the whole graph | Records the known limitation of brief §4.3. | Approved |
| [0009](0009-deterministic-betweenness.md) | Hand-written deterministic betweenness | Required by brief §6 determinism. | Approved |
| [0010](0010-excluded-types-pass-through.md) | Excluded types pass through, they are not deleted | Conflict with brief §3.2: removing library nodes hides real dependency chains. | Approved |
| [0011](0011-upper-bound-wording.md) | Blast radius is an upper bound over declared dependencies only | Tightens brief §3.3 and §6 wording. | Approved |
| [0012](0012-ranking-without-score.md) | No composite score | Decides brief §7.2. | Approved |
| [0013](0013-do-not-store-definitions.md) | Store parsed operations, not API definitions | Decides brief §5. | Approved |
| [0014](0014-self-consumption-and-cycles.md) | A provider consuming its own API is not a cycle | Gap in brief §3.2. | Approved |
| [0015](0015-coupling-labels.md) | Cluster coupling is measured by what gets separated | Refines brief §6 and §7.1. | Approved |
| [0016](0016-relation-mapping-extensions.md) | Relation mapping beyond the five pairs | Extends brief §3.2 with cases the built-in processor really emits. | Approved |
| [0017](0017-litmus-resources-as-files.md) | TARGET may generate Litmus resources as files, and nothing more | Reverses one item of the exclusions of brief §2; the rest of the list stands. | Proposed |
