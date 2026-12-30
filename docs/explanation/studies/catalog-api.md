---
title: Spike 1, Backstage Catalog API
description: Pagination, fields, relations, refs, definitions, payload size, limits, token restriction and filtered responses of the catalog API on Backstage 1.58.0.
audience: contributors
status: complete
updated: 2026-12-29
---

# Spike 1: Catalog API

## Question

How does `GET /entities/by-query` paginate and select fields, what does it return for relations, refs
and API definitions, how big is it at 10k entities, what limits apply, how is a static token restricted
to reads, and what does a filtered response look like (brief §13.1)?

## Method

Backend-only app from `@backstage/create-app` 0.9.5 (frontend workspace excluded), Node 24.24.0,
SQLite in memory, port 7107. A spike entity provider applies mutations on demand, and a spike policy
filters what signed-in users see. Catalogs: the v1.58.0 example entities and a seeded generator
(10,000 entities, 41,902 declared relations). Code and re-run entry point (`run.sh`) are in
`spikes/catalog-api/`.

## Evidence

Versions: Backstage release **1.58.0**, `@backstage/plugin-catalog-backend` **4.1.0**,
`backend-defaults` 0.20.0, `catalog-model` 1.10.4, `plugin-permission-node` 0.11.7.
Docs: [catalog API](https://backstage.io/docs/features/software-catalog/software-catalog-api),
[service-to-service auth](https://backstage.io/docs/auth/service-to-service-auth).
Raw output is in `spikes/catalog-api/samples/`.

Payload and latency, 10,000 entities, loopback:

| Request | Requests | JSON | gzip | Time |
|---|---|---|---|---|
| Full entities, `limit=500` | 20 | 20.4 MB | 1.5 MB | 0.3 s |
| Full entities, `limit=20000` | 1 | 20.4 MB | 1.5 MB | 0.3 s |
| `fields` without `spec` (only `spec.type`, `spec.lifecycle`) | 20 | 7.0 MB | 0.45 MB | 0.3 s |

7.0 MB of the full payload is generated OpenAPI text (1,500 APIs, largest entity 31 kB). Real
definitions set the real size, and generated text compresses unusually well. Ingest of the 10k catalog
through a full provider mutation took about 100 s until entities and relations stopped changing.

Token restriction (service tokens, 62-entity catalog; `access-matrix.txt`):

| `accessRestrictions` on the token | by-query | Writes |
|---|---|---|
| `{plugin: catalog, permission: catalog.entity.read}` | 200, all 62 | 403 `NotAllowedError` (refresh, create location, validate, delete) |
| `{plugin: catalog, permissionAttribute: {action: read}}` | 200, all 62 | 403 |
| `{plugin: catalog, permission: catalog.location.read}` | **200, `totalItems: 0`** | 403 |
| `{plugin: catalog}` only | 200, all 62 | **allowed** (delete 204) |
| none | 200, all 62 | allowed |

No token gives 401 `Missing credentials`; a wrong one gives 401 `Illegal token`.

## Answer

**Pagination.** The response is `{items, totalItems, pageInfo: {nextCursor?, prevCursor?}}`. Stop when
`nextCursor` is absent. The default page is 200. No server maximum was observed (`limit=20000` and
`100000` accepted); negative or non-integer values give 400. The cursor is base64 JSON holding the
order, the last key, the filter and `totalItems`. `fields` is not in it, so repeat `fields` on every
page. `totalItems` is computed on the first page and repeated unchanged. `limit=0` returns only the count.

**Field selection.** `fields=` takes comma-separated dotted paths, including annotation keys. Array
indexing gives 400. `relations` is selectable.

**Relations.** Each entity carries `relations: [{type, targetRef}]`, forward on one side and inverse on
the other. They were sorted by type then target, with no duplicates in 10k. A dangling target leaves
only the forward entry.

**Refs.** `targetRef` is `kind:namespace/name`, all lower-case, namespace defaulted to `default`.
`metadata.name` keeps its case (`Orders-Service`). An upper-case namespace is rejected.

**API definitions** arrive inlined in `spec.definition`: `$text` is resolved at ingestion. If it cannot
be resolved, the **whole entity is missing** and relations to it dangle. Three of the upstream example
APIs failed this way ("may only reference files from the same repository").

**Order.** Stable across repeated runs. Without `orderField` it follows an internal row id, neither name
nor, after entities are re-created, `metadata.uid`. `orderField=metadata.title` returned 1 entity of 21
and `totalItems: 1`: **ordering by a field drops entities that lack it.**

**Changes between pages** (`cursor-behaviour.txt`). Keyset pagination, no snapshot isolation:

| Change during paging | Effect |
|---|---|
| Entity present throughout | Returned exactly once |
| Removed after its page was read | Stays in the result (21 items returned, 20 exist) |
| Removed before its page | Absent |
| Added | Included or missed depending on where its key sorts (`aaa-new` missed under name order) |
| `totalItems` | Frozen at the first page's value |

`metadata.uid` survives updates but changes on delete and re-add. `metadata.etag` changes on update;
the stitcher source hashes relations into it (read, not run).

**Rate limits.** Off by default. `backend.rateLimit` (global) or `backend.rateLimit.plugin.catalog`
enables them. With a limit of 3 per minute, further requests got 429 with `Retry-After`. The default
`ipAllowList` exempts loopback.

**Filtered responses.** A signed-in user under a conditional policy got 200 with `totalItems: 13` of 62,
404 on a hidden entity by name and `null` in `by-refs`. Nothing marks the response as filtered. Static
tokens bypass the policy entirely; only `accessRestrictions` applies, and it is all-or-nothing.

**Restricting the token.** Use `accessRestrictions: [{plugin: catalog, permission: catalog.entity.read}]`.

## Confidence

High for what was run. Not verified: PostgreSQL (timings, ordering and collation may differ), memory use,
catalogs above 10k, a permissions-disabled instance, the POST predicate form of by-query, and any
reverse proxy or gateway limits in the operator's deployment. Ingest time depends on the processing
engine's settings and was measured on a shared 4-core machine.

## Effect on the design

- **Contradicts §4.4 and §6 of the brief only by omission, but dangerously:** a mis-scoped token yields a
  successful, empty catalog. `ingest` must fail on zero entities, and `serve` should keep the previous
  snapshot when the count collapses (threshold configurable).
- Document the exact restriction above. `plugin: catalog` alone, which looks restricted, can delete.
- Ingest with no `orderField`, `limit=500`, `fields` repeated per page; do not trust `totalItems` as a
  completeness check. Deduplicate by ref.
- A snapshot is not a point in time. To detect churn, make a second cheap pass
  (`fields=kind,metadata.name,metadata.namespace,metadata.etag`), and retry or record the difference.
- Exclude `uid`, `etag` and other volatile metadata from the snapshot hash (§4.5), or idempotency breaks.
- A snapshot-relative dangling relation can mean "entity failed processing", not only "never declared".
- Handle 429 with `Retry-After`. Do not log error bodies raw (they carried stack traces here).
- Full ingest is cheap at this size; incremental sync is not needed for the MVP.
