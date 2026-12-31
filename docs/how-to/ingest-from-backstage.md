---
title: Ingest a catalog from Backstage
description: Create a read-only token restricted to the catalog, read the catalog over HTTP into one snapshot, check what was read, and look at it in a local Backstage.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Ingest a catalog from Backstage

Read the catalog of a running Backstage into one snapshot. TARGET sends `GET` requests only.

The commands below were run against the mock catalog of this repository. One real catalog was
read since, for the [data gate](../explanation/reviews/data-gate.md).

## Before you start

- The `target` binary on your path ([Install and build](install-and-build.md)).
- A machine that reaches the Backstage **backend** directly. `ingest` ignores the proxy
  variables (`HTTP_PROXY`, `HTTPS_PROXY`) and follows no redirect.
- The right to change the backend's configuration, for the token.

## Steps

1. Generate a token and keep it in your secret store:

   ```sh
   openssl rand -hex 24
   ```

2. Declare it in the `app-config.yaml` of the backend, restricted to reading the catalog. The
   value comes from the backend's environment:

   ```yaml
   backend:
     auth:
       externalAccess:
         - type: static
           options:
             token: ${TARGET_CATALOG_TOKEN}
             subject: target
           accessRestrictions:
             - plugin: catalog
               permission: catalog.entity.read
   ```

   Keep both lines of the restriction: `plugin: catalog` alone also allows deletes. Restart
   the backend.

3. On the machine that runs `target`, put the same token in the environment. It has no flag.
   This reads it without leaving it in the shell history:

   ```sh
   read -rs TARGET_CATALOG_TOKEN && export TARGET_CATALOG_TOKEN
   ```

4. Ingest:

   ```sh
   target ingest --catalog-url https://backstage.example.com --data-dir ./target-data -v
   ```

   Give the backend's base URL, without `/api/catalog`. A path prefix is kept.

## Check it worked

The first line is the snapshot id, and the counts are those of your catalog. On the mock
catalog, with the fixture `shared-database` served three entities to a page:

```text
snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
status: stored
source: http://127.0.0.1:8901
data directory: ./target-data
nodes: 23
edges: 34
findings: 2 (dangling 1, multi-provider-api 1)
entities by kind: api 1, component 9, domain 1, group 6, resource 1, system 5
kinds ingested: api, component, domain, group, resource, system, user
drift: none seen
```

`-v` adds the fetch on standard error:

```text
fetch: 1 attempts, 16 requests, 0 repeated after a 429, a 5xx or a transport failure
fetch: 0 duplicate entities dropped, 0 entities without a readable ref, 0 unreadable identities in pass 2
```

Run it again: an unchanged catalog prints the same id and `already stored`.

## See the snapshot in a local Backstage

To look at what you ingested in the two views of the plugin, without installing the plugin in
your Backstage, serve the snapshot to the test application of this repository. It needs a clone,
`mise run backstage` done once, and ports `8080` and `7007` of the loopback address free.

1. From the root of the repository, in one shell, so that both processes get the same token:

   ```sh
   export TARGET_API_TOKEN="$(openssl rand -hex 24)"
   export TARGET_CATALOG_TOKEN="$(openssl rand -hex 24)"
   target serve --data-dir ./target-data --listen 127.0.0.1:8080 &
   mise run backstage-start
   ```

   `--data-dir` is the directory `ingest` wrote; the service serves its latest snapshot.
   `TARGET_CATALOG_TOKEN` is here the token of the test application's own catalog, not the one
   of step 3: any value of 8 characters or more.

2. Open <http://localhost:7007/target> and select **Enter** to come in as a guest. The snapshot
   id shown in the Targets view is the one `ingest` printed.

3. Stop the application with Ctrl-C, then the service:

   ```sh
   kill %1
   ```

The views show your catalog; the catalog pages of the test application still hold its own
example entities, so a link from a target to its catalog page finds nothing.

| Symptom | Do |
|---|---|
| "Access was refused" in the views | The two processes do not share `TARGET_API_TOKEN`: stop both, start both from one shell |
| `listen EADDRINUSE: address already in use 127.0.0.1:7007` | An earlier application still holds the port. Ctrl-Z only suspends it: stop it with `kill -9 "$(lsof -ti tcp:7007)"` |
| The service listens on another port | Set `TARGET_URL=http://127.0.0.1:<port>` for `mise run backstage-start` |

After a new `ingest` into the same directory, restart the service.

## When the backend's certificate comes from a private CA

Name the CA bundle, in PEM, for the command:

```sh
SSL_CERT_FILE=/etc/ssl/private-ca.pem target ingest --catalog-url https://backstage.example.com
```

`SSL_CERT_DIR` works too, for a directory prepared with `openssl rehash`. Both were checked
with a CA made for the test, not with a company's. A certificate that is not trusted is
reported as `no connection to the catalog`, the same words as a host that does not answer.

## What commonly goes wrong

| Message | Do |
|---|---|
| `the catalog answered 401 …: the token was refused` | Compare the token of the backend with yours; restart the backend after a change |
| `the catalog returned zero entities of the ingested kinds` | The permission name in step 2 is wrong: it must be `catalog.entity.read` |
| `the catalog answered 302 …: a redirect, which is not followed` | You gave the address of a sign-in page or of a load balancer. Give the backend's own URL |
| `no connection to the catalog; retries exhausted` | Host, port, network or certificate: see the section above |

Every other message: [Troubleshoot](troubleshoot.md). After any failure no snapshot was written
and the exit status is `1`.

To watch an ingest that is slow or that stops, add `--debug`: each request to the catalog, its
status, the size of each page, every wait and every step are printed on standard error as
they happen. The token and the entities are never printed.

## Next

[Read a coverage report](read-a-coverage-report.md) before anything else.

More on the local application: [Run the plugin in a browser](run-the-plugin-in-a-browser.md).
To serve a snapshot for others: [Run the service](run-the-service.md).

The options: [`target ingest`](../reference/cli.md#target-ingest). Retries and time limits:
[Configuration](../reference/configuration.md#fixed-behaviour-of-the-catalog-client). Why this
token and its restriction: [ADR 0004](../explanation/decisions/0004-catalog-access.md).
