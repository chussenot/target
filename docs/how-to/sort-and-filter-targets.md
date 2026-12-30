---
title: Sort and filter the targets
description: Order the targets by one dimension and keep those of a kind, a system, a domain, an owner or a label.
audience: users
status: active
updated: 2026-12-30
---

# Sort and filter the targets

Get the rows you want out of `target targets`.

## Before you start

A snapshot in `./target-data`, or `TARGET_DATA_DIR` set. The outputs are from the fixture
`shared-database`.

## Sort

```sh
target targets --sort fan-out --kind component --list-limit 3
```

Greatest first; `--ascending` reverses it. Ties are in the order of the entity refs. The
dimensions are in [Metrics](../reference/metrics.md).

## Filter

Systems, domains and owners are given as **full entity refs**:

```sh
target targets --system system:default/orders
target targets --owner group:default/team-orders --owner group:default/team-web
```

The first keeps 2 of the 10 targets. Values of one filter add up; different filters must all
hold.

A filter selects rows and changes no value: ranks and labels are computed on the whole
snapshot.

## See more rows

The table shows 50 rows. Below a cut list the output says so:

```text
5 more targets not shown (8 in total). The JSON document lists them all.
```

`--list-limit 0` shows them all.

## Check it worked

The line `Filters:` repeats what was applied, and "Targets (N)" counts the rows kept.

## What commonly goes wrong

- **No row at all, exit status 0.** The filter matches nothing. `--system orders` matches
  nothing because it is not a full ref: write `system:default/orders`. TARGET does not warn.
- **`not a dimension` or `not a label`.** The message lists the accepted values. A label is
  given by its id, `potential-spof`, not by its text.
- **A library is missing.** Excluded types are never targets:
  [Exclude component types](exclude-component-types.md).

The options: [`target targets`](../reference/cli.md#target-targets). Why no score combines the
dimensions: [ADR 0012](../explanation/decisions/0012-ranking-without-score.md).
