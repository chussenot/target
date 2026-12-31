---
title: Configuration
description: Every setting of target in one table, with its flag, its environment variable, its default and the commands that read it.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Configuration

There is no configuration file. A flag wins over its environment variable. What each option does
in detail: [Command line](cli.md).

## Tokens

They have no flag, are never printed and are never stored.

| Variable | Read by | Default |
|---|---|---|
| `TARGET_CATALOG_TOKEN` | `ingest` and `serve`, with a catalog URL | none: they refuse to start without it |
| `TARGET_API_TOKEN` | `serve` | none: no authentication, loopback only |

## Everywhere

| Flag | Variable | Default | Read by |
|---|---|---|---|
| `--data-dir` | `TARGET_DATA_DIR` | `data` | all but `completions`, `proposal validate`, `proposal export` and `result attach` |
| `--catalog-url` | `TARGET_CATALOG_URL` | none | `ingest`, `serve` |
| `--app-base-url` | `TARGET_APP_BASE_URL` | none | `dossier`, `serve` |
| `--retention` | | 30 | `ingest`, `serve` |
| `--threads` | | the parallelism available | `targets`, `dossier`, `whatif`, `proposal draft`, `proposal status`, `serve` |

## Analysis

Read by `coverage`, `targets`, `dossier`, `whatif`, `proposal draft`, `proposal status` and `serve`.

| Flag | Default |
|---|---|
| `--exclude-type` | `library` |
| `--platform-entity` | none |
| `--top-percent` | 5 |
| `--fan-in-floor` | 5 |
| `--fan-out-floor` | 5 |
| `--transit-floor` | 5 |
| `--potential-spof-floor` | 5 |
| `--separated-floor` | 5 |

`dossier` also has `--edge-limit`, 10, and `--neighbor-share`, 0.5.

## Export of a proposal

Read by `proposal export`, and by `serve` for the package route.

| Flag | Variable | Default |
|---|---|---|
| `--allow-environment` | `TARGET_ALLOWED_ENVIRONMENTS`, names separated by commas | none: no environment is allowed, and every export is refused |

`--to` and `--output` have no default and must be given.

## Stored proposals

Read by `proposal status` and `serve`.

| Argument or flag | Variable | Default |
|---|---|---|
| `<DIR>` of `proposal status` | `TARGET_PROPOSALS_DIR` | none: one of the two must be given |
| `--proposals-dir` of `serve` | `TARGET_PROPOSALS_DIR` | none: no stored proposal is served |

At most 1,000 files are read, each of at most 262,144 bytes, and 16 MiB in all, in the order of their
names. The others are listed as unread.

## Output

| Flag | Default |
|---|---|
| `--snapshot` | `latest` |
| `--format` | `table`; `text` for `proposal validate`, `yaml` for `proposal draft` |
| `--list-limit` | 25 for `coverage`, 20 for `dossier`, 50 for `targets`, `whatif` and `diff` |
| `--sort` | `blast-radius` |

## Service

| Flag | Default | Accepts |
|---|---|---|
| `--listen` | `127.0.0.1:8080` | an address and a port |
| `--log-level` | `info` | `error`, `warn`, `info`, `debug`, `trace` |
| `--refresh-interval` | 300 seconds | 1 or more |
| `--collapse-threshold` | 50 percent | 0 to 100 |
| `--whatif-concurrency` | 2 | 1 to 64 |

## Fixed limits of the service

| Limit | Value |
|---|---|
| request time | 30 s |
| request head | 16 KiB, 64 headers, received within 10 s |
| query | 128 parameters, 512 bytes a value |
| page of targets | 50 rows by default, 500 at most |
| removals of a what-if | 50 |
| snapshot listings and diffs at once | 2; one more is answered `503` |
| readings of the proposals directory at once | 2; one more waits |
| time given to open connections at a stop | 10 s |

## Fixed behaviour of the catalog client

| Behaviour | Value |
|---|---|
| page size | 500 entities |
| connection, request | 10 s, 60 s |
| `5xx` or no connection | 4 retries, waiting 0.5 s and then twice as long each time |
| `429` | 5 retries, `Retry-After` honoured up to 120 s |
| `401`, `403`, other `4xx`, redirect | no retry |
| `HTTP_PROXY`, `HTTPS_PROXY` | ignored |

## Read by the TLS library

`SSL_CERT_FILE` (a PEM bundle) and `SSL_CERT_DIR` (hashed directories). When one is set, the
certificates of the system are not read.
