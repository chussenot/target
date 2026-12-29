---
title: Demo commands
description: The commands that show each slice working, on fixtures, on the generated catalog and against the Backstage test application.
status: active
updated: 2026-12-29
---

# Demo commands

Every command here runs as written from the repository root, after `mise install`. Each slice
adds its section.

## Slice 1: ingest and coverage

Build the binary once:

```sh
cargo build --release -p target-cli
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
export TARGET_DATA_DIR="$(mktemp -d)"
```

Ingest a fixture twice. The second run prints the same snapshot id and `status: already stored`:

```sh
target ingest --from-file fixtures/shared-database
target ingest --from-file fixtures/shared-database
```

Read the coverage report, as a table, as Markdown and as JSON:

```sh
target coverage
target coverage --format md
target coverage --format json | jq '.data | keys'
```

The report names the dangling relation (`component:default/extra-missing`), the API declared
with two providers (`api:default/extra-api`) and the component the type filter excluded
(`component:default/extra-lib`).

Against a real Backstage backend, started and stopped by the script (run `mise run backstage`
once before):

```sh
mise run live-test
```

It ingests twice, restarts the backend so that every entity gets a new uid, ingests again and
checks that the snapshot id did not change.

## Slice 2: targets, dossier, what-if, diff

These commands continue the shell of Slice 1: the binary is on the `PATH`, and `shared-database`
is the latest snapshot of `$TARGET_DATA_DIR`. Every analysis command reads a snapshot and writes
nothing; each takes `--format table|json|md` and `--snapshot <id|latest|path>`.

Rank the targets. Each dimension has its own column and there is no combined score: sort by any
of them, filter by kind or by label. `db` comes first, with a blast radius of 5, an upper bound
over declared dependencies, and the labels "Potential SPOF" and "Shared resource":

```sh
target targets
target targets --sort fan-out --kind component
target targets --label potential-spof --format md
target targets --format json | jq '.data.targets[0] | {ref, blastRadius, labels: [.labels[].id]}'
```

Read the dossier of one target: why it stands out, its impact, the surfaces to probe, the
questions to ask, what the catalog cannot tell, and how complete the catalog is around it:

```sh
target dossier resource:default/db
target dossier resource:default/db --format md --app-base-url https://backstage.example.com
target dossier resource:default/db --format json | jq '{questions: [.questions[].text], confidence: .confidence.level}'
```

Ask what the declared graph loses without some nodes and edges. Betweenness is recomputed only
on request. The stored snapshot is never changed: the last command prints the same snapshot id
with `status: already stored`.

```sh
target whatif --remove resource:default/db
target whatif --remove-edge component:default/w,technical,component:default/o1 --recompute-betweenness --format md
target ingest --from-file fixtures/shared-database
```

Compare two snapshots by id. The first line of an ingest report is `snapshot <id>`:

```sh
before="$(target ingest --from-file fixtures/linear-chain | head -n 1 | cut -d ' ' -f 2)"
after="$(target ingest --from-file fixtures/diamond | head -n 1 | cut -d ' ' -f 2)"
target diff "$before" "$after"
target diff "$before" latest --format json | jq '.data.nodes | {added: (.added | length), removed: (.removed | length)}'
```

The large catalog is generated, never committed (`fixtures/README.md`): 10,000 entities and
40,000 declared relations from the seed 20261229. Ingest it and rank its targets; the output is
the same bytes on one thread and on four:

```sh
catalog="$(mktemp -d)"
cargo run --release -p target-fixtures --bin generated-large -- "$catalog"
target ingest --from-file "$catalog"
target targets --list-limit 10
target targets --format json --threads 1 | sha256sum
target targets --format json --threads 4 | sha256sum
target dossier resource:default/db-00001 --format md --list-limit 5
```

Measure every command on it. Each line of the output is one measure: wall time, peak memory and
the size of the JSON output. It takes about a minute, the build apart:

```sh
mise run bench
```

## Slice 3: HTTP API

These commands continue the shell of Slice 1: the binary is on the `PATH`. `target serve` is the
same analysis behind HTTP: read-only, `GET` only, and every JSON body is the document the
matching command prints with `--format json`.

Ingest two fixtures into a data directory of their own and start the service on it, on loopback,
with a token. The token comes from the environment, never from a flag; without one the service
listens on loopback only. The log is one JSON object per line on standard error:

