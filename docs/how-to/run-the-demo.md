---
title: Demo commands
description: One command that shows the MVP end to end on fixtures, then the commands that show each slice working, on fixtures, on the generated catalog and against the Backstage test application, and where to click in the plugin.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Demo commands

Every command here runs as written from the repository root, after `mise install`. One command
shows the whole product; the sections after it take each slice by hand.

## One command

```sh
mise run backstage    # once: installs the Node dependencies, checks the plugin, builds the test application
mise run demo
```

`mise run demo` (`scripts/demo.sh`) needs no credential and no catalog: it reads the fixtures of
this repository from their files and, for point 1, from the mock catalog of the integration
tests, started on a loopback port for the time of two ingests. It builds `target`, then shows
the start of what each command prints, checks its exit status and the shape of its output, and
prints one line for each of the eleven acceptance points of brief §15:

| Point | What the demo runs and checks |
|---|---|
| 1 | `ingest` of `shared-database` twice from its file: one snapshot id, the second run finds it stored. Then twice over HTTP from the mock catalog (`crates/target-cli/examples/mock_catalog.rs`), which serves the 23 entities three to a page: 16 requests a run, every one but the first of each pass with a cursor, and the snapshot id is the one of the file. With the service, also twice over the catalog API of the test application, which fits in one page |
| 2 | `coverage`: the dangling relation, the API declared with two providers, the excluded library |
| 3 | the snapshot holds typed, directed edges, ownership and containment among them; `db`, which has an owner and a system, has an empty exposure; `o1` and `o2`, which declare one owner and one system, are in neither the impact nor the exposure of each other, and are two islands of one node once `db` and `w`, which they share, are removed |
| 4 | `targets`: ranked by blast radius, no combined score, every label with its rule and its evidence |
| 5 | "Cluster coupling" on the two ends of `bridge`, "Cycle member" on the three nodes of `cycle` |
| 6 | `db` of `shared-database` is a "Potential SPOF": blast radius 5, an upper bound over declared dependencies, by system and by owner |
| 7 | `dossier` of `db` as Markdown and as JSON: shared resource, questions, unknowns, confidence; the dossier of an API of `self-consumption`: its operation and its consumers |
| 8 | `whatif --remove resource:default/db`: before and after, and no snapshot file changed by a byte |
| 9 | six commands run twice print the same bytes; `targets` on one thread and on four |
| 10 | the proxy half only, and only with the service: through the proxy of Backstage, `401` without a credential, the targets with a guest's, `404` to a `POST`, the service saw `GET` only, and the page of the plugin answers `200`. The line says `proxy`, not `ok`: the demo draws no view. The Targets view and the Topology Explorer are driven in Chromium by `mise run e2e`, which the demo does not run, and are then yours to open |
| 11 | the [performance baseline](../explanation/studies/performance-baseline.md) is recorded; the demo reads it and measures nothing |

It also runs `diff` on the snapshots of `linear-chain` and `diamond`.

