---
title: Find the Potential SPOFs
description: List the targets labelled Potential SPOF, read the evidence of each, and choose which to investigate first.
audience: users
status: active
updated: 2027-01-01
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

6. Check the declared relation the label may rest on. In "Dependency edges" of the dossier, take the first row whose side is
   `requires the target`, and withdraw it in a what-if. The edge is written with commas:

   ```sh
   target whatif --data-dir ./target-data \
     --remove-edge component:default/o1,infrastructure,resource:default/db
   ```

   On `shared-database` the blast radius goes from 5 to 4 (upper bound), and "Labels gained and lost" shows that "Potential SPOF" is lost.
   Ask the owner of the source, `component:default/o1`, whether the relation is right before you plan anything on this target.

## Check it worked

The line `Filters:` of the output names the label, and "Targets (N)" gives the number kept.

## What commonly goes wrong

- **The label rests on one declared relation, and that relation is wrong.** On the one real catalog measured, 240 of 344 targets lose the label
  when one relation is withdrawn, and step 6 finds it for 207 of them. A label that stays after step 6 can still rest on another relation
  ([label stability](../explanation/studies/label-stability.md)).
- **The first rows are platform services everyone knows.**
  [Mark them](mark-platform-entities.md) and hide them.
- **The label is read as a verdict.** The catalog cannot show replicas. What the label says and
  does not say: [How to read what TARGET says](../explanation/reading-the-output.md).

The rule of the label: [Labels](../reference/labels.md).
