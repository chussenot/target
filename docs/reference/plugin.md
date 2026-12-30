---
title: The Backstage plugin
description: The extensions, routes, address parameters and proxy entry of the TARGET plugin, and what the browser receives.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# The Backstage plugin

| | |
|---|---|
| Package | `@internal/backstage-plugin-target`, private, on no registry |
| Plugin id | `target` |
| Frontend system | the new one, Backstage 1.58 |
| Backend | none: the Backstage proxy |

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
