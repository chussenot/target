---
title: Use the output in scripts
description: Read the JSON of the commands with jq, stop on the exit status, and compare outputs byte for byte.
audience: users
status: active
updated: 2026-12-30
---

# Use the output in scripts

Feed TARGET's results to another tool.

## Before you start

`jq`, and a snapshot. The outputs are from the fixture `shared-database`.

## Read the JSON

Ask for `--format json`. The text and Markdown formats are for people.

```sh
target targets --data-dir ./target-data --format json \
  | jq -r '.data.targets[] | select(any(.labels[]; .id == "potential-spof"))
           | [.ref, .blastRadius.count, .owner // "no declared owner"] | @tsv'
```

```text
resource:default/db	5	group:default/team-data
```

The JSON of the commands is never cut: `--list-limit` does not act on it. When you pass a blast
radius on, pass on `blastRadius.qualifier` too: `upper bound over declared dependencies`.

## Stop on a failure

`0` is success, `1` a failure with one line on standard error, `2` a command line that could not be
read. In a pipe, the shell reports the last command only unless you ask otherwise:

```sh
set -euo pipefail
target coverage --data-dir ./target-data --format json \
  | jq -r '.data.dependencyEdges.withOutgoing | "\(.count) of \(.of) components declare an outgoing dependency edge"'
```

```text
5 of 8 components declare an outgoing dependency edge
```

## Act only when the catalog changed

The snapshot id is the hash of the content, and the first line of `ingest`:

```sh
before="$(cat ./target-data/latest 2>/dev/null || true)"
after="$(target ingest --from-file fixtures/backstage/shared-database --data-dir ./target-data | awk 'NR == 1 { print $2 }')"
[ "$before" = "$after" ] || target diff "${before:-latest}" "$after" --data-dir ./target-data --format json > changes.json
```

## Compare two outputs

The same snapshot, version and options give the same bytes, whatever `--threads` says:

```sh
target targets --data-dir ./target-data --threads 1 --format json | sha256sum
target targets --data-dir ./target-data --threads 4 --format json | sha256sum
```

Compare whole files from **one data directory**. The output holds the time the snapshot was first
ingested, which differs between two directories even when the id is the same.

## What commonly goes wrong

- **Exit status `1` and no message, with `| head`.** The reader closed the pipe before the output
  ended. Read it all, or write to a file first.
- **A filter gives an empty list with status `0`.** Check `.data.matched`, and give
  [full entity refs](sort-and-filter-targets.md#filter).

The fields: [Output documents](../reference/output-documents.md).
