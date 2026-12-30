---
title: "ADR 0016: Relation mapping beyond the five pairs"
description: "Extends brief §3.2 with cases the built-in processor really emits."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0016: Relation mapping beyond the five pairs

## Context

[Relation semantics study](../studies/relation-semantics.md). The §3.2 table leaves these open.

## Decision

| Case | Handling |
|---|---|
| `memberOf`/`hasMember`, `childOf`/`parentOf` | Class `organisation`. Recognized, not stored as edges, never in D, **not** reported as `unknown` |
| `dependsOn` → Component | `technical` |
| `dependsOn` → Resource | `infrastructure` |
| `dependsOn` → API | `technical`, in D, declared name kept. Coverage counts it (`dependsOn-api`): the author probably meant `consumesApi` |
| `dependsOn` → Group, User, System, Domain or an ignored kind | No D edge. Coverage finding `dependsOn-non-dependency-target` |
| Self-relation | Dropped from D and U, coverage finding `self-relation` |
| `partOf` Component → Component (`subcomponentOf`) | `containment`, never a path; kept distinct from system membership by target kind |
| Relation to a ref absent from pass 2 | Coverage finding `dangling`, with the note that the target may have failed catalog processing |
| Provenance | Declaring entity derived from `spec` (normalized refs). When it cannot be derived: `declared-by: unknown` |
| API with several providers | Finding `multi-provider-api`. Each `api-provision` edge is kept and read as required (§3.3). Dossiers and what-if results that cross such an API say so |
| Excluded component types | Configurable list of exact type names, default `["library"]`. Coverage prints every component type with its count so the operator can extend it |

## Alternatives

| Option | Price |
|---|---|
| Table above (chosen) | More rules to specify and fixture |
| Brief as written | Every User and Group relation lands in `unknown`, hiding real unknown relation types |
| Treat `dependsOn` → API as `api-consumption` | Rewrites what the author declared; loses the signal that descriptors are inconsistent |
