---
title: "ADR 0005: Snapshot files with a content-derived id"
description: "Confirms brief §4.5 and resolves a contradiction between §4.5 and §5."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0005: Snapshot files with a content-derived id

## Context

§4.5 requires the same id for an unchanged catalog. §5 puts ingestion time in the snapshot, and
keeps "the original catalog entity". Hashing the whole file would give a new id on every run.

## Decision

Files, no database. A snapshot file has three parts:

- `content`: model schema version, canonical nodes, edges, API definition records
  and findings. **The id is SHA-256 over the canonical serialization of `content` only.**
- `raw`: the original catalog entity per node, minus `spec.definition`. Not hashed, never read
  by any analysis; kept for display and debugging.
- `meta`: catalog URL, ingestion time, tool version, kinds ingested, drift. Not hashed.

Canonical nodes and edges hold only the fields of the model, so a volatile or provider-written
field of the raw entity (`uid`, `etag`, annotations, relation order) cannot change the id.

Canonical serialization follows RFC 8785 (JSON Canonicalization Scheme). Arrays that are sets
(nodes, edges, tags, declared names, findings) are sorted by a key named in the spec; operations
are sorted by their fields. `content` holds no floating-point value and no time.

The type filter, label thresholds and platform list are **analysis configuration**, not snapshot
content. Every output prints the analysis configuration it used; byte-identical output is
promised for the same snapshot, tool version and configuration.

Files are written to a temporary name and renamed. An existing id is never rewritten; the store
keeps a `latest` pointer and a `last_seen` time per id.

## Alternatives

| Option | Price |
|---|---|
| Hash canonical `content` only (chosen) | The ingestion time of a snapshot means "first seen"; freshness comes from `last_seen`. If only raw fields change, the stored `raw` stays that of the first ingest |
| Hash the stored entities too | Any volatile annotation mints a new snapshot at every refresh |
| Hash the whole file | Idempotency (§4.5, acceptance 1) is impossible |
| SQLite | Schema and migrations with no query need yet |

## Consequences

Responses carry snapshot id, first-ingested time and last-seen time. History needs a volume on
Kubernetes. Retention defaults to the newest 30 snapshots. Idempotency across two ingests of a
live Backstage backend was not spiked; it is the first acceptance test of Slice 1.

## Amendment (Gate 2, 2026-12-29)

The catalog URL moved from `content` to `meta`. Hashing it made the id depend on the host and
port a catalog was reached through, so the same entities read from a file, from a test server
and from the real backend had three ids, and "same entities, same id" could not be tested.
Consequence: two different catalogs with identical entities share an id and one file in a
shared data directory. That is correct for a content address and harmless for one catalog per
deployment. `content` also carries the per-kind counts, including ignored kinds, as the
architecture already said.
