---
title: Run the service
description: Start target serve on a data directory or in front of a catalog it reads again on an interval, check it, and stop it.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Run the service

Serve the analysis over HTTP. The service answers `GET` only and changes nothing.

## Before you start

The `target` binary on your path, and either a data directory with a snapshot or a catalog with
[its token](ingest-from-backstage.md).

## Serve a snapshot you ingested

1. Generate the token clients will send. Keep it: the clients need the same value.

   ```sh
   export TARGET_API_TOKEN="$(openssl rand -hex 24)"
   ```

   Without it the service has no authentication and listens on loopback only.

2. Start it:

   ```sh
   target serve --data-dir ./target-data --listen 127.0.0.1:8080
   ```

An `ingest` you run later on the same directory is not picked up: restart the service, or let it
read the catalog itself.

## Let it read the catalog

Give the URL, and the catalog token in the environment:

```sh
read -rs TARGET_CATALOG_TOKEN && export TARGET_CATALOG_TOKEN
target serve --data-dir ./target-data \
  --catalog-url https://backstage.example.com --refresh-interval 900
```

It reads the catalog at the start and then on the interval. A refresh that fails, that reads
nothing, or that reads fewer than half the entities of the snapshot being served is refused, and
the previous snapshot stays. After an intended large removal, lower
`--collapse-threshold` for one start.

This was run against the mock catalog of this repository, not against a real one.

## Listen beyond loopback

```sh
target serve --data-dir ./target-data --listen 0.0.0.0:8080
```

The service speaks plain HTTP: put TLS in front of it. Without `TARGET_API_TOKEN` it refuses
to start.

## Check it worked

```sh
curl http://127.0.0.1:8080/healthz
curl http://127.0.0.1:8080/readyz
```

```text
{"status":"ok"}
{"status":"ready"}
```

`/readyz` answers `503` and `{"status":"not ready"}` until a snapshot is served. Then
[query the API](query-the-api.md).

## Stop it

Ctrl-C, or `kill <pid>`. It finishes the requests in flight and exits with status `0`.

## What commonly goes wrong

| Message | Do |
|---|---|
| `a token is required to listen beyond loopback` | Set `TARGET_API_TOKEN` |
| `cannot listen on …: Address already in use` | Another process has the port: choose another |
| `the catalog token is missing` | A catalog URL is set, perhaps by `TARGET_CATALOG_URL`: set `TARGET_CATALOG_TOKEN` too, or unset the URL |

Every option: [Command line](../reference/cli.md#target-serve). In a cluster:
[Deploy on Kubernetes](deploy-on-kubernetes.md). What protects it, and what does not:
[Architecture](../explanation/architecture.md#8-security-model) §8.
