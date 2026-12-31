---
title: Output documents
description: The JSON document of each command and route, its main fields, and the name of its schema in the OpenAPI document; and the manifest of an exported package.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Output documents

`--format json` prints one document per command. The full schema of each, with a description of
every field, is in [`openapi/target.openapi.json`](../../openapi/target.openapi.json), under
`components.schemas`. This page names the parts.

| Command | Route | Schema |
|---|---|---|
| `coverage` | `/api/v1/coverage` | `Envelope_Coverage` |
| `targets` | `/api/v1/targets` | `Envelope_TargetsPage`, over HTTP only: see [Targets](#targets) |
| `dossier` | `/api/v1/dossier` | `Dossier` |
| `whatif` | `/api/v1/whatif` | `Envelope_WhatIf` |
| `diff` | `/api/v1/snapshots/diff` | `DiffReport` |
| `proposal draft` | `/api/v1/proposal` | `Envelope_DraftAnswer` |
| | `/api/v1/proposal?id=` | `Envelope_StoredProposalAnswer` |
| `proposal status` | `/api/v1/proposals` | `Envelope_ProposalsReport` |
| | `/api/v1/proposal/package` | `VersionEnvelope_PackageAnswer` |
| | `/api/v1/results` | `VersionEnvelope_ResultsAnswer` |
| | `/api/v1/snapshots` | `Envelope_Vec_SnapshotEntry` |
| | `/api/v1/graph/overview` | `Envelope_Overview` |
| | `/api/v1/graph/neighborhood` | `Envelope_Neighborhood` |
| | `/api/v1/graph/path` | `Envelope_PathResult` |

## The envelope

`coverage`, `targets`, `whatif`, `proposal draft` and `proposal status` have the same four members:

| Member | Holds |
|---|---|
| `toolVersion` | the version that computed the document |
| `snapshot` | `id`, `firstIngestedAt`, `toolVersion`, `catalogUrl`, `kindsIngested`, `drift`; `lastSeenAt` over HTTP only |
| `analysis` | `excludedTypes`, `excludedCounts`, `thresholds`, `platformEntities` |
| `data` | the result |

The [package](#package) and the [results](#results) depend on no snapshot: `toolVersion` and `data`
alone.

In `snapshot`, `catalogUrl` and `toolVersion` are those of the first ingest of that content.

Lists that can be long are an exact `total` and a `sample`, or a list beside its `count`.

## Coverage

`data`: `entities`, `dependencyEdges`, `apis`, `relations`, `findings`, `attributes`,
`typeFilter`, `breakdown`. A share is a `count` and an `of`. The kinds of finding are in the
[glossary](glossary.md#finding-kinds).

## Targets

`data`: `query` (what was asked, as understood), `populations`, `excludedNodes`, `total`,
`matched`, `platform`, `labelCounts`, `targets`, `groups`. The command adds `edges`, the
dependency edges that carry a label, and prints every row. The route has no `edges`; it adds
`facets`, and `nextCursor` when another page follows.

A row of `targets`:

| Field | Holds |
|---|---|
| `ref`, `kind`, `type`, `name`, `title` | the entity |
| `owner`, `system`, `domain` | as declared, `null` when not |
| `platform` | whether the operator marked it |
| `blastRadius`, `exposure`, `fanIn`, `fanOut`, `depth`, `betweenness`, `sharing` | the [metrics](metrics.md) |
| `labels` | the [labels](labels.md) with their evidence |

## Dossier

A dossier has no `data`. Its ten sections are its members, always in this order:

| Member | Holds |
|---|---|
| `target` | the entity, what it does not declare, and the link to its page |
| `snapshot` | as in the envelope |
| `analysis` | as in the envelope, with `edgeLimit` and `neighborShareThreshold` |
| `why` | the labels with their evidence |
| `impact` | the dependents, direct and transitive, by kind, system, domain and owner; `qualifier` says upper bound |
| `exposure` | the dependencies, direct and transitive, and the shared resources among them |
| `surfaces` | the APIs with their operations, the resources and the edges to probe |
| `questions` | the investigation questions that have evidence |
| `unknowns` | what the catalog cannot tell about this target |
| `confidence` | `level`, and the four checks behind it |

The four checks: an owner is declared; a system is declared; every definition of its own or
provided APIs parsed; enough direct neighbours declare a dependency edge themselves
(`--neighbor-share`). `level` is `high` when none fails, `medium` when one does and `low` for two
or more.

`format=md` over HTTP returns Markdown, with the snapshot id in the header `X-Target-Snapshot`.

## What-if

`data`: `query`, `removed`, `impact`, `islands`, `cycles`, `blastRadius`, `labels`,
`betweenness`. Unless it was asked for, `betweenness` holds no value and says so.

## Diff

Members: `toolVersion`, `from`, `to` and `data`, which has `sameSnapshot`, `schemaVersion`,
`nodes`, `edges`, `definitions`, `findings` and `kindCounts`.

## Proposal draft

`target proposal draft --format json` prints [the envelope](#the-envelope), and
`/api/v1/proposal` answers the same document. `data`, when `outcome` is `draft`:

| Field | Holds |
|---|---|
| `outcome` | `draft` |
| `label` | the id of the label the draft is for |
| `otherLabels` | the ids of the other labels of the target that also give a draft |
| `digest` | the digest of the proposal |
| `proposal` | the [proposal](experiment-proposals.md), the document the YAML output holds: the schema `Proposal` |

When `outcome` is `refusal`:

| Field | Holds |
|---|---|
| `reason` | the [reason id](experiment-proposals.md#which-labels-give-a-draft) |
| `explanation` | the reason, in one or two sentences |
| `targetRef`, or `edgeId` | what was asked |
| `label` | the label the refusal is about, when it is about one |
| `ids` | the declared providers of the API, for `multi-provider-api`; empty for every other reason |

`snapshot.firstIngestedAt` is the age of the workload hints; the proposal holds no time. The YAML
output of a refusal is `data` alone; over HTTP a refusal is JSON whatever the format.

## Proposal status

`target proposal status --format json` prints [the envelope](#the-envelope), and
`/api/v1/proposals` answers the same document. Where nothing was ingested the command prints neither
`snapshot` nor `analysis`: `toolVersion` and `data` alone. `data`:

| Member | Holds |
|---|---|
| `proposals` | the stored proposals, sorted by id |
| `resultsWithoutProposal` | the results whose `proposalId` no listed proposal has |
| `duplicates` | the ids several files have: `id`, `files` |
| `unread` | the files that could not be read: `file`, `reasons` |
| `noDirectory` | over HTTP only, when no proposals directory is configured: a sentence that says so |

A row of `proposals`:

| Field | Holds |
|---|---|
| `file`, `id`, `digest`, `title`, `targetRef`, `labelId` | which proposal it is |
| `completeness` | `outcome`, `complete` or `incomplete`, and `reasons`, each a `field` and a `message` |
| `origin` | `outcome`, `current`, `changed`, `gone` or `unknown`; `proposalSnapshotId`; `servedSnapshotId`, absent without a snapshot; `differences`, each a `field`, the value in the `proposal`, the value `now` and an `explanation`; `notCompared`, the limit to show beside it |
| `results` | the results: those of this version first, then by file name. An empty list when there is none |

A result:

| Field | Holds |
|---|---|
| `file` | the name of the result file |
| `proposalId`, `proposalDigest` | the version that was run |
| `version` | `this`, or `another` when the digest is not the one of the stored file. Absent under `resultsWithoutProposal` |
| `reading` | `supports`, `contradicts` or `inconclusive` |
| `summary` | the reading in a sentence. It names the environment of the proposal for a result of this version |
| `explanation` | the sentences of the result file |
| `verdict` | as Litmus gave it |
| `time` | `kind`: `chaosEngine`, with `at`, or `notKnown` |
| `workloads` | the workloads Litmus says it selected, each a `kind` and a `name`, for a person to check. Empty when the file names none |

No member is a word for the whole proposal. The texts are those of the files, as they are: show them
as text.

## Stored proposal

`/api/v1/proposal?id=` answers [the envelope](#the-envelope). `data`: `file`, `digest`,
`completeness`, `origin` and `results`, as in a row of [the status](#proposal-status), and `proposal`,
the whole document.

## Results

`/api/v1/results`. `data`:

| Member | Holds |
|---|---|
| `proposalId` | the id asked |
| `results` | each a `file`, the `version` and the `summary` of [the status](#proposal-status), and `result`, the whole [result document](experiment-proposals.md#results): the schema `ExperimentResult`. In the order of the status |
| `noDirectory` | when no proposals directory is configured: a sentence that says so |

`version` is absent when no stored proposal is served under the id.

## Package

`/api/v1/proposal/package`. `data`, when `outcome` is `package`:

| Member | Holds |
|---|---|
| `proposalId`, `proposalDigest` | the version of the proposal the files are made from |
| `litmusVersion` | the version of Litmus they are for |
| `files` | the four files, by path: each a `path`, its `sha256` and its `text` |

When `outcome` is `refusal`:

| Member | Holds |
|---|---|
| `proposalId`, `proposalDigest` | the version of the proposal that is refused |
| `reason` | the [reason id](cli.md#target-proposal-export) of `target proposal export` |
| `explanation` | the reason in words |
| `reasons` | what it concerns: each a `field` of the proposal and a `message` |

## Proposal validation

`target proposal validate --format json`. No route returns it, and it is not in the OpenAPI
document.

| Member | Holds |
|---|---|
| `verdict` | `valid`, `invalid` or `unreadable` |
| `reasons` | each a `field`, the path in the file, empty for the whole of it, and a `message`. For a valid proposal, what is left to complete it; otherwise the reasons it is refused for, at most 100 and one last entry when there are more |
| `id`, `digest` | of a valid proposal only |
| `completeness` | `complete` or `incomplete`, of a valid proposal only |
| `approvalRequired`, `approval` | of a valid proposal only: what it declares, and the sentence that TARGET records no approval |

## Package manifest

`package.json`, one of the four files `target proposal export` writes
([The package](experiment-proposals.md#the-package)). It is not printed. The package route returns
it as the text of a file, so its members are not in the OpenAPI document. It is no Kubernetes resource.

| Member | Holds |
|---|---|
| `apiVersion`, `kind` | `target.internal/v1alpha1`, `LitmusPackage` |
| `proposalId`, `proposalDigest` | the id and the whole digest `target proposal validate` prints for the proposal |
| `toolVersion` | the version that wrote the package |
| `litmusVersion`, `litmusMode` | `3.33.0`, `operator` |
| `environment` | the environment the package was exported for: a name, which identifies no cluster |
| `files` | the three other files, by path: each a `path`, its `sha256`, and for the fault file the `source`, the address it was published at |

It holds no time, no approval and no hash of itself.
