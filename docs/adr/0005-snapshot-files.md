---
title: "ADR 0005: Snapshot files with a content-derived id"
description: "Confirms brief §4.5 and resolves a contradiction between §4.5 and §5."
status: proposed
updated: 2026-12-29
---

# ADR 0005: Snapshot files with a content-derived id

## Context

§4.5 requires the same id for an unchanged catalog. §5 puts ingestion time in the snapshot, and
keeps "the original catalog entity". Hashing the whole file would give a new id on every run.

## Decision

Files, no database. A snapshot file has two parts:

- `content`: nodes, edges, operations, coverage inputs, type filter, and the model schema version.
  **The id is SHA-256 over the canonical serialization of `content` only.**
- `meta`: catalog URL, ingestion time, tool version. Not hashed.

Volatile entity fields (`metadata.uid`, `metadata.etag`, processing `status`) and
`spec.definition` are removed before hashing and storing. Canonical serialization: object keys
sorted, arrays sorted by id, no floats in `content`.

Files are written to a temporary name and renamed. An existing id is never rewritten; the store
keeps a separate `latest` pointer and `last_seen` time.

## Alternatives

| Option | Price |
|---|---|
| Hash `content` only (chosen) | The ingestion time of a snapshot means "first seen"; freshness comes from `last_seen` |
| Hash the whole file | Idempotency (§4.5, acceptance 1) is impossible |
| SQLite | Schema and migrations with no query need yet |

## Consequences

Responses carry snapshot id, first-ingested time and last-seen time. History needs a volume on
Kubernetes. Retention is an open item: every catalog change creates a full file.
