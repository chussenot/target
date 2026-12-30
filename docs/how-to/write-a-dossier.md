---
title: Write the dossier of a target
description: Produce the dossier of one entity as text, Markdown or JSON, with a link to its Backstage page.
audience: users
status: active
updated: 2026-12-30
---

# Write the dossier of a target

Produce the page you hand to the person who investigates.

## Before you start

The ref of a Component, an API or a Resource of your snapshot. `target targets` lists them.

## Steps

1. Read it in the terminal:

   ```sh
   target dossier resource:default/db --data-dir ./target-data
   ```

   The case does not matter, and the namespace `default` may be left out: `resource:db`. The
   kind may not.

2. Write it as Markdown, with a link to the entity page of your Backstage:

   ```sh
   target dossier resource:default/db --data-dir ./target-data --format md \
     --app-base-url https://backstage.example.com > db.md
   ```

   The link is `https://backstage.example.com/catalog/default/resource/db`. Set
   `TARGET_APP_BASE_URL` to have it every time.

3. Shorten or lengthen the lists. 20 items of each are shown; `0` shows them all:

   ```sh
   target dossier resource:default/db --data-dir ./target-data --format md --list-limit 2
   ```

   ```text
   - **Direct dependents:** 4: `component:default/o1`, `component:default/o2` and 2 more
   ```

## Check it worked

The file starts with the title "TARGET dossier" and the ref, and has ten sections, the last one
"Confidence". Read "Unknowns" and "Confidence" before you pass it on: confidence describes how
complete the catalog is around the target, not how likely a failure is.

## What commonly goes wrong

| Message | Do |
|---|---|
| `is not an entity of the snapshot` | Write the kind in the ref; check that you read the right snapshot |
| `` `library` is an excluded type `` | It is never a target. [Change the exclusion](exclude-component-types.md) if you need it |
| `is a Group, and a Group is not a target` | Give a Component, an API or a Resource |

What each section holds: [Output documents](../reference/output-documents.md#dossier). Why it
lists unknowns: [How to read what TARGET says](../explanation/reading-the-output.md).
