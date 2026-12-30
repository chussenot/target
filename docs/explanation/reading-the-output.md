---
title: How to read what TARGET says
description: Why every output says declared, upper bound and Potential SPOF, why there is no score, and what the catalog cannot tell.
audience: everyone
status: active
updated: 2026-12-30
---

# How to read what TARGET says

The analysis is only as good as what the catalog declares, and the words of every output say so.

- **Declared.** Everything comes from the catalog. A dependency nobody declared is in no list
  and in no count.
- **Upper bound.** Every declared dependency is read as required: the catalog cannot say
  "either of these", nor tell a hard dependency from a soft one. A blast radius is therefore an
  upper bound over declared dependencies, and every output that shows one says so. Two
  declared chains from A to D are two ways the loss of D reaches A, and nothing else.
- **Potential SPOF.** A single catalog entity that many things require, across systems or
  owners. Replicas, failover and regions are invisible to the catalog: every dossier lists
  "Runtime redundancy" among its unknowns.
- **Coverage first.** In a sparsely filled catalog the entities that stand out are those whose
  teams maintain their descriptors ([brief](brief.md#8-catalog-coverage) §8). The coverage report
  shows how sparse it is; no validated threshold says how much is enough.
- **No score.** Each ranking dimension has its own column; the default order is by blast
  radius. No number combines them.
- `partOf` and `ownedBy` are attributes. They group and they name who to ask; they never
  create a path.
- Components of type `library` are excluded from the dependency projection by default, and
  every output states what was excluded. A chain that passes through one is kept.
- API operations are listed in a dossier as surfaces to probe. They have the position of their
  API and are not ranked against each other.
- The same snapshot, tool version and configuration give byte-identical output.

The rules are [brief](brief.md) §3 and the [ADRs](decisions/index.md): the wording of the upper
bound is [ADR 0011](decisions/0011-upper-bound-wording.md), the absence of a score
[ADR 0012](decisions/0012-ranking-without-score.md), the excluded types
[ADR 0010](decisions/0010-excluded-types-pass-through.md).

No source shows that structural metrics on declared data predict the impact of real
incidents ([risks](risks.md), R1 and R2).
