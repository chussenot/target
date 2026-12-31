---
title: How to read what TARGET says
description: Why every output says declared, upper bound and Potential SPOF, why there is no score, what the catalog cannot tell, and how to read the draft of an experiment proposal and the status of a stored one.
audience: everyone
status: active
updated: 2026-12-31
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

## The status of a stored proposal

`target proposal status` gives three facts and no conclusion. They are read from three places, and each
can move without the others.

- **The three are not steps.** A complete proposal can have an origin that changed, and a result can be
  of a version that is no longer the one stored. TARGET does not know whether anybody agreed to a
  proposal or ran it: it knows a file, a snapshot and the results that were attached.
- **`current` is about the label.** The Kubernetes annotations the proposal copied are not compared: the
  namespace may have moved. Read them again before an export.
- **`changed` is a reason to read the differences, not to discard the proposal.** A label that is gone or
  a blast radius (an upper bound) that moved is about the target. A rank or a population that moved may
  be about the rest of the catalog: with `fan-in-hub`, one component added anywhere, with no declared
  dependency on the target, is enough: the population was 19 in the proposal and is 20 now. On a living
  catalog that is the usual case for `fan-in-hub` and `transit-point`, and
  whether the two should count is still to be settled ([risks](risks.md), R60).
- **A result is one observation.** `supports` and `contradicts` are about one hypothesis, one run and one
  environment. `contradicts` says that a probe failed during the run and not why. Neither touches the
  label: a "Potential SPOF" is a reading of what the catalog declares, and a run does not change what it
  declares.
- **`supports` is about continuity of service, not about a second pod.** It says that no check failed. A
  workload of one pod whose replacement answers in time gives the same file, and a short outage can fall
  between two checks ([risks](risks.md), R61). How many pods were ready is known only to whoever counted
  them before the start.
- **A result of another version stays visible.** A changed title is enough to make one. Compare the two
  versions of the file before you decide that the run still speaks of the one stored.

What each value means: [Experiment proposals](../reference/experiment-proposals.md#the-three-facts).

## Where the rules come from

The rules are [brief](brief.md) §3 and the [ADRs](decisions/index.md): the wording of the upper
bound is [ADR 0011](decisions/0011-upper-bound-wording.md), the absence of a score
[ADR 0012](decisions/0012-ranking-without-score.md), the excluded types
[ADR 0010](decisions/0010-excluded-types-pass-through.md).

No source shows that structural metrics on declared data predict the impact of real
incidents ([risks](risks.md), R1 and R2).
