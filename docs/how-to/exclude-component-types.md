---
title: Exclude component types
description: Keep components that are not deployed units out of the targets and out of every count.
audience: users
status: active
updated: 2026-12-30
---

# Exclude component types

Keep types such as `documentation` out of the targets. `library` is already excluded.

## Before you start

The declared types of your catalog, with their counts:

```sh
target coverage --data-dir ./target-data --format json | jq -c '.data.entities.componentTypes'
```

## Steps

1. Give the whole list. The flag **replaces** the default, so name `library` again:

   ```sh
   target targets --data-dir ./target-data --exclude-type library,documentation
   ```

2. To exclude nothing, give an empty value:

   ```sh
   target targets --data-dir ./target-data --exclude-type ''
   ```

3. Use the same value with `coverage`, `dossier`, `whatif` and `serve`.

## Check it worked

The header of every output says what was excluded and how many nodes that is. In JSON:

```sh
target targets --data-dir ./target-data --format json | jq -c '.analysis | {excludedTypes, excludedCounts}'
```

A type with a count of `0` matched no component: the match is exact.

An excluded component is still crossed. On the fixture `library-pass-through`,
two services are declared to require `resource:default/db` through a library: it keeps a blast
radius of 2 (upper bound), with a direct fan-in of 0. With nothing excluded the upper bound is 3,
the library included. Why: [ADR 0010](../explanation/decisions/0010-excluded-types-pass-through.md).

## What commonly goes wrong

- **`library` components came back.** You gave `--exclude-type` without `library`.
- **A database is still a target.** Only component types can be excluded, not resource types.
- **The dossier of a library is refused** as `an excluded type`: it is never a target.

The option: [Analysis configuration](../reference/cli.md#analysis-configuration).
