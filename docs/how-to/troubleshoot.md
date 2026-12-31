---
title: Troubleshoot
description: Find a symptom of target by its message or problem type, and what to do about it.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# Troubleshoot

Find your message below. Each one was provoked on this version, unless its line says otherwise.
`target` writes one line on standard error, starting with `error:`.

## Ingest fails

No snapshot was written, and the exit status is `1`.

| Message contains | Cause | Do |
|---|---|---|
| `the catalog token is missing` | `TARGET_CATALOG_TOKEN` is not set | Export it: [Ingest from Backstage](ingest-from-backstage.md) |
| `cannot be sent as an HTTP header` | the token holds a line break | Export it again, without one |
| `answered 401` or `answered 403` | the backend refuses the token | Compare it with the backend's; it is not retried |
| `answered 302` | the URL leads to a sign-in page or another host | Give the backend's own URL |
| `answered 404` | the URL is not a Backstage backend, or its path is wrong | Give the base URL, without `/api/catalog` |
| `a body that is not a by-query page` | something other than the catalog answered `200` | The same |
| `rate limited, retries exhausted` | `429`, six times | Try later |
| `answered 500 …: retries exhausted` | the backend fails | Read the backend's log |
| `no connection to the catalog; retries exhausted` | host, port, network, **or a certificate that is not trusted** | Try `curl` from the same machine; for a private CA set `SSL_CERT_FILE` |
| `zero entities of the ingested kinds` | the token lacks `catalog.entity.read` | Correct the permission name in the backend |
| `it is not an absolute URL` | no `https://` | Add it |
| `it carries credentials` | `user:password@` in the URL | Remove it; the token comes from the environment |
| `is neither entity YAML nor a canonical graph file` | wrong file | [Ingest from files](ingest-from-files.md) |
| `cannot be written` | the data directory | Check its owner and that its parent exists |

## An analysis command fails

The exit status is `1`.

| Message contains | Do |
|---|---|
| ``no snapshot matches `latest`: nothing was ingested`` | Ingest first, or give the right `--data-dir` |
| `no snapshot matches` an id | Give all 64 digits |
| `is not an entity of the snapshot` | Check the ref, its kind included |
| `is an excluded type` | It is never a target: [Exclude component types](exclude-component-types.md) |
| `can be removed`, `is not a declared edge` | [Ask a what-if](ask-a-what-if.md) |
| `was modified after it was written`, `is not a snapshot file` | The file was edited or damaged: restore it, or remove it and ingest again |
| `is not a record of this store` | The file `latest` was edited: ingest again |
| `Permission denied` | Only the user that ingested can read the data directory |

Exit status `2` means the command line could not be read; the message lists the accepted values.

## A proposal or a result is refused

The exit status is `1` and no file was written. `proposal draft` is the exception: a label that gives no
draft is an answer, with the status `0` and its reason on standard output.

| Message contains | Do |
|---|---|
| `the document is not a valid proposal` | Read the reasons on standard output: [Invalid](../reference/experiment-proposals.md#invalid) |
| `incomplete:` | Supply each field it names: [Complete a draft and store it](complete-a-draft-and-store-it.md) |
| `environment-not-allowed:` | Name the environment with `--allow-environment`, once you have checked it is the one you mean |
| `unsupported-parameter:`, `unsupported-fault:` | The export takes a Deployment, one `key=value` selector and pod deletion only: [Command line](../reference/cli.md#target-proposal-export) |
| `litmus-version-mismatch:` | The proposal names another Litmus version than the one the export writes for |
| `the output directory`, then `is not empty` or `is in a directory that does not exist` | Give a new directory in one that exists |
| `the result belongs to`, `the run is not finished`, `the file is not a ChaosResult`, `an engine created again` | [Attach the result of a run](attach-a-result.md#what-commonly-goes-wrong) |
| `exists and is not this result` | The result file was edited. Restore it from the history of your repository |
| `the proposals directory`, then `No such file or directory` | Correct the path, or `TARGET_PROPOSALS_DIR` |

`no proposals directory: give one` has the status `2`: name the directory, or set `TARGET_PROPOSALS_DIR`.

In the report of `proposal status`, a proposal that is not listed is under one of two headings: its file
could not be read, or `Several files have one id`. Keep one file for each id in a directory.

## The output is not what you expect

| Symptom | Cause |
|---|---|
| no edges after an ingest from files | the files have no `relations`: [Ingest from files](ingest-from-files.md) |
| no rows with a filter | the value is not a full entity ref |
| a third of the catalog is "Potential SPOF" | [Tune the label thresholds](tune-label-thresholds.md) |
| exit status `1` with no message | the reader of the pipe stopped early |

## The service does not start

| Message contains | Do |
|---|---|
| `a token is required to listen beyond loopback` | Set `TARGET_API_TOKEN` |
| `Address already in use` | Choose another port with `--listen` |
| `the catalog token is missing` | Set `TARGET_CATALOG_TOKEN`, or unset `TARGET_CATALOG_URL` |

## The service is not ready

`/readyz` answers `503`, and so does every path under `/api/v1`. The log says why:

| Record | Do |
|---|---|
| `the data directory holds no snapshot: not ready` | Without a catalog, ingest and restart. With one, wait for the first refresh |
| `the latest stored snapshot cannot be served: not ready` | `reason` names the file |
| `refresh failed: no snapshot is served yet` | `reason` is a message of [Ingest fails](#ingest-fails) |

When the snapshot is old: [A refresh changes nothing](read-the-service-logs.md#a-refresh-changes-nothing).

## The API answers a problem

The `type` is `urn:target:problem:` followed by:

| Type | Status | Do |
|---|---|---|
| `unauthorized` | 401 | Send `Authorization: Bearer <token>`, with the service's token |
| `invalid-parameter` | 400 | Read `parameter` and `detail` |
| `route-not-found` | 404 | Check the path |
| `not-found` | 404 | The entity or the edge is not in the snapshot |
| `proposal-not-stored` | 404 | `detail` says why: no proposals directory is configured, no stored file has the id, or several have it |
| `snapshot-not-held` | 404 | Drop `snapshot`: the service holds the current one and the one before |
| `method-not-allowed` | 405 | Send `GET` |
| `cursor-gone` | 410 | Start again without the cursor |
| `body-refused` | 413 | Send no body |
| `no-snapshot` | 503 | See [The service is not ready](#the-service-is-not-ready) |
| `busy` | 503 | Wait the seconds of `Retry-After` |
| `timeout` | 503 | Not provoked. Ask for less, or without `recomputeBetweenness` |
| `internal` | 500 | On a route of stored proposals, the proposals directory cannot be read: the log says why. Elsewhere not provoked. Report it with the `x-request-id` |

`431` with no problem document means the request head is larger than 16 KiB.

## The plugin shows an error

What each message of the views means: [Install the plugin](install-the-plugin.md#what-commonly-goes-wrong).
In the browser's network panel, a `504` on `/api/proxy/target/…` comes from the Backstage proxy:
nothing answers at the address of its `target` key. Start the service, or correct the address; in
a cluster, check the NetworkPolicy too.

## See also

The statuses: [Exit status](../reference/exit-status.md). What the output does and does not say:
[How to read what TARGET says](../explanation/reading-the-output.md).
