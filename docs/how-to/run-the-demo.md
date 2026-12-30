---
title: Run the demo
description: Show the MVP end to end on fixtures with one command, read its eleven lines, and act on a line that is not ok.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Run the demo

`mise run demo` checks the eleven acceptance points of [the brief](../explanation/brief.md), §15,
on the fixtures of this repository, and prints one line for each. It needs no credential and no
catalog.

To learn the tool rather than show it, take the [tutorials](../tutorials/index.md).

## Before you start

- The pinned tools ([Install and build](install-and-build.md)). The demo builds the binary itself.
- For the demo with the service only: `mise run backstage` done once, and `127.0.0.1:7007` and
  `127.0.0.1:8793` free.

## Run it without the service

```sh
mise run demo -- --no-serve
```

It takes a few seconds after the build, starts nothing that stays, and exits with status 0 when
every check passes. CI runs this mode.

## Run it with the service

```sh
mise run demo
```

After the same checks it starts `target serve` and the Backstage test application, and checks the
proxy between them. It takes about a minute more. It then prints an address and waits:

1. Open <http://localhost:7007/target> and select **Enter** to come in as a guest.
2. <a id="slice-4-backstage-plugin"></a>Look at the two views:
   [See it in Backstage](../tutorials/05-see-it-in-backstage.md#3-open-the-targets-view), steps 3
   to 7, on the same catalog.
3. Press Ctrl-C once and wait for this line. It stops both processes and removes everything the
   demo wrote:

   ```text
   demo: every process of the demo is stopped; http://127.0.0.1:7007 and http://127.0.0.1:8793 are free
   ```

## Read the eleven lines

The output ends with a summary, one line per point: its number, its state, what was seen. Two of
them, from a run without the service:

```text
point  6 of 11  ok       db is a Potential SPOF: blast radius 5, an upper bound over declared dependencies, over 4 systems and 4 owners
[...]
point 10 of 11  not run  neither half here. The proxy, GET only, is checked by `mise run demo` without --no-serve; the Targets view and the Topology Explorer are driven in Chromium by `mise run e2e`, which no mode of the demo runs
```

| Point | Shows |
|---|---|
| 1 | the same catalog, ingested twice, gives one snapshot; read from a file and page by page over HTTP |
| 2 | the coverage report finds what the catalog declares badly |
| 3 | the graph is typed and directed, and ownership creates no path |
| 4 | the targets are ranked with no combined score, and each label has its evidence |
| 5 | "Cluster coupling" and "Cycle member" on the fixtures made for them |
| 6 | the shared database is a "Potential SPOF", with its blast radius, an upper bound |
| 7 | a dossier, as Markdown and as JSON |
| 8 | a what-if, which changes no stored snapshot |
| 9 | the same command twice prints the same bytes |
| 10 | Backstage: the proxy only |
| 11 | the [performance baseline](../explanation/studies/performance-baseline.md) is recorded; nothing is measured here |

## When a line is not `ok`

| You see | It means | Do |
|---|---|---|
| `not run`, on point 10 | the run had `--no-serve` | run `mise run demo` for the proxy |
| `proxy`, on point 10 | the proxy was checked, and the views were not: no mode of the demo draws them | run `mise run e2e`, which drives them in Chromium |
| `FAIL - ` and no summary | a check failed: the demo stops there, with status 1 | read the lines under `FAIL`, which say what was seen |
| `FAIL - http://127.0.0.1:7007 is free` | another process has the port, here the one of Backstage | stop that process and run the demo again |

To look at the files of a failed run, keep them. The demo prints where they are:

```sh
DEMO_KEEP=1 mise run demo -- --no-serve
```

## What the demo does not show

- A real catalog: [Take the data gate](take-the-data-gate.md).
- The time and the memory of each command: `mise run bench`.
- The deployment: [Deploy it on a local Kubernetes cluster](../tutorials/06-deploy-on-a-local-cluster.md).

The tasks named here: [Development harness](../reference/harness.md#tasks).
