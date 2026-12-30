---
title: Serve the analysis and query it
description: Start target serve on your own machine with a token, check that it is ready, and ask it for the targets, a dossier, a path and a what-if with curl.
audience: users
status: active
updated: 2026-12-30
---

# Serve the analysis and query it

At the end of this lesson you will have a running `target serve`, and the answers of the previous
lessons over HTTP.

It takes about ten minutes.

## Before you start

Do [Your first analysis](01-your-first-analysis.md) first. You also need `curl` and `openssl`. In
a terminal at the root of the repository, set the path and the data directory as you did there,
and ingest the fixture:

```sh
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
export TARGET_DATA_DIR="$HOME/target-tutorial"
target ingest --from-file fixtures/backstage/shared-database
```

```text
snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
status: already stored, file left untouched, last-seen time updated
[...]
```

## 1. Make a token

Whoever calls the API must send a token. Generate one, and keep it in the environment of this
terminal only:

```sh
export TARGET_API_TOKEN="$(openssl rand -hex 32)"
echo "${#TARGET_API_TOKEN} characters"
```

```text
64 characters
```

## 2. Start the service

Start it in the background, on the loopback address, with its log in a file:

```sh
target serve --listen 127.0.0.1:8793 2> "$HOME/target-serve.log" &
serve_pid=$!
sleep 1
jq -c '{level, message}' "$HOME/target-serve.log"
```

```json
{"level":"INFO","message":"listening"}
{"level":"INFO","message":"no catalog is configured: the data directory is served as it is"}
{"level":"INFO","message":"serving the latest stored snapshot"}
```

The last line says it serves the latest snapshot of your data directory.

## 3. Check that it is alive and ready

```sh
api="http://127.0.0.1:8793"
curl -s "$api/healthz"; echo
curl -s "$api/readyz"; echo
```

```json
{"status":"ok"}
{"status":"ready"}
```

`/healthz` says the process answers, `/readyz` that it has a snapshot to serve. Neither needs the
token.

## 4. Ask without the token

```sh
curl -s "$api/api/v1/targets" | jq .
```

```json
{
  "type": "urn:target:problem:unauthorized",
  "title": "A valid bearer token is required",
  "status": 401
}
```

Everything under `/api/` refuses a caller without the token. Write a small function that sends it,
reading it from the environment:

```sh
get() { curl -s --header @- "$api/api/v1/$1" <<< "Authorization: Bearer $TARGET_API_TOKEN"; }
get snapshots | jq -c '.data[] | {id: .id[0:12], nodes, edges, served}'
```

```json
{"id":"4745972665a3","nodes":23,"edges":34,"served":true}
{"id":"b95e351a39e3","nodes":24,"edges":37,"served":false}
```

This time you get an answer: the snapshots of your data directory, and which one is served. If you
did the previous lesson, a second one is in your list.

## 5. Get the first target

```sh
get "targets?limit=1" | jq '.data.targets[0] | {ref, blastRadius: .blastRadius.count, qualifier: .blastRadius.qualifier, labels: [.labels[].displayText]}'
```

```json
{
  "ref": "resource:default/db",
  "blastRadius": 5,
  "qualifier": "upper bound over declared dependencies",
  "labels": [
    "Potential SPOF",
    "Shared resource"
  ]
}
```

It is `db`, with the values you know: a blast radius of 5, an upper bound over declared
dependencies, and the label "Potential SPOF".

## 6. Get its dossier

```sh
get "dossier?ref=resource:default/db" | jq -r '.questions[].text'
```

```text
`resource:default/db` is required by components of 3 teams across 3 systems. What happens to each when it is slow rather than down?
`resource:default/db` has 4 declared direct dependents: `component:default/o1`, `component:default/o2`, `component:default/p1` and `component:default/s1`. Which of them fail open, serve cached data or treat `resource:default/db` as optional?
```

These are the questions of the dossier of the second lesson: the service answers the document that
`target dossier --format json` prints.

## 7. Ask how one entity reaches another

`w` does not declare that it requires `db`. Ask through what it does:

```sh
get "graph/path?from=component:default/w&to=resource:default/db" | jq '.data | {found, length, nodes: [.nodes[].ref]}'
```

```json
{
  "found": true,
  "length": 2,
  "nodes": [
    "component:default/w",
    "component:default/o1",
    "resource:default/db"
  ]
}
```

`w` requires `o1`, and `o1` requires `db`: two declared dependencies.

## 8. Ask a what-if

```sh
get "whatif?remove=resource:default/db" | jq '.data.impact | {direct, transitive}'
```

```json
{
  "direct": [
    "component:default/o1",
    "component:default/o2",
    "component:default/p1",
    "component:default/s1"
  ],
  "transitive": [
    "component:default/w"
  ]
}
```

The same five entities as in the previous lesson: four that lose `db` directly, and `w` through them.

The service only reads. Try to write, and it refuses:

```sh
curl -s -X POST "$api/api/v1/targets" --header @- <<< "Authorization: Bearer $TARGET_API_TOKEN" | jq .
```

```json
{
  "type": "urn:target:problem:method-not-allowed",
  "title": "Only GET is allowed",
  "status": 405
}
```

## 9. Stop the service

```sh
kill "$serve_pid"
wait "$serve_pid"
tail -n 2 "$HOME/target-serve.log" | jq -c '{level, message}'
grep -c "$TARGET_API_TOKEN" "$HOME/target-serve.log"
```

The service ends cleanly, and the last command finds the token on 0 lines of its log:

```text
{"level":"INFO","message":"stopping: no new connection is accepted"}
{"level":"INFO","message":"stopped"}
0
```

Remove the log and the token:

```sh
rm "$HOME/target-serve.log"
unset TARGET_API_TOKEN
```

## What you have

- a service you can start on any data directory;
- the same answers from HTTP as from the command line, behind a token.

## Where to go next

- The next lesson, [See it in Backstage](05-see-it-in-backstage.md): the same service behind a
  user interface.
- [Run the service](../how-to/run-the-service.md): on your own catalog, read again on an interval.
- [Query the API with curl](../how-to/query-the-api.md): pages, filters and refusals.
- [HTTP API](../reference/http-api.md): every route, and the contract.
- [Architecture](../explanation/architecture.md#8-security-model): who may read what, and why.
