---
title: Snapshot store
description: The files of the data directory, the format of a snapshot, what its id covers, and the limits of an ingest from files.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Snapshot store

## The data directory

Set by `--data-dir` or `TARGET_DATA_DIR`; `data` by default. Directories have the mode `0700` and
files `0600`.

| Path | Holds |
|---|---|
| `snapshots/<id>.json` | one snapshot; written once and never changed |
| `last-seen/<id>` | the time of the last ingest that gave this id |
| `latest` | the id of the latest snapshot |
| `serving` | the id a running service serves; removed when it stops |
| `tmp/` | files being written, before they are renamed into place |

There is no lock: one ingest at a time per directory. Files an interrupted write leaves in `tmp/`
are not removed ([risks](../explanation/risks.md) R27 and R28).

Retention keeps the `N` snapshots last seen, 30 by default, plus the latest and the one being
served.

## A snapshot file

JSON with four members:

| Member | Holds | In the id |
|---|---|---|
| `id` | 64 hexadecimal digits | |
| `content` | the canonical graph | yes |
| `raw` | each catalog entity as received, without `spec.definition` | no |
| `meta` | `catalogUrl` (`file` for files), `ingestedAt`, `toolVersion`, `kindsIngested`, `drift` | no |

The id is the SHA-256 of `content` serialized by RFC 8785. The same content gives the same id
whatever the source, the time or the order. It is checked at every read. The text of an API
definition is stored nowhere.

`meta` is that of the first ingest of the content; a later one changes `last-seen` only.

## The content

| Member | One record holds |
|---|---|
| `schemaVersion` | `1` |
| `nodes` | `id`, `kind`, `type`, `name`, `namespace`, `title`, `owner`, `system`, `domain`, `lifecycle`, `tags`, `source` |
| `edges` | `id` (`source class target`), `source`, `target`, `class`, `declared`, `declaredBy`, `provenance` |
| `definitions` | per API: `sha256`, `bytes`, `format`, `status`, `reason`, `operations` |
| `findings` | `kind`, `subject`, `detail` |
| `kindCounts` | the entities seen, per kind |

`source` requires `target`. The classes, statuses and finding kinds are in the
[glossary](glossary.md).

## Files `ingest --from-file` reads

| Input | Recognized by |
|---|---|
| canonical graph | a JSON object with `nodes` and `edges`. `schemaVersion`, `definitions`, `findings` and `kindCounts` are optional; any other member is refused. The `content` of a snapshot is one |
| entity YAML | documents with a `kind` and a `metadata`, one entity each, as the catalog API returns them |
| directory | every `.yaml` and `.yml` file directly in it, in the order of the names |

Limits: 256 MiB of input, 1,000,000 YAML documents, 64 levels of nesting, 10,000 aliases.

Why files: [ADR 0005](../explanation/decisions/0005-snapshot-files.md).
