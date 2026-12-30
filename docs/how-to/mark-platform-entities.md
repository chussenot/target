---
title: Mark platform entities
description: Mark the shared platform services everyone already knows, then hide them from the list or show them alone.
audience: users
status: active
updated: 2026-12-30
---

# Mark platform entities

Set aside the entities whose position surprises nobody.

## Before you start

The full refs of your platform entities, such as `resource:default/db`.

## Steps

1. Mark them. Repeat the flag, or separate the refs with commas:

   ```sh
   target targets --data-dir ./target-data --platform-entity resource:default/db
   ```

   The column "Platform" shows the mark.

2. Hide them, or show nothing else:

   ```sh
   target targets --data-dir ./target-data --platform-entity resource:default/db --platform hide
   target targets --data-dir ./target-data --platform-entity resource:default/db --platform only
   ```

3. Give the same `--platform-entity` to `target serve`. The HTTP API carries the mark and has
   no platform filter.

## Check it worked

```text
Platform entities:         resource:default/db (1 of the targets marked)
Filters:                   platform entities filtered out (1 filtered out)
```

The mark changes no value, no rank, no label and no order.

## What commonly goes wrong

A misspelt ref marks nothing, with exit status `0`. The header tells you:

```text
Platform entities:         resource:default/nope (0 of the targets marked); not a target of this snapshot: resource:default/nope
```

The options: [Command line](../reference/cli.md#analysis-configuration). Why a mark and not a lower
rank: [ADR 0012](../explanation/decisions/0012-ranking-without-score.md).
