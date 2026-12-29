---
title: Demo commands
description: The commands that show each slice working, on fixtures and against the Backstage test application.
status: active
updated: 2026-12-29
---

# Demo commands

Every command here runs as written from the repository root, after `mise install`. Each slice
adds its section.

## Slice 1: ingest and coverage

Build the binary once:

```sh
cargo build --release -p target-cli
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
export TARGET_DATA_DIR="$(mktemp -d)"
```

Ingest a fixture twice. The second run prints the same snapshot id and `status: already stored`:

```sh
target ingest --from-file fixtures/shared-database
target ingest --from-file fixtures/shared-database
```

Read the coverage report, as a table, as Markdown and as JSON:

```sh
target coverage
target coverage --format md
target coverage --format json | jq '.data | keys'
```

The report names the dangling relation (`component:default/extra-missing`), the API declared
with two providers (`api:default/extra-api`) and the component the type filter excluded
(`component:default/extra-lib`).

Against a real Backstage backend, started and stopped by the script (run `mise run backstage`
once before):

```sh
mise run live-test
```

It ingests twice, restarts the backend so that every entity gets a new uid, ingests again and
checks that the snapshot id did not change.

## The data gate, for the operator

Slice 1 ends with a decision only you can take: does your catalog declare enough to support the
analysis? TARGET needs no production credential from anyone but you.

1. Create a static token in your Backstage backend, restricted to reading the catalog:

   ```yaml
   backend:
     auth:
       externalAccess:
         - type: static
           options:
             token: ${TARGET_CATALOG_TOKEN}
             subject: target
           accessRestrictions:
             - plugin: catalog
               permission: catalog.entity.read
   ```

   `plugin: catalog` alone would also allow deletes. A wrong permission name gives an empty
   catalog, which `ingest` refuses with an error rather than storing.

2. Run, from a machine that reaches the backend:

   ```sh
   export TARGET_CATALOG_TOKEN=...   # from your secret store, never on the command line
   target ingest --catalog-url https://backstage.example.com --data-dir ./target-data
   target coverage --data-dir ./target-data --format md > coverage.md
   ```

   Both commands only read. The token is never printed and never written to the snapshot.

3. Read `coverage.md`. What to look at first:

   | Line | Why it matters |
   |---|---|
   | Components with at least one outgoing dependency edge | Below roughly half, rankings mostly reflect who filled in the catalog |
   | Declared component types | Types that are not deployed units (`library`, `documentation`, `website`) belong in `--exclude-type` |
   | APIs declared with no provider, or with several | Several declared providers make every figure through that API an upper bound |
   | Findings by kind | Dangling relations and unknown relation types are catalog defects to hand to owners |
   | Entities with no owner or no system | Dossiers for these cannot name who to ask |
   | The breakdown by owner | Shows which teams the analysis can speak about and which it cannot |

4. Record the decision in `docs/reviews/data-gate.md` (continue, continue with a narrower
   scope, or fix the catalog first) and share `coverage.md` if you want the thresholds reviewed
   against it. The report contains entity names and owners: treat it as internal.
