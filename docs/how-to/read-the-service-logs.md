---
title: Read the service logs
description: Follow the refreshes in the log of target serve, find why the snapshot does not change, and trace one request.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Read the service logs

Find out what the service did, and why its snapshot is the one it is.

## Before you start

The standard error of `target serve`: one JSON object per line, and nothing else. To a file:

```sh
target serve --data-dir ./target-data 2> serve.log
```

## Follow the refreshes

```sh
jq -c 'select(.outcome) | {timestamp, outcome, entities, snapshot: .snapshot[0:12], reason}' serve.log
```

| `outcome` | Level | Means |
|---|---|---|
| `promoted` | info | the catalog had changed; the new snapshot is served |
| `unchanged` | info | the catalog was read and is the same |
| `refused` | warn | too few entities were read; the previous snapshot stays |
| `failed` | warn | the catalog could not be read; the previous snapshot stays |

## A refresh changes nothing

1. Look at the first records. `no catalog is configured: the data directory is served as it is`
   means there is no refresh at all: give `--catalog-url`.
2. Look at the last `outcome`:
   - `unchanged`: what changed in Backstage is not in what TARGET reads, or the backend has not
     processed it yet. Descriptions and annotations change no snapshot.
   - `refused`: `reason` has the numbers, for example `the catalog returned 3 entities, fewer
     than 50% of the 21 of the snapshot being served: refused by the collapse guard`. If the
     removal was intended, restart once with a lower `--collapse-threshold`.
   - `failed`: `reason` is the message `target ingest` would give. See
     [Troubleshoot](troubleshoot.md#ingest-fails).
3. No recent record: the next refresh is up to `--refresh-interval` seconds away.

## Trace one request

Every answer has an `x-request-id` header, and the log has the same value:

```sh
jq -c 'select(.request_id == "3bb9-4")' serve.log
```

```text
{"timestamp":"2026-12-30T07:49:02.438635Z","level":"INFO","message":"request","request_id":"3bb9-4","method":"GET","route":"/api/v1/targets","status":200,"duration_ms":0,"snapshot":"4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7","target":"target_cli::serve::middleware"}
```

The route is a template: the log holds no parameter, so no entity name. `unmatched` is a path no
route has.

## What commonly goes wrong

- **The probes are not in the log.** They are at `debug`: `--log-level debug`.
- **No refresh record either.** `--log-level warn` hides `promoted` and `unchanged`.

The options: [`target serve`](../reference/cli.md#target-serve). Its limits and defaults:
[Configuration](../reference/configuration.md#service).
