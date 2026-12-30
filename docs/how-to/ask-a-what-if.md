---
title: Ask a what-if
description: Remove entities or declared edges from a copy of the graph and read which dependents lose something.
audience: users
status: active
updated: 2026-12-30
---

# Ask a what-if

See what the declared graph loses without an entity or an edge. The snapshot is never changed.

## Before you start

A snapshot, and the refs to remove. The outputs are from the fixture `shared-database`.

## Remove an entity

```sh
target whatif --data-dir ./target-data --remove resource:default/db
```

Five entities lose a declared dependency: four directly, one through another. Several refs may
follow `--remove`:

```sh
target whatif --data-dir ./target-data --remove resource:default/db component:default/w
```

## Remove one edge

Name the source, the class and the target, separated by commas:

```sh
target whatif --data-dir ./target-data \
  --remove-edge component:default/w,technical,component:default/o1
```

The classes are in the [glossary](../reference/glossary.md#edge-classes). A dependency on a
Resource has the class `infrastructure`.

## Compare the betweenness too

Betweenness is not computed unless you ask, because it is the slow part on a large catalog:

```sh
target whatif --data-dir ./target-data --recompute-betweenness \
  --remove-edge component:default/w,technical,component:default/o1
```

## Check it worked

The section on what was removed lists your refs. With `--format json`, for `resource:default/db`
and `component:default/w` together:

```sh
target whatif --data-dir ./target-data --remove resource:default/db component:default/w \
  --format json | jq -c '.data.impact | {count, direct}'
```

```text
{"count":4,"direct":["component:default/o1","component:default/o2","component:default/p1","component:default/s1"]}
```

The impact is an upper bound over declared dependencies.

## What commonly goes wrong

| Message | Do |
|---|---|
| `is not a declared edge of the snapshot` | Check the class and the direction: the source is the one that requires |
| `only a Component, an API or a Resource can be removed` | Groups, Systems and Domains carry no dependency |
| `at most 50 are accepted` | Split the question |

The options: [`target whatif`](../reference/cli.md#target-whatif). Why the impact is an upper bound:
[ADR 0011](../explanation/decisions/0011-upper-bound-wording.md).
