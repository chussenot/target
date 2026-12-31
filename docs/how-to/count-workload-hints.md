---
title: Count the workload hints
description: Run one read-only command on a snapshot of your own catalog to count the labelled targets that declare Kubernetes annotations, and share the counts, which name nothing.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# Count the workload hints

A step that needs you and your catalog, like [the data gate](take-the-data-gate.md). An
experiment proposal can read a workload selector from the catalog only when the entity declares
the Kubernetes annotations
([change brief](../explanation/brief-experiment-proposals.md), §4.3). Nobody knows how often a
real catalog does: the anonymous fixture `real-catalog` kept no annotation. This count says it:
it is still asked of the operator, and could reopen how hints are read
([ADR 0024](../explanation/decisions/0024-workload-hints-from-raw.md)).

The command is a research script, `scripts/count-workload-hints.py`, not a part of `target`.
It reads the snapshot file and runs `target targets` for the labels. It writes nothing, and it
contacts nothing: no catalog, no cluster.

## Before you start

- A clone of this repository, for the script, and the `python3` of the machine. The script
  uses the standard library only.
- The `target` binary on your path: [Install and build](install-and-build.md).
- The data directory that holds the snapshot of your catalog, the one of
  [the data gate](take-the-data-gate.md).

The annotations are read from `raw` of the snapshot, which is the catalog as it was at the
**first** ingest of that content. An annotation changes no snapshot id, so a later ingest of
the same graph does not refresh it
([Snapshot store](../reference/snapshot-store.md#a-snapshot-file)). When annotations may have
been added since, ingest into a new, empty data directory and count there.

## Steps

1. From the root of the repository, run it on the latest snapshot of your data directory. Give
   the directory as an absolute path: a task of mise runs from the root of the repository.

   ```sh
   mise run hints-count -- --data-dir /path/to/target-data --format table
   ```

   Without mise, from anywhere:

   ```sh
   python3 -I scripts/count-workload-hints.py --data-dir ./target-data --format table
   ```

   `--snapshot <id|path>` counts another snapshot than the latest. Without `--format table`
   the same counts are one JSON document.

2. If you read the labels under other thresholds than the defaults
   ([Tune the label thresholds](tune-label-thresholds.md)), give the same ones after a second
   `--`. They go to `target targets` unchanged:

   ```sh
   mise run hints-count -- --data-dir /path/to/target-data --format table -- --potential-spof-floor 20
   ```

3. Read the output before you share it. It looks like this, here on a catalog of 19 entities
   written for the test of the script:

   ```text
   snapshot 4c51674de3d7, first ingested by tool 0.1.0; counted with tool 0.1.0
   excluded types: 1 (the default); nodes excluded: 1; platform entities: 0
   thresholds: fanInFloor 5, fanOutFloor 5, potentialSpofFloor 5, separatedFloor 5, topPercent 5, transitFloor 5

   Targets: 14
                             entities  id  namespace  selector  cluster  any  id|sel  id|sel+ns
   component                        9   1          3         1        1    3       2          2
   api                              4   0          0         0        0    0       0          0
   resource                         1   0          0         1        0    1       1          0
   component, excluded type         1   1          0         0        0    1       1          0

   Candidates of the first iteration (brief §4.4)
                                                              entities  id  namespace  selector  cluster  any  id|sel  id|sel+ns
   components with potential-spof, fan-in-hub, transit-point         2   1          1         0        0    1       1          1
   sole providers of shared-api APIs                                 2   1          1         0        0    1       1          1
   labelled resources                                                1   0          0         1        0    1       1          0
   shared-api APIs: 4; with no declared provider 1, with one 2 (2 distinct providers), with several 1

   Declared label selectors, by shape (the export of the design takes one key=value only)
                                                 entities  one key=value  several  set-based or other  blank
   targets and components of an excluded type          15              2        0                   0      0
   candidates of the first iteration, each once         3              1        0                   0      0

   Other annotation keys containing kubernetes, k8s, argo
   distinct keys: 2; entities carrying one: 3; kubernetes 0, k8s 1, argo 1
   keys not shown: --show-annotation-keys prints them (a key can be identifying)
   ```

   It holds counts, the thresholds, the two tool versions and the first 12 characters of the
   snapshot id. It holds no entity name, no ref, no owner, no type name and no annotation
   value.

4. Share the whole output, as it is. It can go in a public repository.

5. Optional. Many organisations write the workload of a component under a key of their own.
   The last section counts the annotation keys that contain `kubernetes`, `k8s` or `argo` and
   are not one of the four above. To see which they are:

   ```sh
   mise run hints-count -- --data-dir /path/to/target-data --format table --show-annotation-keys
   ```

   This prints the keys and how many entities carry each, never a value. A key can hold the
   name of your organisation or of an internal product, such as `acme.example/k8s-deployment`:
   read the list, and share the keys you are free to name. The count without the keys is
   already useful.

## What is counted

A hint is declared when the annotation is a string that is not blank.

| Column | Counts the entities that declare |
|---|---|
| `id` | `backstage.io/kubernetes-id` |
| `namespace` | `backstage.io/kubernetes-namespace` |
| `selector` | `backstage.io/kubernetes-label-selector` |
| `cluster` | `backstage.io/kubernetes-cluster` |
| `any` | one of the first three at least |
| `id\|sel` | the id or the label selector: what a declared selector needs |
| `id\|sel+ns` | that and the namespace: a declared selector and a declared namespace |

The rows are the targets by kind, the components of an excluded type, the targets carrying
each [label](../reference/labels.md) by kind, and the three populations the first iteration
would draft for (brief §4.4): the components carrying `potential-spof`, `fan-in-hub` or
`transit-point`; the one declared provider of each `shared-api` API that has exactly one,
counted once per API; and the resources carrying a label. Labelled dependency edges are
counted and have no hint: an edge is not an entity.

The label selectors are also counted by shape, over the targets with the components of an
excluded type, and over the entities of the three populations above, each entity once. The
shape is read from the text of the annotation and no value is printed. In the JSON output
they are `selectorShapes`, with `oneEquality`, `severalRequirements`, `setBasedOrOther` and
`empty`.

| Column | Counts the `backstage.io/kubernetes-label-selector` annotations that are |
|---|---|
| `one key=value` | exactly one requirement `key=value`, with a key and a value that are not empty and one `=`: the only shape the Litmus export of the design takes |
| `several` | several requirements, separated by a comma outside parentheses. Backstage reads them as a conjunction and Litmus as a union ([risks](../explanation/risks.md), R37) |
| `set-based or other` | one requirement of another form: `in`, `notin`, `!=`, `==`, a key alone, `!key`, spaces around the `=`, or a text that is no selector |
| `blank` | present and empty or made of spaces: counted as absent everywhere else on this page |

## What the numbers decide

They are evidence for the gate of the change, not a verdict.

| Number | Says |
|---|---|
| `id\|sel` of the labelled components, against `entities` | whether the source `declared` exists in practice. Near zero, every draft starts with a selector to supply, and reading the annotations is exercised by fixtures only |
| `id\|sel+ns` against `id\|sel` | whether the namespace comes with the selector or is usually supplied |
| `id` against `selector` | which of the two rules that turn an annotation into a selector carries the weight |
| sole providers of `shared-api` APIs | whether a draft on the provider of an API finds a declared workload |
| labelled resources, `any` | whether "a resource that declares workload hints" is a case that occurs |
| `one key=value` against `several` and `set-based or other` | how many declared selectors the export can express, and how many it refuses as an unsupported parameter ([ADR 0023](../explanation/decisions/0023-inert-export-without-owner-opt-in.md)) |
| other annotation keys | whether the catalog names workloads under keys TARGET does not read. Reading one would be a new rule, decided in an ADR |

Zero is a result: it is the normal case the brief expects, and it changes what is worth
building, not whether the catalog is good.

## When it fails

One line on standard error says why, and the exit status is `1`; `2` is a command line it could
not read.

| Message | Do |
|---|---|
| `` `target` is not on the path `` | [Install and build](install-and-build.md), or name the binary with `--target-bin` |
| `cannot read …/latest` | the directory is not a data directory, or holds no snapshot: check `--data-dir` and `TARGET_DATA_DIR` |
| `` `target targets` exited with status … `` | the line that follows is the one `target` printed: an option after `--` it does not know, or a snapshot it refuses |
| `no entity of snapshot … carries any annotation` | the snapshot is a copy without annotations, such as the fixture `real-catalog`, and it is the latest of the directory. Ingest your catalog into a new, empty directory, or give its snapshot with `--snapshot` |
| `the targets document is filtered` | give no `--kind`, `--label` or other filter: the counts are of the whole snapshot |
