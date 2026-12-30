---
title: "ADR 0004: Catalog access through by-query with a read-only static token"
description: "Confirms brief §4.4 with four safeguards found by the spike."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0004: Catalog access through by-query with a read-only static token

## Context

[Catalog API study](../studies/catalog-api.md), run on Backstage 1.58.0, catalog-backend 4.1.0.

## Decision

Confirm §4.4. `GET /api/catalog/entities/by-query`, `limit=500`, no `orderField`, `fields`
repeated on every page, entities deduplicated by ref. The token is restricted with exactly:

```yaml
backend:
  auth:
    externalAccess:
      - type: static
        options: { token: ${TARGET_CATALOG_TOKEN}, subject: target }
        accessRestrictions:
          - plugin: catalog
            permission: catalog.entity.read
```

Safeguards:

1. **Zero entities is a failure**, not an empty catalog: a token with the wrong permission gets
   `200` and `totalItems: 0`.
2. **Collapse guard in `serve`**: a refresh whose entity count falls below a configurable share
   of the previous snapshot (default 50%) is rejected and the previous snapshot kept.
3. **Two passes.** Pass 1 fetches full entities of the ingested kinds. Pass 2 fetches
   `kind, name, namespace, etag` for **all** entities. Pass 2 decides which relation targets
   exist (so a target of an ignored kind is not "dangling") and detects change during pass 1;
   on a difference the ingest retries, then records the drift in the snapshot metadata.
4. **Entities are decoded one by one**, so one undecodable entity becomes a coverage finding
   instead of losing a page.

`429` is retried honouring `Retry-After`; `5xx` with bounded backoff; `401`/`403` fail at once.
Response bodies of errors are never logged.

## Alternatives

| Option | Price |
|---|---|
| by-query, two passes (chosen) | Roughly 1.3x the requests; still under a second at 10k on loopback |
| by-query, single pass | Cannot tell an ignored kind from a missing entity; no churn signal |
| `GET /entities` (legacy, unpaginated cursor-less) | One large response, no pagination contract |
| POST predicate form | Breaks "GET only" reasoning for the token and was not tested |

## Consequences

`{plugin: catalog}` alone looks restricted but allows deletes: the documentation must show the
exact block above. A snapshot is not a point in time; the metadata says whether drift was seen.
Not verified: PostgreSQL-backed catalogs, more than 10k entities, gateways in front of Backstage.
