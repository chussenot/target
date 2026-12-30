---
title: Read a coverage report
description: Print the coverage report of a snapshot, read its lines in a useful order, and decide whether the catalog supports the analysis.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Read a coverage report

Find out how much the catalog declares, before you read any target.

## Before you start

A snapshot: [from Backstage](ingest-from-backstage.md) or [from files](ingest-from-files.md).

## Steps

1. Write the report:

   ```sh
   target coverage --data-dir ./target-data --format md > coverage.md
   ```

   It holds entity names and owners: treat it as internal.

2. Read "Declared dependency edges" first. On the fixture `shared-database`:

   ```text
   Components in scope (type not excluded)                             8
   Components with at least one outgoing dependency edge  5 of 8 (62.5%)
   Components with at least one incoming dependency edge  6 of 8 (75.0%)
   Components with no dependency edge                                  1
   ```

   The fewer components declare an outgoing edge, the more the ranking shows who fills in the
   catalog, and not the architecture ([brief](../explanation/brief.md#8-catalog-coverage) §8).

3. Read the declared component types. A type that is not a deployed unit, such as
   `documentation`, belongs in the exclusion:
   [Exclude component types](exclude-component-types.md).

4. Read "APIs". An API with no declared provider ends the chain that goes through it. One with
   several is ambiguous: every provider is read as required.

5. Read "Findings". `dangling` names each relation toward an entity the catalog does not hold,
   and is a defect to hand to the owner of the subject:

   ```text
   - component:default/extra-svc: dependsOn component:default/extra-missing: no such entity in the catalog; the target may have failed catalog processing
   ```

6. Read "Owner and system". Entities that declare neither count toward no owner and no system:
   the labels that need two of them can miss a target.

7. Read "Every measure by owner" to see which teams the analysis can speak about.

## Decide

The report makes no assessment, and there is no validated threshold: no share of declared
dependencies was ever shown to be enough. The three outcomes are
to continue, to continue with a narrower scope, or to have the catalog completed first. For a
real catalog this is the data gate, and you record it: [Take the data gate](take-the-data-gate.md).

## What commonly goes wrong

- **Every count is small.** The backend may hide entities from the token. Compare "Entities"
  with the count your Backstage shows.
- **The lists stop at 25 items.** Add `--list-limit 0`. The counts are never cut.

The options: [`target coverage`](../reference/cli.md#target-coverage). The kinds of finding:
[Glossary](../reference/glossary.md#finding-kinds).
