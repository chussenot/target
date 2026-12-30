---
title: Gate 2
description: Decisions, departures, risks and the independent review for Stages C (OpenSpec) and D (Beads).
audience: maintainers
status: passed-by-instruction
updated: 2026-12-29
---

# Gate 2

**Outcome (2026-12-29): passed without a stop.** The operator's instruction after Gate 1 was to
continue and work through every bead in the order of the plan. The independent review therefore
stood in for the stop (brief §12.2): its findings are resolved or recorded below. Everything in
section 1 can still be overturned; each item says what it would cost.

## 1. Decisions taken that the operator may want to overturn

| # | Decision | Why | Cost of overturning |
|---|---|---|---|
| 1 | The data gate does not block Slice 2. It is bead `tgt-1.12`, open, for the operator | The instruction was to work through every bead | None: run coverage on the real catalog at any time; thresholds are configuration |
| 2 | The catalog URL left the snapshot id ([ADR 0005](../decisions/0005-snapshot-files.md), amendment) | The id depended on host and port; "same entities, same id" was untestable | Schema version bump |
| 3 | Threshold defaults: top 5 percent; fan-in, fan-out, transit and Potential SPOF floors of 5; `s` = 5 | Only `s` was in an ADR; floors keep small catalogs from labelling everything | Configuration only |
| 4 | Dossiers exist for entities only. A labelled edge is a surface in both endpoints' dossiers | The CLI and API take an entity ref | One more document type |
| 5 | Confidence is four pass/fail checks (owner, system, definitions parse, neighbors declare dependencies) | The brief gave examples, not a rule | Local to the dossier |
| 6 | Entity search is `q` on the targets endpoint, no new endpoint | Brief §9 lists no search endpoint | One endpoint |
| 7 | Status codes the architecture left open: 404 pinned snapshot not held, 410 stale cursor, 405 non-GET, 503 with `Retry-After` over the what-if bound, 503 before the first snapshot | Needed by the contract | Contract change |
| 8 | Every fixture carries one fixed island of model-exercising entities | Ranks depend on population size; a fixed island keeps expected values stable | Recompute expectations |

The full list of smaller settlements is in
[`design.md`](../../../openspec/changes/archive/2026-12-30-target-mvp/design.md), "Decisions settled while specifying".

## 2. Departures from the brief

| Brief | Departure | Reason |
|---|---|---|
| §12.2 stop at Gate 2 | No stop | Operator instruction |
| §12.3 data gate ends Slice 1 | Recorded as a bead, not blocking | Operator instruction; risk R25 |
| §12.1 "every bead traces to a spec requirement" | Beads cite the spec files and, in their verification, the scenarios; not each requirement by name | 143 requirements; the verification text names the scenario groups |
| §12.1 beads 1.1, 1.11, 5.1, 5.2, 5.4 | Cite no spec | Scaffolding, documentation and verification work |

## 3. Open risks

R25 (Slice 2 before the data gate) is new. R1, R23 and R24 are unchanged and are met by tasks
1.9, 4.1 and 1.10. See [risks.md](../risks.md).

## 4. Independent review

A fresh-context reviewer checked the specs, the plan and the beads against the brief and the
ADRs. It recomputed by hand every concrete value in the `graph-analytics` scenarios (blast
radius, exposure, depth, node and edge betweenness, cut points, bridges, `separated`, cycles,
islands, labels, what-if): **all correct**. It ran the spec validation, the ready queue and the
cycle check. The other seven specs were read, not executed.

| Id | Finding | Resolution |
|---|---|---|
| B1 | Slice 1 beads needed fixtures and commands that arrive in Slice 2 | Entity files of every shape fixture moved to task 1.3; analysis expectations stay in 2.1; scenarios that need `targets`, `whatif`, `dossier` are verified by 2.8 and 2.10; `generated-large` removed from coverage |
| M1 | Five HTTP endpoints listed without behavior | Seven requirements added to `http-api` |
| M2 | `catalogUrl` decision in no spec, and it contradicted file and API giving one id | ADR 0005 amended; specs and model updated |
| M3 | Missing blockers (1.7 on 1.3, 3.2 and 3.3 on 3.4, 5.1 on 5.2) | Added |
| M4 | Data gate not in the graph | Bead `tgt-1.12`; see decision 1 |
| M5 | No critical path; beads cite files, not requirements; 5.3 had no spec | Critical path and parallel work in `design.md`; a container requirement added to `http-api`; the rest recorded in section 2 |
| M6 | Five settled decisions missing from the specs | Applied |
| Minor | Wording ("fall back", "upper bound" without "over declared dependencies"), scenarios naming no fixture, undefined terms (consumers, edge rank population, pinned), formats, a contradiction in the visualization spec, implementation detail | Applied, except `catalog-ingestion` naming the catalog endpoint and page size: that is the external contract |
| Process | Implementation of bead 1.1 began before this packet existed | True. 1.1 is scaffolding and unaffected by the findings |

The resolutions were not re-reviewed by a second independent pass. The fixture shapes changed
(`library-pass-through` gained an API with two providers, one of them a library): task 2.1
recomputes the expected values and task 2.3 onward tests against them.

## Verified

- `openspec validate --all --strict` passes after the fixes.
- 45 beads; no dependency cycle; the ready queue holds Slice 1 work only.

## Not verified

- The revised `graph-analytics` values for `library-pass-through`, until task 2.1.
- Anything against the real catalog.