```sh
export TARGET_DATA_DIR="$(mktemp -d)"
before="$(target ingest --from-file fixtures/star | head -n 1 | cut -d ' ' -f 2)"
after="$(target ingest --from-file fixtures/shared-database | head -n 1 | cut -d ' ' -f 2)"
export TARGET_API_TOKEN="demo-token-not-a-secret"
api="http://127.0.0.1:8787"
auth="Authorization: Bearer $TARGET_API_TOKEN"
log="$(mktemp)"
target serve --listen 127.0.0.1:8787 2> "$log" &
serve_pid=$!
until curl -fsS "$api/readyz" > /dev/null 2>&1; do sleep 0.2; done
```

The probes need no token and say nothing but a status:

```sh
curl -s "$api/healthz"
curl -s "$api/readyz"
```

Everything under `/api/` needs the token. Without it the answer is `401`, a problem document
(RFC 9457), whatever was asked; with it, the targets of the snapshot served, `shared-database`: `db` first, with a blast radius of
5, an upper bound over declared dependencies.
A write method is `405` and changes nothing:

```sh
curl -s "$api/api/v1/targets" | jq '{type, title, status}'
curl -s -H "$auth" "$api/api/v1/targets" | jq -c '.data.targets[0] | {ref, blastRadius: .blastRadius.count, qualifier: .blastRadius.qualifier}'
curl -s -X POST -H "$auth" "$api/api/v1/whatif?remove=resource:default/db" | jq '{title, status}'
```

The snapshots of the data directory, newest first, and which one is served; the diff of the two,
which names them `from` and `to`; and the coverage report:

```sh
curl -s -H "$auth" "$api/api/v1/snapshots" | jq -c '.data[] | {id: .id[0:12], latest, served, nodes, edges}'
curl -s -H "$auth" "$api/api/v1/snapshots/diff?from=$before&to=$after" | jq '.data.nodes | {added: (.added | length), removed: (.removed | length)}'
curl -s -H "$auth" "$api/api/v1/coverage" | jq '.data | keys'
```

Page through the targets, three rows at a time, sorted by direct fan-in. `data.nextCursor` is
opaque and bound to its snapshot; a `limit` above 500 is a `400` that names the parameter.
Filters select rows and change no value. Every page carries `data.facets`, the values of the
facet filters with the number of targets of the whole snapshot that have each, and only the
groups its own rows cite:

```sh
page="$(curl -s -H "$auth" "$api/api/v1/targets?sort=-fan-in&limit=3")"
echo "$page" | jq -c '{matched: .data.matched, refs: [.data.targets[].ref]}'
cursor="$(echo "$page" | jq -r '.data.nextCursor')"
curl -s -H "$auth" "$api/api/v1/targets?sort=-fan-in&limit=3&cursor=$cursor" | jq -c '[.data.targets[].ref]'
curl -s -H "$auth" "$api/api/v1/targets?kind=resource&label=potential-spof" | jq -c '[.data.targets[] | {ref, labels: [.labels[].id]}]'
curl -s -H "$auth" "$api/api/v1/targets?limit=1" | jq -c '.data.facets.kind'
curl -s -H "$auth" "$api/api/v1/targets?limit=501" | jq '{status, parameter, detail}'
```

The dossier of `db`, as JSON and as Markdown. An entity ref travels as a query parameter. With
`format=md` the body is what `target dossier --format md` prints, and the snapshot id is in the
header `X-Target-Snapshot`:

```sh
curl -s -H "$auth" "$api/api/v1/dossier?ref=resource:default/db" | jq -c 'keys_unsorted'
curl -s -o /dev/null -D - -H "$auth" "$api/api/v1/dossier?ref=resource:default/db&format=md" | grep -i -E '^(content-type|x-target-snapshot):'
curl -s -H "$auth" "$api/api/v1/dossier?ref=resource:default/db&format=md" | sed -n '1,12p'
curl -s -H "$auth" "$api/api/v1/dossier?ref=resource:default/db&format=md" | cmp - <(target dossier resource:default/db --format md)
```

Over HTTP every list of a dossier that stands beside its count holds at most `listLimit` items
(default 20, at most 500) and the count stays exact: the dossier of a hub of a large catalog is
150 kB, where the command, which keeps whole lists, prints 1.4 MB. `db` has four direct
dependents:

