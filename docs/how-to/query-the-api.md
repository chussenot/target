---
title: Query the API with curl
description: Send authenticated requests, read the envelope, walk the pages of the targets, stay on one snapshot and handle a refusal.
audience: users
status: active
updated: 2026-12-30
---

# Query the API with curl

Read the analysis from any HTTP client.

## Before you start

A [running service](run-the-service.md), its token in `TARGET_API_TOKEN`, and `jq`.

```sh
api=http://127.0.0.1:8080
auth="Authorization: Bearer $TARGET_API_TOKEN"
```

## Ask for the targets

```sh
curl -s -H "$auth" "$api/api/v1/targets?label=potential-spof" \
  | jq '{id: .snapshot.id, matched: .data.matched, refs: [.data.targets[].ref]}'
```

```text
{
  "id": "4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7",
  "matched": 1,
  "refs": [
    "resource:default/db"
  ]
}
```

Every analysis answer says which snapshot and which configuration it was computed from, and
puts the result in `data`. The dossier has no `data`: its sections are at the top level.

Sort with `sort=fan-in`, smallest first, or `sort=-fan-in`, greatest first.

## Read every page

`nextCursor` is absent from the last page:

```sh
cursor=
while :; do
  page="$(curl -s -G -H "$auth" "$api/api/v1/targets" \
    -d limit=500 -d label=potential-spof ${cursor:+--data-urlencode "cursor=$cursor"})"
  jq -r '.data.targets[].ref' <<<"$page"
  cursor="$(jq -r '.data.nextCursor // empty' <<<"$page")"
  [ -n "$cursor" ] || break
done
```

On the generated catalog of 10,000 entities this reads 3,001 rows in 7 pages. Send the same
sort and filters with every page.

## Stay on one snapshot

The service may move to a new snapshot between two requests. Take the id of the first answer and
send it with the others:

```sh
id="$(curl -s -H "$auth" "$api/api/v1/targets?limit=1" | jq -r .snapshot.id)"
curl -s -G -H "$auth" "$api/api/v1/dossier" -d snapshot="$id" -d ref=resource:default/db
```

The current snapshot and the one before it can be pinned. An older one answers `404`
`snapshot-not-held`, and its cursors `410` `cursor-gone`: start again without them.

## Ask for a dossier or a what-if

```sh
curl -s -G -H "$auth" "$api/api/v1/dossier" -d ref=resource:default/db -d format=md
curl -s -G -H "$auth" "$api/api/v1/whatif" -d remove=resource:default/db
curl -s -G -H "$auth" "$api/api/v1/whatif" \
  --data-urlencode 'removeEdge=component:default/w technical component:default/o1'
```

Here the parts of an edge are separated by spaces, not by commas as on the command line.

Over HTTP the lists of a dossier are cut at 20 items; the count beside each stays exact. Ask for
more, up to 500, with `listLimit`, or for fewer:

```sh
curl -s -G -H "$auth" "$api/api/v1/dossier" -d ref=resource:default/db -d listLimit=3 \
  | jq -c .impact.direct
```

```text
{"count":4,"ids":["component:default/o1","component:default/o2","component:default/p1"]}
```

## Handle a refusal

A refusal is `application/problem+json`. Test its `type`:

```text
{"type":"urn:target:problem:unauthorized","title":"A valid bearer token is required","status":401}
```

On `503` with a `Retry-After` header, wait that many seconds and send the request again.

## What commonly goes wrong

- **A misspelt parameter is ignored**, not refused: `limt=2` returns the default page. Compare
  `data.query` with what you meant.
- **A cursor is refused.** The sort or a filter changed since the page that gave it.
- **`latest` is refused** as a snapshot. Leave `snapshot` out instead. A diff needs two full ids,
  from `/api/v1/snapshots`.

The problem types: [Troubleshoot](troubleshoot.md#the-api-answers-a-problem). The routes and their
parameters: [HTTP API](../reference/http-api.md). Why the API is shaped this way:
[Architecture](../explanation/architecture.md#7-api-contract) §7.