Then it starts `target serve` on `shared-database`, on `127.0.0.1:8793`, and the test
application of `backstage/`, whose proxy forwards to it; the two tokens are made for the run
and never printed. After about a minute it prints the URL, <http://localhost:7007/target>, and
waits: [Slice 4](#slice-4-backstage-plugin) says what to look at in the two views. Ctrl-C stops
both processes and removes the temporary directory everything was written to.

Without the service, and without Node or a fixed port, in about two seconds after the build:

```sh
mise run demo -- --no-serve
```

That mode says "not run" for point 10 and exits 0: the proxy is checked by the demo with the
service, the views in a browser by `mise run e2e`. Three things no mode of the demo shows: the
two views driven, which is `mise run e2e`; a real catalog API of more than one page, which
nothing in this repository ever read (`mise run live-test` reads the 18 entities of the test
application in one page; pages are followed against the mock catalog only, here and in
`crates/target-cli/tests`); and a measure, which `mise run bench` takes.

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

Measure every command on it, the service, and all of it again on a denser catalog with one
large cycle. Each line of the output is one measure. It takes about three minutes, the build
apart; the recorded run is the [performance baseline](../explanation/studies/performance-baseline.md):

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
(default 20, at most 500) and the count stays exact: the dossier of the hub of
`generated-large` is 154 kB, where the command, which keeps whole lists, prints 2.2 MB of
JSON. `db` has four direct dependents:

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

## Slice 4: Backstage plugin

These commands continue the shell of Slice 1: the binary is on the `PATH`. The plugin of
`plugins/backstage-plugin-target` shows the same analysis in Backstage, in two views. It calls
`target serve` through the Backstage proxy and nothing else: the browser never holds the TARGET
token and never calls the service.

Ingest a fixture and start the service where the proxy of the test application looks for it,
`127.0.0.1:8080`:

```sh
export TARGET_DATA_DIR="$(mktemp -d)"
target ingest --from-file fixtures/shared-database
export TARGET_API_TOKEN="demo-token-not-a-secret"
target serve --listen 127.0.0.1:8080 2> /dev/null &
serve_pid=$!
until curl -fsS http://127.0.0.1:8080/readyz > /dev/null 2>&1; do sleep 0.2; done
```

Start the test application of `backstage/` ([harness](../reference/harness.md)). The first run installs the
Node dependencies; every run checks the plugin and builds the application before the backend
starts, about a minute. The backend reads `TARGET_API_TOKEN` from the environment exported above
and adds it to what it forwards; `TARGET_CATALOG_TOKEN` is the token of the catalog, which this
demo does not use but without which the backend refuses to start:

```sh
backstage_log="$(mktemp)"
TARGET_CATALOG_TOKEN="demo-catalog-token" mise run backstage-start > "$backstage_log" 2>&1 &
backstage_pid=$!
until curl -fsS http://127.0.0.1:7007/target > /dev/null 2>&1; do sleep 1; done
```

The proxy, before the browser. It asks for a Backstage credential: without one the answer is
`401` and the service is not called. With the credential of a guest it adds the TARGET token and
forwards: `db` first, with a blast radius of 5. It forwards `GET` only: a `POST` is `404`:

```sh
proxy="http://127.0.0.1:7007/api/proxy/target"
curl -s -o /dev/null -w '%{http_code}\n' "$proxy/api/v1/targets"
guest="$(curl -s -X POST http://127.0.0.1:7007/api/auth/guest/refresh | jq -r .backstageIdentity.token)"
curl -s -H "Authorization: Bearer $guest" "$proxy/api/v1/targets" | jq -c '.data.targets[0] | {ref, blastRadius: .blastRadius.count}'
curl -s -o /dev/null -w '%{http_code}\n' -X POST -H "Authorization: Bearer $guest" "$proxy/api/v1/whatif?remove=resource:default/db"
```

Now the browser: open <http://localhost:7007/target> and select **Enter** to come in as a guest.

**Targets** is the view the navigation entry TARGET opens.

![The Targets view on the shared-database fixture](images/slice-4-targets.png)

- Under the tabs, the view states its snapshot: the id `target ingest` printed, the ingestion
  time, and "Excluded from the dependency projection: library components (1)".
- The table lists the 10 targets in the order the service ranks them, by blast radius, `db`
  first: kind, declared system and owner, its labels "Potential SPOF" and "Shared resource", and
  one column per ranking dimension. The header of the blast radius says "upper bound over
  declared dependencies". No column combines the dimensions.
- Select the header **Fan-in**: the service is asked for that order, and the rows come back
  sorted by it, `db` first with 4. Select it again for the ascending order.
- Open the facet **Kind** and choose "Resource (1)": the service is asked for the filtered list,
  "Active facets: Kind: Resource" appears, and `db` is the only row, with the values it had.
  **Clear facets** brings the 10 rows back.

Select the name `db`: its dossier opens above the table, read from the same snapshot.

![The dossier of db](images/slice-4-dossier.png)

- The dossier gives the labels with their evidence, the impact (what requires `db`: 4 entities
  directly, 5 in all, each count an upper bound over declared dependencies), the exposure, the
  surfaces, the questions, the unknowns and the confidence. **Show the Markdown form** shows the
  document `target dossier --format md` prints, as text.
- At the end of the dossier, **Run the what-if** asks the service for the declared graph without
  `db`: the entities that lose a required dependency, by system, domain and owner, and the
  connected components before and after. "Nothing was modified": the table and the snapshot id
  are what they were.
- **Catalog Graph rooted at this entity** and **Catalog entity page** lead to the pages of
  Backstage. The entities of a fixture are not in the catalog of the test application, so
  Backstage has nothing to show for them on those two pages here; `mise run e2e` follows the
  link on a snapshot of the catalog of the application itself.

In the dossier, select **Open in the Topology Explorer**.

![The Topology Explorer centred on db, with o1 selected](images/slice-4-explorer.png)

- The explorer opens centred on `db`, on the snapshot of the dossier, and states the snapshot
  and the exclusions as the Targets view does.
- It draws the neighbourhood the service returns, 5 entities and 4 declared dependency edges,
  each arrow from the entity that requires to the entity that is required, the entities of a
  declared system in a box. It never draws the whole catalog.
- Under the canvas, "The same neighborhood as text" lists every entity and every edge drawn, for
  a screen reader and the keyboard. Select `o1` there, or on the canvas: its declared type,
  owner and system are shown, with "1 more not shown".
- **Expand its neighbors** asks the service for the neighbourhood of `o1` and adds `w`, which
  requires it, to what is drawn.
- The tab **Topology Explorer**, with no entity chosen, shows a search field and the catalog
  aggregated by declared system and domain, never entity by entity.

What the views say when the service is not there. Stop it, then select **Retry** in the
explorer or reload the page: "TARGET is unavailable", with a retry, and no table or canvas shown
as a result. Through the proxy the answer is `504`:

```sh
kill "$serve_pid"
wait "$serve_pid"
curl -s -o /dev/null -w '%{http_code}\n' -H "Authorization: Bearer $guest" "$proxy/api/v1/targets"
```

Start it again and select **Retry**: the view loads.

```sh
target serve --listen 127.0.0.1:8080 2> /dev/null &
serve_pid=$!
until curl -fsS http://127.0.0.1:8080/readyz > /dev/null 2>&1; do sleep 0.2; done
curl -s -o /dev/null -w '%{http_code}\n' -H "Authorization: Bearer $guest" "$proxy/api/v1/targets"
```

Stop the application and the service:

```sh
kill "$backstage_pid" "$serve_pid"
wait "$backstage_pid" "$serve_pid"
```

The same walk, and the states that need a service started in another way, are a test: Chromium
drives the plugin through the proxy against a real `target serve`, and the script checks that
the browser sent `GET` requests to the proxy only and never saw the TARGET token. It starts and
stops everything itself, so nothing may listen on `127.0.0.1:7007` when it runs, and it needs
the Chromium of the pinned Playwright ([harness](../reference/harness.md), "End-to-end browser test"):

```sh
mise run e2e
```

## Slice 5: the image and Kubernetes

The image of `target`, built from the `Dockerfile`: one static binary, on no base image,
running as a user that is not root. It needs Docker. Ingest a fixture with it on a read-only
root filesystem:

```sh
mise run image
docker run --rm --read-only --volume "$PWD/fixtures/shared-database:/fixture:ro" target:0.1.0 ingest --from-file /fixture
```

The same image on the kind cluster of this machine, deployed by the manifests of
`deploy/kubernetes` beside a stand-in catalog that serves `fixtures/star`. One command builds,
deploys, checks and removes everything, cluster included when it created it, and prints one
line per check ([harness](../reference/harness.md), "Deployment smoke test"):

```sh
mise run smoke
```

`/readyz` is `503` on the empty volume and `200` after the first ingest; the pod, restarted on
the same volume with the catalog gone, serves the same snapshot id; and no file outside the
data directory was created or changed. To look at the deployment yourself, keep it, forward a
port and read the token from the Secret the test made:

```sh
SMOKE_KEEP=1 mise run smoke
kubectl --context kind-target --namespace target-smoke get pods,service,persistentvolumeclaim,networkpolicy
kubectl --context kind-target --namespace target-smoke port-forward service/target 8080:8080 &
forward_pid=$!
until curl -fsS http://127.0.0.1:8080/readyz > /dev/null 2>&1; do sleep 0.2; done
curl -s http://127.0.0.1:8080/readyz
token="$(kubectl --context kind-target --namespace target-smoke get secret target -o jsonpath='{.data.TARGET_API_TOKEN}' | base64 -d)"
curl -s -H "Authorization: Bearer $token" http://127.0.0.1:8080/api/v1/targets | jq -c '.data.targets[0] | {ref, blastRadius: .blastRadius.count}'
kill "$forward_pid"
kubectl --context kind-target delete namespace target-smoke
mise run kind -- down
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

4. Look at the label counts, the "Labels" table at the top of `target targets`, before reading
   any label as a finding. Under the default thresholds the generated catalog of 10,000 entities
   has 3,001 of its 9,066 targets labelled "Potential SPOF", 832 `fan-out-hub` and 561
   `fan-in-hub` ([R9](../explanation/risks.md)): the floors are configuration, and yours to raise.

5. Record the decision in `docs/explanation/reviews/data-gate.md` (continue, continue with a narrower
   scope, or fix the catalog first) and share `coverage.md` if you want the thresholds reviewed
   against it. The report contains entity names and owners: treat it as internal.