```sh
curl -s -H "$auth" "$api/api/v1/dossier?ref=resource:default/db&listLimit=3" | jq -c '.impact.direct'
curl -s -H "$auth" "$api/api/v1/dossier?ref=resource:default/db&listLimit=501" | jq '{status, parameter, detail}'
```

The graph queries of the Topology Explorer. A neighbourhood holds at most 500 nodes and edges
and says whether it was truncated. A path follows requires-edges: `w` requires `db`
through `o1`, and nothing is offered the other way. The overview aggregates the declared
dependency edges by system and by domain:

```sh
curl -s -H "$auth" "$api/api/v1/graph/neighborhood?ref=resource:default/db&depth=2&direction=dependents" | jq -c '.data | {truncated, nodes: (.nodes | length), edges: (.edges | length)}'
curl -s -H "$auth" "$api/api/v1/graph/path?from=component:default/w&to=resource:default/db" | jq -c '.data | {found, length, nodes: [.nodes[].ref]}'
curl -s -H "$auth" "$api/api/v1/graph/path?from=resource:default/db&to=component:default/w" | jq -c '.data | {found, statement}'
curl -s -H "$auth" "$api/api/v1/graph/overview" | jq -c '.data.bySystem.edges[]'
```

What the declared graph loses without `db`, then without one dependency edge. An edge id holds
spaces, so curl encodes it. Nothing is removed anywhere: the snapshot id is the same after:

```sh
curl -s -H "$auth" "$api/api/v1/whatif?remove=resource:default/db" | jq '.data | keys'
curl -s -G -H "$auth" "$api/api/v1/whatif" --data-urlencode "removeEdge=component:default/o1 infrastructure resource:default/db" --data-urlencode "recomputeBetweenness=true" | jq -c '.data.removed'
curl -s -H "$auth" "$api/api/v1/targets" | jq -r '.snapshot.id' | grep -x "$after"
```

The contract. The OpenAPI document is generated from the handlers and is byte for byte the copy
committed as `openapi/target.openapi.json`, from which the Backstage plugin generates its types:

```sh
curl -s -H "$auth" "$api/api/v1/openapi.json" | jq '.paths | keys'
curl -s -H "$auth" "$api/api/v1/openapi.json" | cmp - openapi/target.openapi.json
```

Stop the service. It answers the requests in flight, then ends. Its log holds one record per
request, with the route, the status and the snapshot answered from, and never the token:

```sh
kill "$serve_pid"
wait "$serve_pid"
grep '"route":"/api/v1/targets"' "$log" | tail -n 1
tail -n 2 "$log"
! grep -q "$TARGET_API_TOKEN" "$log"
```

## The data gate, for the operator

Slice 1 ends with a decision only you can take: does your catalog declare enough to support the
analysis? TARGET needs no production credential from anyone but you.

1. Create a static token in your Backstage backend, restricted to reading the catalog:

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

   `plugin: catalog` alone would also allow deletes. A wrong permission name gives an empty
   catalog, which `ingest` refuses with an error rather than storing.

2. Run, from a machine that reaches the backend:

   ```sh
   export TARGET_CATALOG_TOKEN=...   # from your secret store, never on the command line
   target ingest --catalog-url https://backstage.example.com --data-dir ./target-data
   target coverage --data-dir ./target-data --format md > coverage.md
   ```

   Both commands only read. The token is never printed and never written to the snapshot.

3. Read `coverage.md`. What to look at first:

   | Line | Why it matters |
   |---|---|
   | Components with at least one outgoing dependency edge | Below roughly half, rankings mostly reflect who filled in the catalog |
   | Declared component types | Types that are not deployed units (`library`, `documentation`, `website`) belong in `--exclude-type` |
   | APIs declared with no provider, or with several | Several declared providers make every figure through that API an upper bound |
   | Findings by kind | Dangling relations and unknown relation types are catalog defects to hand to owners |
   | Entities with no owner or no system | Dossiers for these cannot name who to ask |
   | The breakdown by owner | Shows which teams the analysis can speak about and which it cannot |

4. Record the decision in `docs/reviews/data-gate.md` (continue, continue with a narrower
   scope, or fix the catalog first) and share `coverage.md` if you want the thresholds reviewed
   against it. The report contains entity names and owners: treat it as internal.
