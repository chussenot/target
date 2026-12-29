---
title: TARGET risk register
description: Open risks with likelihood, impact, mitigation and the signal that would confirm each one.
status: active
updated: 2026-12-29
---

# Risk register

Likelihood and impact: H, M, L. Sorted by exposure.

| # | Risk | L | I | Mitigation | Confirmed by |
|---|---|---|---|---|---|
| R1 | **The real catalog declares too few dependencies for any ranking to mean anything.** Backstage's own 250-component catalog declares none ([study](studies/relation-semantics.md)) | H | H | Coverage is built first; data gate after Slice 1. Proposed: run `spikes/data-precheck/precheck.py` before Stage C, which costs minutes | Share of components with a dependency edge on the real catalog |
| R2 | **Structural metrics on declared data are unvalidated against real incidents.** No source found does this ([prior art](studies/prior-art.md)) | H | M | Product wording stays at "where to look first". No composite score. Post-MVP: compare top targets with past incidents | Operator feedback on the first real ranking |
| R3 | **Ranking mostly returns platform services everyone already knows** | H | M | Platform badge and filter (ADR 0012); cross-boundary dimensions; label counts reported | First real run |
| R4 | **"Upper bound" is read as a guarantee** while undeclared dependencies make real impact larger | M | H | ADR 0011 wording; unknowns in every dossier; coverage next to each number | Review of dossier wording by an engineer outside the project |
| R5 | **A wrongly scoped token yields an empty catalog with status 200** | M | H | Zero is a failure; collapse guard (ADR 0004) | Mock catalog test |
| R6 | **Restricted catalog entities are exposed to every signed-in user** | M | H | ADR 0008; needs the operator's confirmation at Gate 1 | Operator answer |
| R7 | **The operator's Backstage is older than 1.58 or on the old frontend system.** Blueprints and navigation differ; Node 24 is required from 1.58 | M | M | Operator states version and frontend system before Slice 4; plugin code is isolated in one package | §0 inputs |
| R8 | **Excluding libraries hides chains**, if ADR 0010 is rejected | M | H | ADR 0010 | Gate 1 decision |
| R8b | **A masked node leaks into a count**, since every metric must apply the mask | M | M | One property test: a masked node never appears in any count, rank or label | Property test |
| R9 | **Label thresholds over-flag or flag nothing** on the real catalog | M | M | Rank and floor, configurable, counts per label in coverage | Label counts on the real catalog |
| R10 | **Snapshot drift**: no isolation between pages, so a snapshot can mix two catalog states | M | L | Second pass, retry, drift recorded in metadata | Mock catalog test with a change between passes |
| R11 | **serde-saphyr has one maintainer and releases often** | M | M | Exact pin; fixtures per parse status and hostile input; YAML isolated behind one function | Advisory or breaking release |
| R12 | **Hand-written betweenness is wrong in a case the oracle test does not cover** | L | H | rustworkx as oracle on the generated fixture and on property-test graphs; hand-computed fixtures | Oracle mismatch |
| R13 | **Betweenness cost grows with cycle density**, not node count (9x between two shapes at 50k) | M | M | Computed once per snapshot off the request path; benchmark on the real shape in Slice 5 | Refresh duration on the real catalog |
| R14 | **Memory at 50k is unknown**; an all-node blast radius with id lists can be large, and betweenness partial sums take about 128 MB | M | M | Store counts for all nodes, id lists only on demand per dossier; measure in Slice 2 | Benchmark |
| R15 | **Timings and frame rates come from a shared machine and software rendering** | H | L | Baseline re-recorded in Slice 5; explorer capped at 500 elements | Operator's hardware |
| R16 | **Hub neighborhoods lay out as one very wide layer**, and hubs are what TARGET shows | H | M | Element cap, hidden-neighbor counts, grouping toggle; design attention in Slice 4 | Slice 4 demo |
| R17 | **Entities that fail catalog processing vanish**, so their relations look dangling | M | L | Dangling findings carry that note | Coverage on the real catalog |
| R18 | **PostgreSQL-backed catalogs may order or perform differently** from the SQLite used in the spike | M | L | No reliance on order; dedupe by ref | First real ingest |
| R19 | **An overlapping community effort** (community-plugins #12074, Spanner Graph blast-radius queries) | L | L | Recheck at each gate; it requires Cloud Spanner | Upstream activity |
| R20 | **Snapshot files accumulate** | H | L | Retention default of 30 | Disk usage |
| R21 | **The tool is named like Cargo's build directory** | M | L | Anchored ignore; crate names `target-core`, `target-cli` | A bare `target/` pattern in any ignore file |
| R22 | **The API bearer token crosses the cluster network in clear text** | M | M | NetworkPolicy; TLS termination or a mesh is the operator's choice | Operator's cluster policy |
| R23 | **Cytoscape inside a Backstage page was untested.** Verified on 2026-12-29 by `tgt-4.1`: the plugin draws a neighbourhood with Cytoscape.js 3.35.1 and dagre in the Backstage 1.58.0 test application. Not verified: compound nodes and 500 elements in that page (`tgt-4.4`) | L | M | First task of Slice 4; fallback is Backstage's own `DependencyGraph` without compound nodes | Slice 4 |
| R24 | **Idempotent ids against a live backend were only reasoned from the field list.** Verified on 2026-12-29 by `scripts/live_test.sh` against Backstage 1.58.0 (catalog-backend 4.1.0, SQLite in memory): two ingests print one id, and a third after a restart of the backend, which gives every entity a new uid, prints the same id. Not verified: a PostgreSQL-backed catalog, and a catalog whose processors rewrite entities between runs | L | M | `mise run live-test`, also a step of the `backstage` CI job | The live test failing on an id |
| R25 | **Slice 2 starts before the data gate is answered** (operator asked for every bead to be worked through) | M | M | Thresholds are configuration; the coverage report states what the catalog cannot support; bead `tgt-1.12` stays open | The operator's coverage run |
