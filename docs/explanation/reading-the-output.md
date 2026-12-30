---
title: How to read what TARGET says
description: Why every output says declared, upper bound and Potential SPOF, why there is no score, what the catalog cannot tell, and how to read the draft of an experiment proposal.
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

## A draft of an experiment proposal

`target proposal draft` turns a label into a question that an experiment can answer. It answers
nothing itself.

- **The hypothesis is a template.** "Keeps answering while one of its pods is deleted" is written
  for every target. The numbers beside it are the evidence of the label: they say why the target
  is worth the question, and not what the answer will be.
- **A draft is incomplete on purpose.** The environment, the workload kind, the service account and
  the probe URL are in no catalog. They are written as `missing`, with the reason, and a person
  supplies them.
- **`declared` is not checked.** A namespace or a selector marked `declared` is the text of an
  annotation, as old as the first ingest of the snapshot. Nobody asked a cluster whether it selects
  anything. An annotation that changed since, and nothing else with it, does not show.
- **`inferred` is a guess, kept apart from the values.** The name of the entity is offered as a
  selector because Backstage would try it. It is a suggestion to confirm.
- **A refusal is an answer.** A label can be true and still give no pod to delete: a cycle, a
  dependency edge, an API with several declared providers, a Resource nothing says is run as pods.

Which labels give a draft, the reason ids and the rule of each hint:
[Experiment proposals](../reference/experiment-proposals.md#drafts). Why hints are read this way:
[ADR 0024](decisions/0024-workload-hints-from-raw.md).

## Where the rules come from

The rules are [brief](brief.md) §3 and the [ADRs](decisions/index.md): the wording of the upper
bound is [ADR 0011](decisions/0011-upper-bound-wording.md), the absence of a score
[ADR 0012](decisions/0012-ranking-without-score.md), the excluded types
[ADR 0010](decisions/0010-excluded-types-pass-through.md).

No source shows that structural metrics on declared data predict the impact of real
incidents ([risks](risks.md), R1 and R2).
