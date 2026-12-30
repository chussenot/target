---
title: Ask a what-if and compare two snapshots
description: Remove an entity from the declared graph in memory and read what changes, then ingest a second state of the catalog and list the differences.
audience: users
status: active
updated: 2026-12-30
---

# Ask a what-if and compare two snapshots

At the end of this lesson you will have asked what the catalog would look like without one of
its entities, and you will have seen a real change of the catalog from one snapshot to the next.

It takes about ten minutes.

## Before you start

Do [Your first analysis](01-your-first-analysis.md) first. In a terminal at the root of the
repository, set the path and the data directory as you did there, and ingest the fixture:

```sh
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
export TARGET_DATA_DIR="$HOME/target-tutorial"
target ingest --from-file fixtures/backstage/shared-database
```

```text
snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
status: already stored, file left untouched, last-seen time updated
[...]
```

## 1. Remove the database

Ask what the declared graph loses without `db`:

```sh
target whatif --remove resource:default/db
```

In the output, find the entities that lose something they require:

```text
[...]
Nodes that lose a declared dependency (5, upper bound over declared dependencies)
[...]
Node                  Loses a declared dependency
--------------------  ---------------------------
component:default/o1  directly
component:default/o2  directly
component:default/p1  directly
component:default/s1  directly
component:default/w   transitively
[...]
```

Four components lose `db` directly. `w` loses it transitively, through those four. These are the
five entities of the blast radius you saw in the first lesson, still an upper bound over declared
dependencies.

## 2. Remove one component

Now remove `o1`, a component that requires `db`:

```sh
target whatif --remove component:default/o1
```

This time, read what changes for the entities that stay, before and after:

```text
[...]
Blast radius counts that change, upper bound over declared dependencies
[...]
Target               Before  In the reduced graph
-------------------  ------  --------------------
resource:default/db       5                     4
[...]
Labels gained and lost
[...]
Target or dependency edge  Gained  Lost
-------------------------  ------  --------------
resource:default/db        -       Potential SPOF
[...]
```

Without `o1`, `db` has one declared dependent fewer. Its blast radius, still an upper bound, goes below the floor of 5, and it
loses its label "Potential SPOF".

## 3. Check that nothing was modified

A what-if works on a copy in memory. Look for the label once more:

```sh
target targets --label potential-spof --format json | jq -c '.data.targets[] | {ref, blastRadius: .blastRadius.count}'
```

```json
{"ref":"resource:default/db","blastRadius":5}
```

`db` still has its blast radius of 5, an upper bound: the snapshot is what it was.

## 4. Change the catalog

A what-if is a question. Now make a real change. Copy the fixture, and add to the copy a new
component, `reports`, which declares that it depends on `db`:

```sh
mkdir -p "$HOME/target-tutorial-next"
cp fixtures/backstage/shared-database/entities.yaml "$HOME/target-tutorial-next/"
cat >> "$HOME/target-tutorial-next/entities.yaml" <<'YAML'
---
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: reports
  namespace: default
spec:
  type: service
  owner: group:default/team-data
  system: data
  dependsOn:
    - resource:default/db
relations:
  - type: dependsOn
    targetRef: resource:default/db
  - type: ownedBy
    targetRef: group:default/team-data
  - type: partOf
    targetRef: system:default/data
YAML
grep -c '^kind:' "$HOME/target-tutorial-next/entities.yaml"
```

The copy has one entity more than the 23 of the fixture:

```text
24
```

## 5. Ingest the new state

```sh
target ingest --from-file "$HOME/target-tutorial-next"
```

```text
snapshot b95e351a39e3c78fc8d6d482b9fa28f48c5f070921c1299285e91beaa3c5707a
status: stored
[...]
nodes: 24
edges: 37
[...]
```

The content changed, so the id changed, and the data directory now holds two snapshots.

## 6. Compare the two snapshots

Give `diff` the id of the first snapshot, then `latest`, which is the one you just ingested:

```sh
target diff 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7 latest
```

```text
[...]
Records                 Added  Removed  Changed
----------------------  -----  -------  -------
Nodes                       1        0        0
Edges                       3        0        0
API definition records      0        0        0
Findings                    0        0        -
[...]
Added (1)

  - component:default/reports
[...]
Added (3)

  - component:default/reports containment system:default/data
  - component:default/reports infrastructure resource:default/db
  - component:default/reports ownership group:default/team-data
[...]
```

One entity was added, with three declarations: the system it belongs to, the database it
requires and the team that owns it.

## 7. See what the change did to the database

```sh
target targets --label potential-spof --format json | jq -c '.data.targets[] | {ref, blastRadius: .blastRadius.count, labels: [.labels[].displayText]}'
```

```json
{"ref":"resource:default/db","blastRadius":6,"labels":["Fan-in hub","Potential SPOF","Shared resource"]}
```

The blast radius of `db`, an upper bound, went from 5 to 6, and `db` gained a label, "Fan-in hub": five
components are now declared to require it directly.

## 8. Go back to the first state

The next lessons use the fixture as it is. Ingest it again and remove the copy:

```sh
target ingest --from-file fixtures/backstage/shared-database
rm -r "$HOME/target-tutorial-next"
```

```text
snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
status: already stored, file left untouched, last-seen time updated
[...]
```

`latest` is again the snapshot of the fixture: it is the one ingested last, whether or not it was
already stored.

## What you have

- the answer to "what if this went away?", asked without touching anything;
- two snapshots in `$HOME/target-tutorial`, and a way to list what changed between them.

## Where to go next

- The next lesson, [Serve the analysis and query it](04-serve-and-query.md).
- [Ask a what-if](../how-to/ask-a-what-if.md): remove several entities at once, or one dependency.
- [Compare two snapshots](../how-to/compare-two-snapshots.md): the same task on your own catalog.
- [Command line](../reference/cli.md#target-whatif): the options of both commands.
- [ADR 0005](../explanation/decisions/0005-snapshot-files.md): why a snapshot is a file named by
  its content.
