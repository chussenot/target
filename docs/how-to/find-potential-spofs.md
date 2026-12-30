---
title: Find the Potential SPOFs
description: List the targets labelled Potential SPOF, read the evidence of each, and choose which to investigate first.
audience: users
status: active
updated: 2026-12-30
---

# Find the Potential SPOFs

List the single entities that many others are declared to require.

## Before you start

A snapshot whose [coverage report](read-a-coverage-report.md) you have read.

## Steps

1. Look at how many targets carry each label. The table is at the top of the output:

   ```sh
   target targets --data-dir ./target-data --format md | sed -n '/^## Labels/,/^## /p'
   ```

   If "Potential SPOF" marks a large share of the catalog,
   [tune the thresholds](tune-label-thresholds.md) first.

2. Keep the targets that carry the label:

   ```sh
   target targets --data-dir ./target-data --label potential-spof
   ```

   On the fixture `shared-database` one of the 10 targets is left: `resource:default/db`, with
   a blast radius of 5 (upper bound over declared dependencies), 4 dependent systems and
   4 dependent owners.

3. Read "Label evidence" under the table. It gives the value, the floor it was compared with,
   and the systems and owners among the dependents.

4. Sort by another dimension to choose where to begin, for example by how many teams are
   concerned:

   ```sh
   target targets --data-dir ./target-data --label potential-spof --sort dependent-owners
   ```

5. Open the dossier of the first one: [Write the dossier of a target](write-a-dossier.md).

## Check it worked

The line `Filters:` of the output names the label, and "Targets (N)" gives the number kept.

## What commonly goes wrong

- **The first rows are platform services everyone knows.**
  [Mark them](mark-platform-entities.md) and hide them.
- **The label is read as a verdict.** The catalog cannot show replicas. What the label says and
  does not say: [How to read what TARGET says](../explanation/reading-the-output.md).

The rule of the label: [Labels](../reference/labels.md).
