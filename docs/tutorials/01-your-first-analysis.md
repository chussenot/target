---
title: Your first analysis
description: Build the target binary, ingest a small catalog from a file, read its coverage report, list the targets and find the Potential SPOF.
audience: users
status: active
updated: 2026-12-30
---

# Your first analysis

At the end of this lesson you will have the `target` binary, a snapshot of a small catalog, and
the answer to a first question: which entity of this catalog should we look at first?

It takes about ten minutes, most of them the first build. The catalog is a fixture of this
repository, read from a file: you need no Backstage, no credential and no network after the
build.

## Before you start

You need:

- a clone of this repository, and a terminal in its root directory: every command of this course
  runs from there;
- [mise](https://mise.jdx.dev), activated in your shell, and [rustup](https://rustup.rs), with a
  C compiler.

After each command, compare what you see with what the page shows. A line `[...]` marks lines of
the output that the page leaves out.

## 1. Install the tools

mise installs the tools this repository pins. It reads the configuration of a repository only
once you trust it:

```sh
mise trust
mise install
jq --version
```

The last line of the output is the version of `jq` the repository pins:

```text
[...]
jq-1.8.2
```

## 2. Build the binary

```sh
cargo build --release -p target-cli
```

The first build compiles every dependency and takes some minutes. It ends with:

```text
    Finished `release` profile [optimized] target(s) in 0.09s
```

The time is yours. Put the binary on your path:

```sh
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
target --version
```

```text
target 0.3.0
```

## 3. Ingest a catalog

`target` never analyses a live catalog. It first reads the catalog once and stores what it read:
a **snapshot**. Choose the directory that will hold your snapshots, then ingest the fixture
`shared-database`:

```sh
export TARGET_DATA_DIR="$HOME/target-tutorial"
target ingest --from-file fixtures/backstage/shared-database
```

```text
snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
status: stored
[...]
nodes: 23
edges: 34
findings: 2 (dangling 1, multi-provider-api 1)
entities by kind: api 1, component 9, domain 1, group 6, resource 1, system 5
[...]
```

Check the first line: your snapshot id is the same as this one, because the id comes from the
content. The catalog holds 23 entities, and `target` recorded two findings about them.

Run the same command again:

```sh
target ingest --from-file fixtures/backstage/shared-database
```

```text
snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
status: already stored, file left untouched, last-seen time updated
[...]
```

Same catalog, same id, and nothing new is stored.

## 4. Read the coverage report

Before asking what is important, look at how much the catalog declares:

```sh
target coverage
```

The report is long. Find these two parts of it. First, how many components declare a
dependency:

```text
[...]
Measure                                                         Count
-----------------------------------------------------  --------------
Components in scope (type not excluded)                             8
Components with at least one outgoing dependency edge  5 of 8 (62.5%)
Components with at least one incoming dependency edge  6 of 8 (75.0%)
Components with no dependency edge                                  1
Resources with no dependency edge                                   0
Resources nobody depends on                                         0
[...]
```

5 of the 8 components declare at least one. Then the two findings the ingest announced:

```text
[...]
Findings of kind dangling (1)

The target of each relation below is not an entity of the catalog. The target may have failed
catalog processing.

  - component:default/extra-svc: dependsOn component:default/extra-missing: no such entity in the catalog; the target may have failed catalog processing

Findings of kind multi-provider-api (1)

  - api:default/extra-api: declared providers: component:default/extra-p1, component:default/extra-p2
[...]
```

One component depends on something that is not in the catalog, and one API has two declared
providers. Neither stops the analysis; you now know what the catalog leaves unclear.

## 5. List the targets

A **target** is a component, an API or a resource that others may depend on. List them all:

```sh
target targets
```

Scroll to the table named "Targets":

```text
[...]
Targets (10)
------------

Target                       Kind       Platform  Blast radius, upper bound over declared dependencies  Exposure  Fan-in  Fan-out  Depth above  Depth below       Betweenness  Dependent systems  Dependent owners  Labels
---------------------------  ---------  --------  ----------------------------------------------------  --------  ------  -------  -----------  -----------  ----------------  -----------------  ----------------  -------------------------------
resource:default/db          resource   -                                                            5         0       4        0            2            0                 0                  4                 4  Potential SPOF, Shared resource
component:default/extra-p1   component  -                                                            1         0       1        0            1            0                 0                  0                 0  -
component:default/extra-p2   component  -                                                            1         0       1        0            1            0                 0                  0                 0  -
component:default/o1         component  -                                                            1         1       1        1            1            1  0.00347222222222                  1                 1  -
component:default/o2         component  -                                                            1         1       1        1            1            1  0.00347222222222                  1                 1  -
component:default/p1         component  -                                                            1         1       1        1            1            1  0.00347222222222                  1                 1  -
component:default/s1         component  -                                                            1         1       1        1            1            1  0.00347222222222                  1                 1  -
api:default/extra-api        api        -                                                            0         2       0        2            0            1                 0                  0                 0  -
component:default/extra-svc  component  -                                                            0         0       0        0            0            0                 0                  0                 0  -
component:default/w          component  -                                                            0         5       0        4            0            2                 0                  0                 0  -
[...]
```

Look at the first row, `resource:default/db`, the shared database. Its **blast radius** is 5: up
to five entities could be affected if it failed. It is an upper bound over declared
dependencies, which is why the column says so. `db` also has two labels, and no other target has
any.

## 6. Find the Potential SPOF

Keep only the targets with the label "Potential SPOF":

```sh
target targets --label potential-spof
```

One target is left, and under the table is the evidence for its label:

```text
[...]
Label evidence

  - resource:default/db, Potential SPOF: blast radius 5, upper bound over declared dependencies, at least the floor of 5; the transitive dependents span 4 declared systems (system:default/orders, system:default/payments, system:default/shipping, system:default/storefront) and 4 declared owners (group:default/team-orders, group:default/team-payments, group:default/team-shipping, group:default/team-web)
[...]
```

There is your answer. `db` is a Potential SPOF: five entities, of four declared systems and four
declared owners, require it directly or through another entity. That is where to look first.

## What you have

- the `target` binary on the path of this terminal;
- one snapshot in `$HOME/target-tutorial`, which the next lessons use;
- a first target to investigate, `resource:default/db`.

## Where to go next

- The next lesson, [Read a dossier](02-read-a-dossier.md): everything the catalog says about `db`.
- [How to read what TARGET says](../explanation/reading-the-output.md): why "declared", "upper
  bound" and "Potential SPOF".
- [Command line](../reference/cli.md): every command and option.
- [Read a coverage report](../how-to/read-a-coverage-report.md) and
  [Find the Potential SPOFs](../how-to/find-potential-spofs.md): the same two tasks on a catalog of
  your own.
