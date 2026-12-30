---
title: Compare two snapshots
description: List the entities, edges, API records and findings that were added, removed or changed between two snapshots.
audience: users
status: active
updated: 2026-12-30
---

# Compare two snapshots

Find out what changed in the catalog between two ingests.

## Before you start

Two snapshots. Find their ids: [Choose a snapshot](choose-a-snapshot.md).

## Steps

1. Give the older one first:

   ```sh
   target diff ed5eeb270d123fdbbe939dbd0c4378097d717aac2d9d4701c6837718c7260797 latest \
     --data-dir ./target-data
   ```

   Each side is a full id, `latest`, or the path of a snapshot file.

2. Read the summary. From the fixture `linear-chain` to the fixture `diamond`:

   ```text
   Records                 Added  Removed  Changed
   ----------------------  -----  -------  -------
   Nodes                       2        2        4
   Edges                      11       10        0
   API definition records      0        0        0
   Findings                    0        0        -
   ```

3. Read the lists below it. A changed record names the fields that differ:

   ```text
   - component:default/a: owner, system
   ```

## Check it worked

"Snapshot A (from)" and "Snapshot B (to)" show the two ids and their dates. Two equal ids mean
the catalog did not change: `.data.sameSnapshot` is `true` in the JSON.

## What commonly goes wrong

- **`no snapshot matches`.** The id is abbreviated, or retention removed the file.
- **You expected ranks or labels.** The diff compares what the catalog declares and analyses
  neither side. Run `target targets --snapshot <id>` on each.

The command: [`target diff`](../reference/cli.md#target-diff). The fields of the JSON:
[Output documents](../reference/output-documents.md#diff). Why the id changes with the content
only: [ADR 0005](../explanation/decisions/0005-snapshot-files.md).
