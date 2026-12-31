---
title: Decisions
description: The architecture decision records, one per decision, each with its alternatives priced.
audience: contributors
status: active
updated: 2026-12-31
---

# Decisions

One record per decision, each pricing its alternatives and not only naming the winner
([brief](../brief.md) §14). Gate 1 approved 0001 to 0016 ([packet](../reviews/gate-1.md)).
0017 to 0028 belong to [the change brief](../brief-experiment-proposals.md). Gate 3 approved
them on 2026-12-30, by the operator's instruction to follow the recommendations of the
[packet](../reviews/gate-3.md): 0017 to 0021, 0026 and 0028 outright, and 0022 to 0025 and 0027
subject to task 3.3, the confirmation on the kind cluster. That run is done
([Litmus confirmations](../studies/litmus-confirmations.md)): each of the five says in its first
lines what it confirmed and what it amended.
0029 to 0033 belong to [the change brief for agents](../brief-mcp.md). Gate 4 approved them on
2026-12-31, by the operator's instruction that the author decide on the recommendations of the
[packet](../reviews/gate-4.md), and added an amendment to 0003 and to 0008.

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
| [0017](0017-litmus-resources-as-files.md) | TARGET may generate Litmus resources as files, and nothing more | Reverses one item of the exclusions of brief §2; the rest of the list stands. | Approved |
| [0018](0018-contract-and-adapter-crates.md) | Two new crates carry the boundary, and the contract crate owns canonical JSON | Confirms change brief §5.1 and decides its open point. | Approved |
| [0019](0019-rust-types-are-the-schema.md) | The Rust types are the schema, rendered by schemars, and the contract holds no float | Confirms change brief §5.2, with a new dependency and rules on the types. | Approved |
| [0020](0020-proposals-are-files.md) | Proposals are files in a directory the service only reads, and TARGET records no approval | Confirms change brief §5.3 and prices the directory. | Approved |
| [0021](0021-lifecycle-computed-id-and-digest.md) | No lifecycle state is stored; a proposal has an id derived from its question and a digest of its content | Confirms change brief §5.4, defines the id and the digest, renames "origin drift". | Approved |
| [0022](0022-operator-mode-litmus-3-33.md) | Operator mode on Litmus 3.33.0, and the package carries the upstream pod-delete ChaosExperiment unmodified | Confirms change brief §5.5 with one correction: an engine alone is not self-contained. | Approved. Confirmed by task 3.3, one point amended: where `labelMatchMode` goes |
| [0023](0023-inert-export-without-owner-opt-in.md) | The export is inert and explicit, and claims no opt-in of the workload owner, because Litmus 3 has none | **Overturns** one item of change brief §5.6 (`annotationCheck`); confirms the rest. | Approved. Confirmed by task 3.3 and amended with what it observed; `deployment` stays the only kind exported |
| [0024](0024-workload-hints-from-raw.md) | Workload hints are read from `raw` by a fixed rule table, and the proposal copies what it used | Confirms change brief §5.7 with its limits; settles two points of §4.3. | Approved. Task 3.3 contradicts nothing in it |
| [0025](0025-results-come-in-by-file.md) | A result is a file made from an exported ChaosResult, bound by the engine name, and a run stopped by a failed hypothesis probe reads as contradicts | Confirms change brief §5.8; refines §9 on the time and on stopped runs. | Approved. The pair was run by task 3.3; two shapes amended, and a run that deleted nothing reads `inconclusive` |
| [0026](0026-contract-identity-and-resolution-section.md) | The contract is `target.internal/v1alpha1`, and the source of a field sits in a separate resolution section | Decides change brief §0 and §6; renames the Target section of §6; narrows §4.3. | Approved |
| [0027](0027-http-probes-get-only.md) | Probes are HTTP GET without headers, a precondition before the fault and a Continuous probe for the hypothesis | Confirms change brief §4.6 and corrects its reason. | Approved. The pair is confirmed by task 3.3; amended on how soon a failed probe stops the run |
| [0028](0028-package-as-one-json-document.md) | A package travels over GET as one JSON document of files and hashes, and the plugin gets a section, not a third view | Decides the routes of change brief §10; keeps ADR 0007. | Approved |
| [0029](0029-agent-backend-plugin.md) | A backend plugin for agents, beside the proxy | Amends ADR 0003. | Approved |
| [0030](0030-actions-registry-not-an-mcp-server.md) | Register actions with Backstage, build no MCP server | Confirms change brief "tools for agents" §4. | Approved |
| [0031](0031-second-generation-of-types.md) | The backend plugin generates its own types from the OpenAPI document | Decides the open point of its §5.1. | Approved |
| [0032](0032-agent-authorization.md) | One read permission for users, a plugin restriction for static tokens, and no filtering | Refines its §5.4; keeps ADR 0008. | Approved |
| [0033](0033-agent-actions-and-answers.md) | Ten actions, one per route, with answers under one budget | Confirms its §5.3, defines the reduction of §5.5, raises one gap. | Approved |
