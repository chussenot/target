---
title: HTTP API
description: "What target serve answers: the routes, their parameters, the tokens, the refresh, and where the contract is."
audience: users, contributors
status: active
updated: 2026-12-31
---

# HTTP API

`target serve` is the same analysis as the commands, over HTTP. The JSON a command prints is
the document the matching route serves.

## Contract

The contract is [`openapi/target.openapi.json`](../../openapi/target.openapi.json), generated
from the handlers and checked against them by `mise run check`. A running service answers the
same document at `/api/v1/openapi.json`. The rules that hold for every route (envelope, snapshot
pinning, pagination, sorting, errors): [Architecture](../explanation/architecture.md#7-api-contract) §7.

## Routes

The service answers `GET` only.

| Route | Answers | Token |
|---|---|---|
| `/healthz` | liveness | none |
| `/readyz` | readiness: `503` until a snapshot is served | none |
| `/api/v1/snapshots` | the snapshots of the data directory | bearer |
| `/api/v1/snapshots/diff` | the diff of two stored snapshots | bearer |
| `/api/v1/coverage` | the coverage report of a snapshot | bearer |
| `/api/v1/targets` | the targets of a snapshot, one page of rows at a time | bearer |
| `/api/v1/dossier` | the dossier of one target | bearer |
| `/api/v1/whatif` | what removing nodes and declared dependency edges changes | bearer |
| `/api/v1/graph/overview` | the dependency projection aggregated by system and by domain | bearer |
| `/api/v1/graph/neighborhood` | the neighbourhood of one node of the dependency projection | bearer |
| `/api/v1/graph/path` | the shortest declared dependency path from one node to another | bearer |
| `/api/v1/proposal` | the [draft of an experiment proposal](experiment-proposals.md) for one target, or the refusal; or one stored proposal | bearer |
| `/api/v1/proposal/package` | the [package](experiment-proposals.md#the-package) of a complete stored proposal, or the refusal | bearer |
| `/api/v1/proposals` | the stored proposals, each with its [three facts](experiment-proposals.md#the-three-facts) | bearer |
| `/api/v1/results` | the [results](experiment-proposals.md#results) of one proposal | bearer |
| `/api/v1/openapi.json` | the OpenAPI document of the service | bearer |

## Parameters

All are query parameters. One the service does not know is ignored, not refused.

| Route | Parameter | Takes |
|---|---|---|
| every one but the diff, the package, the results and `/api/v1/openapi.json` | `snapshot` | the id of the snapshot to answer from, 64 digits, never `latest`: the one served, by default, or the one served before |
| `/api/v1/snapshots/diff` | `from`, `to` | two ids of the data directory. Required |
| `/api/v1/targets` | `sort` | a [dimension](metrics.md), smallest first; with a leading `-`, greatest first. `-blast-radius` by default |
| | `kind`, `system`, `domain`, `owner`, `label` | the filters of [`target targets`](cli.md#target-targets); repeatable |
| | `q` | a text the name or the title holds, in any case; 128 characters at most |
| | `limit` | the rows of a page: 1 to 500, 50 by default |
| | `cursor` | the `data.nextCursor` of the page before, with the same `sort` and filters |
| `/api/v1/dossier` | `ref` | the entity ref of the target. Required |
| | `format` | `json`, by default, or `md` |
| | `listLimit` | the items of each list: 1 to 500, 20 by default. The count beside a cut list stays exact |
| `/api/v1/whatif` | `remove`, `removeEdge` | an entity ref; an edge id, `source class target`. Repeatable, 1 to 50 together |
| | `recomputeBetweenness` | `false` by default |
| `/api/v1/graph/neighborhood` | `ref` | the entity ref of the centre. Required |
| | `depth` | 1 to 3, 1 by default |
| | `direction` | `dependents`, `dependencies` or `both`, the default |
| | `classes` | the [edge classes](glossary.md#edge-classes) to follow: the four of projection D, by default |
| | `limit` | the elements returned, nodes plus edges: 1 to 500, 500 by default. The centre is always one of them; `truncated` and each `hiddenNeighbors` stay exact |
| `/api/v1/graph/path` | `from`, `to` | the entity ref that requires, and the one required. Required |
| `/api/v1/proposal` | `ref`, `edge`, `id` | an entity ref; an edge id, `source class target`; the id of a stored proposal. Exactly one of the three, once |
| | `label` | the [label](labels.md) the draft is for; without it, the one [`target proposal draft`](cli.md#target-proposal-draft) chooses |
| | `format` | `json`, by default, or `yaml` |
| `/api/v1/proposal/package` | `id` | the id of a stored proposal. Required |
| `/api/v1/proposals` | `ref` | the entity ref of a target: only the proposals about it. The other lists stay whole |
| `/api/v1/results` | `proposal` | the id of a proposal. Required. One that no result names gives an empty list |

A draft that is refused is an answer, `200` with `data.outcome` `refusal`, and always JSON. With
`format=yaml` a draft is the proposal alone, as `application/yaml`. The header `X-Target-Snapshot`
names its snapshot to a direct client; the Backstage proxy removes it, and the proposal holds the
same id in `origin.snapshotId`. For `id` the body is the stored proposal, and the header names the
snapshot that answered.

`target dossier --format json` prints whole lists: `listLimit` is of the HTTP API only.

## Stored proposals

The service reads the [proposals directory](experiment-proposals.md#the-proposals-directory) its
operator names with [`--proposals-dir`](cli.md#target-serve), whole, at each request for a stored
proposal, a package or a result: a file added or changed is seen without a restart. It never writes
in it.

| When | Answer |
|---|---|
| no directory is configured | `proposals` and `results` give empty lists and say so in `data.noDirectory`; `proposal?id=` and `proposal/package` give `404`; drafts are answered |
| the directory cannot be read | `500`, with the reason in the log; drafts are answered |
| a file cannot be read | it is under `unread` in `proposals`, with its reasons, and breaks no other |
| several files have the id | `404`: none of them is served. `proposals` lists them under `duplicates` |

To bring the directory to a service on Kubernetes:
[Bring a proposals directory to the service](../how-to/bring-a-proposals-directory-to-the-service.md).

The package holds the bytes `target proposal export` writes for the same file and the same allowed
environments, as text in one JSON document
([ADR 0028](../explanation/decisions/0028-package-as-one-json-document.md)). A refused one is an
answer, `200` with `data.outcome` `refusal`. The environments are those of
[`--allow-environment`](cli.md#target-serve), none by default: a request cannot name or add one. The
service talks to no cluster.

The package and the results depend on no snapshot, and name none.

## Access

`/healthz` and `/readyz` need no token. Everything under `/api/v1` needs the bearer token of
`TARGET_API_TOKEN`, sent as `Authorization: Bearer <token>`; the token has no flag. Without a
token the service listens on loopback only, and refuses to start on any other address.

Every signed-in Backstage user sees the whole graph
([ADR 0008](../explanation/decisions/0008-service-token-visibility.md)). The other controls:
[Architecture](../explanation/architecture.md#8-security-model) §8.

## Refresh

With a catalog URL the service reads the catalog again on an interval and keeps the previous
snapshot when a refresh fails, reads nothing, or collapses. Without one it serves the data
directory as it is. The options: [Command line](cli.md#target-serve).

## Clients

Requests to try by hand: [Query the API with curl](../how-to/query-the-api.md). The page in
Backstage: [The Backstage plugin](plugin.md). The documents: [Output documents](output-documents.md).
The refusals: [Troubleshoot](../how-to/troubleshoot.md#the-api-answers-a-problem).
