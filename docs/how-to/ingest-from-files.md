---
title: Ingest from files
description: Store a snapshot from entity YAML or from a canonical graph file, without a network or a token.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Ingest from files

Store a snapshot without a network and without a token.

## Before you start

The `target` binary on your path ([Install and build](install-and-build.md)), and one of:

- entity YAML **as the catalog API returns it**, one entity per document, with its `relations`;
- a directory of such files;
- a canonical graph file, JSON with `nodes` and `edges`.

`catalog-info.yaml` files are not enough. Backstage computes `relations` from `spec` when it
processes them, and TARGET reads `relations` only: a component whose `spec` holds a
`dependsOn` and that has no `relations` is stored with no edge.

## Steps

1. Ingest a file or a directory:

   ```sh
   target ingest --from-file fixtures/backstage/shared-database --data-dir ./target-data
   ```

   ```text
   snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
   status: stored
   source: file
   data directory: ./target-data
   nodes: 23
   edges: 34
   findings: 2 (dangling 1, multi-provider-api 1)
   entities by kind: api 1, component 9, domain 1, group 6, resource 1, system 5
   kinds ingested: api, component, domain, group, resource, system, user
   drift: none seen
   ```

   Of a directory, every `.yaml` and `.yml` file directly in it is read; subdirectories are not.

2. To carry the graph of a snapshot to another place, take its content out and ingest that:

   ```sh
   id="$(cat ./target-data/latest)"
   jq .content "./target-data/snapshots/$id.json" > graph.json
   target ingest --from-file graph.json --data-dir ./other-data
   ```

   The id is the same: it is the hash of the content.

## Check it worked

`edges:` is not `0`. If it is, the files have no `relations`.

## What commonly goes wrong

| Message | Do |
|---|---|
| `is neither entity YAML nor a canonical graph file` | Give the entities themselves, one per YAML document, not a list inside one document |
| ``holds no `.yaml` or `.yml` file`` | Point at the directory that holds the files |
| `cannot be used with '--from-file <PATH>'` | Give one of `--catalog-url` and `--from-file`. With `TARGET_CATALOG_URL` in the environment, `--from-file` wins |

The size limits and the graph format: [The snapshot store](../reference/snapshot-store.md). How
Backstage makes `relations` from `spec`: [relation semantics](../explanation/studies/relation-semantics.md).
