---
title: The Backstage plugin
description: The extensions, routes, address parameters and proxy entry of the TARGET plugin, and what the browser receives.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# The Backstage plugin

| | |
|---|---|
| Package | `@internal/backstage-plugin-target`, private, on no registry |
| Plugin id | `target` |
| Frontend system | the new one, Backstage 1.58 |
| Backend | none: the Backstage proxy. The [tools for agents](agent-tools.md) are another package, with the same plugin id |

## Extensions

| Id | Address | Is |
|---|---|---|
| `page:target` | `/target` | the page and its navigation entry, "TARGET"; opens the Targets view |
| `sub-page:target/targets` | `/target/targets` | the Targets view, with the dossier and the what-if |
| `sub-page:target/explorer` | `/target/explorer` | the Topology Explorer |
| `api:target` | | the client of the HTTP API |

## Address parameters

| Parameter | On | Holds |
|---|---|---|
| `ref` | `/target/targets` | the target whose dossier is open |
| `ref` | `/target/explorer` | the entity the graph is centred on |
| `snapshot` | `/target/explorer` | the id of the snapshot to stay on |

## The Experiments section

Last in the dossier panel, for the selected target, on the snapshot of the view. It is loaded from
[`/api/v1/proposal`](http-api.md#routes) and leaves the dossier above as it is.

| Block | Shows | Built |
|---|---|---|
| Draft | the label it is for and the other labels that give one; the hypothesis, the fault and the observation; each fact with its value, its [source](experiment-proposals.md#the-four-sources) and its evidence; the first ingest time of the snapshot, which is the age of the declared facts; the suggestions, apart from the values; what blocks an export | yes |
| YAML | the bytes the API gives with `format=yaml`, to copy, and a link to the how-to | yes |
| Refusal | that no experiment is proposed, the reason in words and its id. It is an answer, not an error | yes |
| Stored proposals | those of the target, each with completeness, origin and results side by side; or that no proposals directory is configured | yes |
| Package | for a complete stored proposal, its files as text, to download one by one; or the refusal | yes |
| Results | each result in a block of its own: the reading, the verdict of Litmus, the probes, the time, and whether it was made for this version of the proposal | yes |

- The controls select a label, expand a block, copy a text, download a file, open the how-to or read again.
  None saves, completes, approves, applies or starts anything: a draft is
  [completed in a file](../how-to/complete-a-draft-and-store-it.md), outside the plugin.
- A result changes no label, no rank and no blast radius, in the panel or in the table.
- Every text of a proposal is shown as characters, never as HTML, and the URL of a probe is no link.
- In front of a service older than the plugin, the section says that the service has no such route.

## Links to other plugins

| Route | Default target |
|---|---|
| `catalogEntity` | `catalog.catalogEntity`, the page of an entity |
| `catalogGraph` | `catalog-graph.catalogGraph`; without that plugin there is no link |

## Proxy entry

The plugin has no configuration of its own. It calls the proxy endpoint `/target`, a fixed name:

| Key under `proxy.endpoints.'/target'` | Value |
|---|---|
| `target` | the address of `target serve` |
| `credentials` | `require`: signed-in users only |
| `allowedMethods` | `['GET']` |
| `headers.Authorization` | `Bearer ${TARGET_API_TOKEN}`, from the environment of the Backstage backend |

## What the browser receives

The answers of the API, and nothing of the token: the proxy adds it on the server. The requests
carry the user's Backstage credentials and are `GET` only.

Three statuses come from the proxy, not from TARGET, and have no problem document:

| Status | When |
|---|---|
| `401` | the request carries no Backstage credential |
| `404` | the method is not `GET` |
| `504` | nothing answers at the address of `target serve` |

To install it: [Install the plugin in your Backstage](../how-to/install-the-plugin.md). Its source
and how to work on it: [its README](../../plugins/backstage-plugin-target/README.md). Why a
frontend plugin and the proxy: [ADR 0003](../explanation/decisions/0003-plugin-and-proxy.md).
