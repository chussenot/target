---
title: Demo commands
description: The commands that show each slice working, on fixtures, on the generated catalog and against the Backstage test application.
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

## Slice 2: targets, dossier, what-if, diff

These commands continue the shell of Slice 1: the binary is on the `PATH`, and `shared-database`
is the latest snapshot of `$TARGET_DATA_DIR`. Every analysis command reads a snapshot and writes
nothing; each takes `--format table|json|md` and `--snapshot <id|latest|path>`.

Rank the targets. Each dimension has its own column and there is no combined score: sort by any
of them, filter by kind or by label. `db` comes first, with a blast radius of 5, an upper bound
over declared dependencies, and the labels "Potential SPOF" and "Shared resource":

```sh
target targets
target targets --sort fan-out --kind component
target targets --label potential-spof --format md
target targets --format json | jq '.data.targets[0] | {ref, blastRadius, labels: [.labels[].id]}'
```

Read the dossier of one target: why it stands out, its impact, the surfaces to probe, the
questions to ask, what the catalog cannot tell, and how complete the catalog is around it:

```sh
target dossier resource:default/db
target dossier resource:default/db --format md --app-base-url https://backstage.example.com
target dossier resource:default/db --format json | jq '{questions: [.questions[].text], confidence: .confidence.level}'
```

Ask what the declared graph loses without some nodes and edges. Betweenness is recomputed only
on request. The stored snapshot is never changed: the last command prints the same snapshot id
with `status: already stored`.

```sh
target whatif --remove resource:default/db
target whatif --remove-edge component:default/w,technical,component:default/o1 --recompute-betweenness --format md
target ingest --from-file fixtures/shared-database
```

Compare two snapshots by id. The first line of an ingest report is `snapshot <id>`:

```sh
before="$(target ingest --from-file fixtures/linear-chain | head -n 1 | cut -d ' ' -f 2)"
after="$(target ingest --from-file fixtures/diamond | head -n 1 | cut -d ' ' -f 2)"
target diff "$before" "$after"
target diff "$before" latest --format json | jq '.data.nodes | {added: (.added | length), removed: (.removed | length)}'
```

The large catalog is generated, never committed (`fixtures/README.md`): 10,000 entities and
40,000 declared relations from the seed 20261229. Ingest it and rank its targets; the output is
the same bytes on one thread and on four:

```sh
catalog="$(mktemp -d)"
cargo run --release -p target-fixtures --bin generated-large -- "$catalog"
target ingest --from-file "$catalog"
target targets --list-limit 10
target targets --format json --threads 1 | sha256sum
target targets --format json --threads 4 | sha256sum
target dossier resource:default/db-00001 --format md --list-limit 5
```

Measure every command on it. Each line of the output is one measure: wall time, peak memory and
the size of the JSON output. It takes about a minute, the build apart:

```sh
mise run bench
```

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
