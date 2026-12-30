---
title: Gate 1 review packet
description: Decisions for the operator, departures from the brief, open risks and the independent review, covering Stages 0, A and B.
audience: maintainers
status: approved
updated: 2026-12-29
---

# Gate 1

**Outcome (2026-12-29): approved.** The operator said to continue without amending any
recommendation, so every recommendation of section 1 stands. Decisions 1 to 3 need facts only
the operator has (a run on the real catalog, whether the catalog is open to all engineers, the
Backstage version): they stay open and do not block Slices 1 to 3.

Covers Stage 0 (bootstrap), Stage A (seven spikes, [studies](../studies/index.md)) and Stage B
([architecture](../architecture.md), [16 ADRs](../decisions/index.md), [risks](../risks.md)). Work is stopped
here.

**Summary.** Every default of brief §4 survives its spike. The research changed three things
that matter: excluded libraries must not cut dependency chains (ADR 0010), the snapshot id
cannot hash what §5 asks to store (ADR 0005), and betweenness has to be hand-written to keep
output byte-identical (ADR 0009). The largest risk is not technical: public catalogs declare
almost no dependencies, and that can be checked on yours in minutes.

## 1. Decisions that need you, ranked

| # | Decision | Recommendation | Why it is yours |
|---|---|---|---|
| 1 | **Run a data check on the real catalog now**, before Stages C and D, instead of only at the Slice 1 data gate | **Yes.** Run [`spikes/data-precheck/precheck.py`](../../../spikes/data-precheck/precheck.py) (read-only, prints aggregate counts) and share the output | Backstage's own 250-component catalog declares zero dependencies. If yours is similar, the specs and beads of Slices 2 to 4 are premature and the first product is coverage alone. It needs your token and your catalog |
| 2 | **Is the catalog readable by all engineers?** ([ADR 0008](../decisions/0008-service-token-visibility.md)) | Accept the limitation only if yes | TARGET shows the whole graph to every signed-in user, service principals included. If some entities are restricted, the MVP shape is wrong and a backend plugin moves into scope |
| 3 | **Backstage version and frontend system of your instance** (brief §0, blank) | State them before Gate 2 | Spikes pinned 1.58.0 and the new frontend system. 1.58 requires Node 24. An older instance or the old frontend system changes Slice 4 |
| 4 | **Excluded types pass through instead of being deleted** ([ADR 0010](../decisions/0010-excluded-types-pass-through.md)) | Approve | It overturns the letter of §3.2. As written, `service → library → database` hides the database's impact on the service |
| 5 | **Wording: "upper bound over declared dependencies"** ([ADR 0011](../decisions/0011-upper-bound-wording.md)) | Approve | Changes a naming rule of §6. A bare "upper bound" is false when dependencies are undeclared |
| 6 | **Relation rules the brief leaves open** ([ADR 0016](../decisions/0016-relation-mapping-extensions.md), [ADR 0014](../decisions/0014-self-consumption-and-cycles.md)) | Approve | `dependsOn` to an API is kept as a dependency; to a Group or System it is a coverage finding; a provider consuming its own API is not a cycle |
| 7 | **`cluster coupling` by nodes separated, default 5** ([ADR 0015](../decisions/0015-coupling-labels.md)) and **rank-plus-floor thresholds** ([ADR 0012](../decisions/0012-ranking-without-score.md)) | Approve the rules; tune the numbers on real data | Defaults are judgment, not evidence. No source validates any threshold |
| 8 | **Platform marking**: an operator-supplied list of entities badged and filterable in the ranking | Include, configuration only | Not in the brief. Prior art shows platform services dominate hub rankings; without it the first page is what everyone already knows |
| 9 | **Refresh collapse guard**: reject a refresh that loses more than half the entities | Approve, default 50% | New behaviour. Protects against a token or permission change that returns a valid, smaller catalog |
| 10 | **Hand-written betweenness** ([ADR 0009](../decisions/0009-deterministic-betweenness.md)) | Approve | About 70 lines of owned numerical code instead of a library call, for determinism and a 10x speed-up |
| 11 | **Do not store API definitions** ([ADR 0013](../decisions/0013-do-not-store-definitions.md)) | Approve | Old snapshots cannot be re-parsed after a parser fix |
| 12 | **Backstage's published agent skills** for plugin work | Read them at Slice 4, do not vendor | Third-party content that changes independently of the pinned release |
| 13 | **Push this branch?** | Decided: pushed on 2026-12-29 at the operator's request | §0 defaulted to local commits only; the session container is temporary |

## 2. Departures from the brief

