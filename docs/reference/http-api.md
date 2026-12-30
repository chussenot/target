---
title: HTTP API
description: "What target serve answers: the routes, the two tokens, the refresh, and where the contract is."
audience: users, contributors
status: active
updated: 2026-12-30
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
| `/api/v1/openapi.json` | the OpenAPI document of the service | bearer |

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

## The plugin

[`plugins/backstage-plugin-target`](../../plugins/backstage-plugin-target/README.md) is a
frontend plugin for the new frontend system of Backstage 1.58, with two views, Targets and
the Topology Explorer. It calls the service through the Backstage proxy, with `GET` only, and
never holds the token: the proxy adds it on the server. Its README has the proxy
configuration. The package is private to this repository and is published to no registry.
`mise run e2e` drives both views in Chromium through the proxy against a real `target serve`.

Its extensions and routes: [The Backstage plugin](plugin.md). Requests to try by hand:
[Query the API with curl](../how-to/query-the-api.md). The problem types:
[Troubleshoot](../how-to/troubleshoot.md#the-api-answers-a-problem).
