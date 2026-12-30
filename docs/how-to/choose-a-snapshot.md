---
title: Choose a snapshot and keep fewer of them
description: Find the stored snapshots, make a command read one of them, and set how many are kept.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Choose a snapshot and keep fewer of them

Read an older snapshot, and control how many stay on disk.

## Find the stored snapshots

No command lists them. The files are named by id, and `last-seen` holds the time of the last
ingest that gave each one. The newest first:

```sh
ls -t ./target-data/last-seen
cat ./target-data/latest
```

A running service lists them with dates at
[`/api/v1/snapshots`](../reference/http-api.md#routes).

## Read one of them

`coverage`, `targets`, `dossier` and `whatif` read `latest` unless told otherwise:

```sh
target targets --data-dir ./target-data \
  --snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
target coverage --snapshot ./archive/4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7.json
```

The second form reads a file you copied elsewhere.

## Keep fewer snapshots

Each `ingest` keeps the 30 last seen. Give another number:

```sh
target ingest --from-file fixtures/backstage/shared-database --data-dir ./target-data --retention 1
```

The output ends with what was removed, when something was:

```text
retention: 1 removed
```

The latest snapshot and the one a running service serves are always kept. `target serve` applies
its own `--retention` after each refresh. To keep a snapshot for good, copy its file out of the
data directory.

## Check it worked

The header of every output names the snapshot it read.

## What commonly goes wrong

- **`no snapshot matches` an id you can see.** Give all 64 digits: a shorter text is read as a
  path.
- **`was modified after it was written`.** The file was edited. Snapshots are checked against
  their id at every read: restore it, or ingest again.
- **Two ingests at once on one directory.** Nothing prevents it and it is not supported
  ([risk R27](../explanation/risks.md)). Run one at a time.