| Brief | Departure | Where |
|---|---|---|
| §3.2 type exclusion | Excluded nodes stay in D as masked pass-through nodes | ADR 0010 |
| §3.2 relation table | New class `organisation`; cases for `dependsOn` targets; self-consumption rules; exclusion matches a configurable list of exact type names (only 1 of 250 public components is exactly `library`) | ADR 0014, 0016 |
| §3.3, §6 naming | "upper bound over declared dependencies" | ADR 0011 |
| §4.4 | Two fetch passes; zero entities is an error; collapse guard | ADR 0004 |
| §4.5, §5 | Id hashes canonical content only. Ingestion time, tool version and the raw entity are outside the hash. `spec.definition` is not stored. The type filter is analysis configuration, not snapshot content | ADR 0005, 0013 |
| §5 kinds | All entity refs are fetched (second pass) to judge dangling relations; only the listed kinds are stored | ADR 0004 |
| §6 determinism | Rounding to 12 digits applies before ranking; summation order, not rounding, gives identical bytes | ADR 0009 |
| §6, §7.1 | Fan-in and fan-out split into `direct` and `viaExcluded`; coupling label by `separated`; edges can carry `transit point` and `cluster coupling` only | ADR 0010, 0015 |
| §7 | Platform marking (addition) | ADR 0012 |
| §9 | `snapshot=` parameter on every endpoint; cursor returns `410` when its snapshot left memory; element cap and `truncated` on neighborhoods; limit of 50 removals per what-if | architecture §7 |
| §12.3 | Proposed early data check before Stage C (decision 1) | this packet |
| §14 `mise.toml` | Node 24, not the installed 22: Backstage 1.58 refuses 22 | STATUS |
| Appendix A | rustworkx-core is 0.18.1, not 0.17.x; no `NavItemBlueprint` in 1.58; proxy answers 404, not 405, to refused methods | studies |
| §12.1 Stage 0 | OpenSpec 2.5.0 and Beads 1.4.2 were installed and read, but initialized only in a scratch directory. `bd init` writes `AGENTS.md` and agent integration files and commits them; that belongs to Stages C and D | STATUS |

## 3. Open risks

Full register: [risks.md](../risks.md). The ones to weigh now:

- **R1** The catalog may be too sparse to rank. Decision 1 tests it.
- **R2** No evidence anywhere that structural metrics on declared data predict incident impact.
- **R4** "Upper bound" read as a guarantee.
- **R6** Restricted entities visible to all. Decision 2.
- **R7** Your Backstage version is unknown. Decision 3.

## 4. What was verified, and what was not

| Verified by running | Not verified |
|---|---|
| Catalog API behaviour on Backstage 1.58.0 with SQLite: pagination, token restrictions, drift, payloads at 10k | PostgreSQL-backed catalogs; more than 10k entities; your gateway |
| Every §6 metric on hand-computed graphs (11 tests); betweenness determinism; timings at 10k and 50k | Memory; timings on an unloaded machine; real catalog shape |
| Operation extraction on public definitions up to 14.7 MB and hostile inputs | Your definitions; fuzzing; the 10,000-operation cap |
| Proxy path end to end: GET 200, anonymous 401, other methods 404 | The plugin installed in a full app; Cytoscape inside a Backstage page |
| Rendering cost of Cytoscape and Sigma at 500 and 10k elements | Real GPU frame rates (software rendering only) |
| | Snapshot id stability across two ingests of a live backend |
| | axum, reqwest, clap, utoipa: chosen by convention, not spiked |

## 5. Independent review

A subagent with fresh context ([role](../../../.claude/agents/gate-reviewer.md)) reviewed all
deliverables against the brief. It re-ran the graph spike (11 of 11 tests pass, determinism
claim reproduced) and checked two sample files against the catalog study. It found every §13
question answered, every §4 decision with a priced ADR, and no §2 or §14 violation.

| Finding | Resolution |
|---|---|
| **B1** Contracting excluded nodes made edge ids collide | **Resolved.** ADR 0010 rewritten: pass-through and mask, no synthetic edges (the reviewer's alternative M1) |
| **B2** Coupling rule wrong when U has several islands | **Resolved.** ADR 0015 rewritten around `separated`, own island only |
| **B3** False cycle returned through `dependsOn` to an API | **Resolved.** ADR 0014 applies to every edge class |
| M1-M3 Contraction: missing alternative, m × n edges, false "direct", undefined order | Resolved by the same rewrite; order of operations stated in architecture §5 |
| M4 What-if on excluded entities | Resolved: masked nodes are removable; `404` and `400` cases defined |
| M5 Type filter inside the hash | Resolved: moved to analysis configuration, printed in every output |
| M6 Volatile fields inside the hash | Resolved: raw entity outside the hash. **Recorded** as R24: untested against a live backend |
| M7 Ties and thresholds on unrounded floats | Resolved in ADR 0009 |
| M8 Multi-provider APIs absent from the architecture | Resolved: finding kind, `throughMultiProviderApi`, ADR 0016 |
| M9 Multi-provider self-consumption still a cycle | Resolved in ADR 0014 rule 2 |
| M10 Coupling missed a node that shatters its island | Resolved by `separated`; bridge-to-edge mapping defined |
| M11 Stale STATUS | Resolved |
| M12 Cytoscape in Backstage unverified; compound nodes narrowed | Compound nodes restored to systems and domains. **Recorded** as R23 |
| m1, m2, m4-m8, m10, m11, m14 | Resolved in place |
| m3 Contracted self-loops | No longer applies |
| m9 `unresolved-placeholder` may be unreachable | Recorded in the parsing study: expected only from file input |
| m12 Token over plain HTTP | **Recorded** as R22 |
| m13 Platform marking undeclared | Listed above (decision 8, departures) |

The resolutions were not re-reviewed by a second independent pass.

## 6. Next, once you answer

Stage C (OpenSpec) and Stage D (Beads), then Gate 2. If the data check of decision 1 shows a
sparse catalog, I recommend specifying and building Slice 1 only, and deciding the rest on the
coverage report.
