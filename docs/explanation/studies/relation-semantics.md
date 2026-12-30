---
title: "Spike 2: Relation semantics"
description: Relation types, pair completeness, dangling and multi-provider relations, subcomponentOf and relation density on Backstage 1.58.0.
audience: contributors
status: complete
updated: 2026-12-29
---

# Spike 2: Relation semantics

## Question

Which relation types exist beyond the five pairs of brief §3.2, how complete are the pairs, what does a
dangling relation look like, how do `subcomponentOf` and multi-provider APIs appear, and how dense are
relations in public catalogs (brief §13.2)?

## Method

Same backend as [spike 1](catalog-api.md): hand-made edge cases (`probe_semantics.py`, output in
`samples/semantics-cases.txt`), the v1.58.0 example catalog, the 10k generated catalog, and the source
of `BuiltinKindsEntityProcessor` and `catalog-model` relations. Density: `density.py`.

## Evidence

Backstage 1.58.0 (tag commit `ea7e5d28`), `plugin-catalog-backend` 4.1.0, `catalog-model` 1.10.4.
[Well-known relations](https://backstage.io/docs/features/software-catalog/well-known-relations).

Relation pairs emitted by the built-in processor:

| Pair | Declared by | In brief §3.2 |
|---|---|---|
| `ownedBy`/`ownerOf` | `spec.owner` | yes |
| `dependsOn`/`dependencyOf` | `spec.dependsOn`, `spec.dependencyOf` (Component, Resource) | yes |
| `providesApi`/`apiProvidedBy` | `spec.providesApis` | yes |
| `consumesApi`/`apiConsumedBy` | `spec.consumesApis` | yes |
| `partOf`/`hasPart` | `spec.system`, `spec.subcomponentOf`, `spec.domain`, `spec.subdomainOf` | yes |
| `memberOf`/`hasMember` | `spec.memberOf`, `spec.members` | **no** |
| `childOf`/`parentOf` | `spec.parent`, `spec.children` | **no** |

Density in public catalogs:

| Catalog | Components | Declaring `dependsOn` or `consumesApis` | Declaring a system | With owner |
|---|---|---|---|---|
| Backstage example entities (loaded) | 13 | 3 (23%) | 7 (54%) | 13 (100%) |
| backstage/backstage own `catalog-info.yaml` files (parsed, not loaded) | 250 | 0 (0%) | 0 (0%) | 250 (100%) |

In the loaded examples only 5 declared dependency-projection edges resolve (1 `dependsOn`, 1 consume,
3 provide), and 2 of 13 components have a resolved outgoing `dependsOn` or `consumesApi`. The examples
are a showcase, not a real organisation, so neither figure predicts the operator's catalog.

## Answer

**Pairs are complete exactly when both ends exist.** The processor emits both directions from whichever
side declares. Declaring both sides yields one relation each way, not two. In the 10k catalog, 9,361
`dependsOn` against 9,341 `dependencyOf` differ by exactly the 20 injected dangling targets.

**Dangling relation.** The source keeps the forward entry, such as `dependsOn resource:default/missing-db`;
no inverse appears because there is no entity to carry it. Nothing flags it. The same holds for an owner
that does not exist (`group:default/nobody` appears as a normal `ownedBy`).

**`subcomponentOf`** is emitted as `partOf`/`hasPart` between two Components. It is indistinguishable by
type from system membership; only the target kind (or `spec`) separates them.

**Several providers.** The API lists one `apiProvidedBy` per provider. Nothing marks the ambiguity.

**Targets are loosely typed.** `dependsOn` accepted an API and a Group as targets, which gives the API a
`dependencyOf`. A component depending on **itself** is emitted. A component that both provides and
consumes one API is accepted.

**Declaration errors are not local.** A `dependsOn` entry without a kind prefix, or an unrecognized kind,
keeps the whole entity out of the catalog, along with all its relations.

**Custom and newer types.** Types are open strings: custom processors can emit any. 1.58.0 also ships an
`AiResource` kind that declares `dependsOn`; without its module the example entities were rejected here.

**Provenance.** A relation does not say which entity declared it.

## Confidence

High for built-in behaviour, which was run and read in source. Low for density as a predictor. Not
verified: `AiResource` relations with its module enabled, third-party processors' relation types,
cross-namespace duplicates differing only in case, and how a previously valid entity behaves after a
later invalid edit.

## Effect on the design

1. **`memberOf`/`hasMember` and `childOf`/`parentOf` would be class `unknown`** under §3.2 and flood
   coverage (every User). Recommendation: add an `organisation` class, never in D, not reported as unknown.
2. **Dangling must be decided against all fetched entities, before kind filtering.** A target of an
   ignored kind (Group, AiResource) exists and is not dangling. Report it separately.
3. **`dependsOn` can target an API, Group or System.** §3.2's rule needs a case for each: recommend
   `technical` for API targets (keeping the declared name), and no D edge for Group or System targets,
   counted by coverage.
4. **Self-edges and two-node cycles are legitimate input.** Provide plus consume of the same API creates
   component → API → component in D, so §6 "cycles" will report it. Recommend keeping the edges and
   labelling that pattern separately, or excluding self-consumption from cycle findings; decide in an ADR.
   Drop self-loops from metrics and report them in coverage.
5. **Provenance (§5)** must come from `spec` (normalized with default kind and namespace), matching
   `dependsOn` on the source or `dependencyOf` on the target. Fall back to "unknown" for processor-emitted
   relations.
6. **`library` exclusion is weaker than §3.2 assumes.** Backstage's own catalog uses types such as
   `backstage-web-library`; only 1 of 250 is exactly `library`. Keep the list configurable, and have
   coverage print every component type so the operator can extend it.
7. **Sparse catalogs are realistic.** A 250-component catalog with full ownership and no dependencies
   exists in public. The §12.3 data gate is warranted, and coverage must be judged on dependency edges,
   not on owner completeness.
