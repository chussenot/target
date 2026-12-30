---
title: TARGET architecture
description: Context, components, data flow, crate boundaries, canonical schema, metric catalogue, API contract, security model and deployment. Approved at Gate 1, then kept in step with what was built.
audience: contributors
status: approved
updated: 2026-12-30
---

# TARGET architecture

Approved at Gate 1 on 2026-12-29 ([the gate packet](reviews/gate-1.md)). Since then it has
been corrected where the implementation settled what the proposal left open: the sections say
what is built. Intent is in [the brief](brief.md); evidence is in [studies](studies/index.md); each
decision has an [ADR](decisions/index.md). Where this document and the brief differ, the difference is an
ADR and is listed in the gate packet. Risks are in [risks.md](risks.md).

Pinned versions: Rust 1.100.1, rustworkx-core 0.18.1 (test oracle only), Backstage 1.58.0
(catalog-backend 4.1.0, React 18.3.1), Node 26, Cytoscape.js 3.35.1.

## 1. Context

```mermaid
flowchart LR
  ENG[Engineer] --> BS[Backstage app]
  OP[Operator] --> CLI[target CLI]
  subgraph Backstage
    BS --> PX[proxy backend]
    CAT[Catalog API]
  end
  PX -->|GET only, service token injected| SRV[target serve]
  SRV -->|by-query, read-only token| CAT
  CLI -->|by-query, read-only token| CAT
  SRV --> VOL[(snapshot files)]
  CLI --> VOL
```

TARGET reads the catalog and nothing else. It writes only its own snapshot files. It has no
write endpoint and executes nothing.

## 2. Components and crate boundaries

```mermaid
flowchart TB
  subgraph target-cli [crate target-cli: binary target]
    CMD[cli: ingest coverage targets dossier whatif diff serve]
    CC[catalog client]
    ST[snapshot store]
    HTTP[http server and refresh loop]
    REN[table renderer]
  end
  subgraph target-core [crate target-core: no IO, no async, no clock]
    NORM[normalize: entities to canonical graph]
    APIP[apidef: operation extraction]
    MODEL[model: nodes, edges, snapshot, canonical JSON, id]
    PROJ[projection: D, D-simple, U]
    MET[metrics]
    LAB[labels and ranking]
    DOS[dossier JSON and Markdown]
    COV[coverage]
    WI[what-if and diff]
    DTO[dto: response types shared by CLI and HTTP]
  end
  CMD --> CC --> NORM
  NORM --> APIP
  NORM --> MODEL
  CMD --> ST
  HTTP --> ST
  ST --> MODEL
  MODEL --> PROJ --> MET --> LAB --> DOS
  MODEL --> COV
  PROJ --> WI
  CMD --> DTO
  HTTP --> DTO
```

| Crate | Depends on | Must not depend on |
|---|---|---|
| `target-core` | serde, serde_json, rayon, sha2, thiserror, the four definition parsers (serde_json, serde-saphyr, protox-parse, apollo-parser), the schema derives of utoipa on the response types (rustworkx-core and petgraph in tests only, as an oracle) | tokio, reqwest, axum, std::fs, std::net, system time |
| `target-cli` | `target-core`, tokio, reqwest (rustls), axum on hyper, clap, utoipa, tracing, subtle | |
| `target-fixtures` | serde_json | anything of the product: it is the seeded generator of `generated-large` and `generated-dense`, a development dependency of `target-cli` and never in the binary |

The frontend is a separate package, `backstage-plugin-target` (npm scope `@internal`), in
`plugins/`. Its TypeScript types are generated from the OpenAPI document.

axum 0.8, reqwest 0.13, clap 4.6 and utoipa 6 were not spiked: they are conventional choices,
used since Slice 1 and Slice 3 at the versions `Cargo.toml` pins. axum is the router only: the
service drives its HTTP/1 connections with hyper, so that the size of a request head and the
time to send it are bounded.

Input and analysis are separate steps: `normalize` turns entities into a snapshot; everything
after reads only the snapshot. A future source (brief §2) produces canonical nodes and edges
and joins at `MODEL`. No trait or adapter exists for it now.

## 3. Data flow

```mermaid
sequenceDiagram
  participant I as ingest
  participant C as Catalog API
  participant N as target-core
  participant S as snapshot store
  I->>C: pass 1: full entities of ingested kinds, limit 500, cursor
  I->>C: pass 2: kind, name, namespace, etag of all entities
  I->>I: zero entities? fail. Pass 1 and 2 disagree? retry, then record drift
  I->>N: entities (decoded one by one) + existing refs
  N->>N: normalize, collapse pairs, parse definitions, strip volatile fields
  N->>S: content + meta
  S->>S: id = sha256(canonical content), write once, move latest pointer
```

`serve` runs the same ingest on an interval, one at a time. On success it computes the analysis
for the new snapshot off the request path and swaps it in atomically. On failure, zero entities,
or a collapse below the configured share of the previous count, it keeps the previous snapshot
and logs why ([ADR 0004](decisions/0004-catalog-access.md)).

`target ingest --from-file` feeds entity YAML or a canonical graph file into the same
`normalize` step. Fixtures and the mock catalog server use it.

## 4. Canonical schema

```mermaid
erDiagram
  SNAPSHOT ||--|| CONTENT : hashes
  SNAPSHOT ||--|| META : carries
  CONTENT ||--o{ NODE : has
  CONTENT ||--o{ EDGE : has
  CONTENT ||--o{ FINDING : has
  NODE ||--o| API_DEFINITION : "API only"
  API_DEFINITION ||--o{ OPERATION : lists
  EDGE }o--|| NODE : source
  EDGE }o--|| NODE : target
```

| Record | Fields |
|---|---|
| Node | `id` (`kind:namespace/name`, lower case), `kind`, `type`, `name` (original case), `namespace`, `title`, `owner`, `system`, `domain` (through the system), `lifecycle`, `tags`, `source` |
| Raw entity | the original catalog entity per node, minus `spec.definition`; outside the hash, never read by analysis |
| Edge | `id` (`source class target`), `source`, `target`, `class`, `declared` (relation names seen), `declaredBy` (entity ref or `unknown`), `provenance` |
| API definition | `sha256`, `bytes`, `format`, `status`, `reason`, `operations[]` |
| Operation | OpenAPI: `method`, `path`. AsyncAPI: `action` (as the application acts), `channel`. gRPC: `service`, `method`. GraphQL: `root`, `field` |
| Finding | `kind` (dangling, unknown-relation, undecodable-entity, self-relation, self-consumption, multi-provider-api, dependsOn-api, ...), `subject`, `detail` |
| Content | `schemaVersion`, `nodes`, `edges`, `definitions`, `findings`, `kindCounts` (including ignored kinds) |
| Meta | `catalogUrl` (the literal `file` for file input), `ingestedAt`, `toolVersion`, `kindsIngested`, `drift` |

Edge classes: `technical`, `infrastructure`, `api-consumption`, `api-provision`, `containment`,
`ownership`, `unknown`. Relations of class `organisation` are recognized and not stored
([ADR 0016](decisions/0016-relation-mapping-extensions.md)).

Meta is written once, with the snapshot file, by the first ingest that produces a content. A
later ingest of the same content gives the same id, leaves the file untouched and moves only the
last-seen time, which the store keeps beside the snapshot. So `catalogUrl`, `ingestedAt` and
`toolVersion` are those of the **first** ingest: after a fixture was ingested from its file, an
ingest of the same entities from a catalog URL, or by a newer version of the tool, is not
recorded in the snapshot. The coverage report says "Snapshot first ingested" and "Snapshot first
read from" for that reason, and no output names the source of the latest ingest
([R34](risks.md)).

Identity ([ADR 0005](decisions/0005-snapshot-files.md)): the id covers `content` only, serialized by
RFC 8785 with set-like arrays sorted by a named key. `content` holds no floating-point value and
no time. The type filter and thresholds are analysis configuration, printed in every output.
A node appears once; a relation pair gives one edge; different classes between the same pair
stay distinct edges.

## 5. Projections

```mermaid
flowchart LR
  SNAP[snapshot edges] -->|classes technical, infrastructure, api-consumption, api-provision| F[kind and type filter]
  F -->|mask excluded types, drop self loops, drop sole-provider self-consumption| D[D: parallel classes kept]
  D -->|merge parallel edges| DS[D-simple]
  DS -->|drop direction| U[U: simple undirected]
```

- **D** holds Component, API and Resource nodes. An edge `u → v` means u requires v.
- A node of an excluded type stays in D as a **masked pass-through**: paths cross it, but it is
  never a target and never counted ([ADR 0010](decisions/0010-excluded-types-pass-through.md)).
  This departs from the brief.
- Order of operations: (1) provider sets are read from the snapshot; (2) edges from a sole
  provider to its own API are left out ([ADR 0014](decisions/0014-self-consumption-and-cycles.md));
  (3) self-relations are dropped; (4) the type mask is applied.
- An API with several providers keeps every provision edge, each read as required (§3.3). It is
  a coverage finding, and any blast radius (an upper bound), "Potential SPOF" evidence or
  what-if result that crosses one carries `throughMultiProviderApi` with the API ids.
- Containment and ownership never enter D or U. A property test asserts that adding or removing
  them changes no D or U result.
- **D-simple** feeds degrees, reach, depth, betweenness and paths; **U** feeds connectivity
  only. A U result is never worded as propagation.

Nodes are numbered in the order of their ids and every adjacency list is sorted, so traversal
order, tie-breaking and floating-point summation order are fixed. The three projections are
plain sorted vectors written in `target-core`, not a `petgraph` graph: a projection is built
once and never mutated, and the algorithms of the catalogue are hand-written in any case.
`petgraph` and `rustworkx-core` are test oracles only.

## 6. Metric catalogue

| Metric | Graph | Implementation | Output |
|---|---|---|---|
| Fan-in, fan-out | D-simple | neighbor counts | `direct` and `viaExcluded`, with neighbor ids |
| Blast radius | D-simple, which reaches what D reaches | **definition**: one breadth-first traversal against the arrows from the node (`Reach`, buffers reused). **For every node at once**, the analysis computes the sizes over the condensation instead: one row of bits per strongly connected component, each the union of the rows of its neighbours, with the distinct systems, domains and owners and the multi-provider APIs read from the rows. The members of one blast radius are one traversal, on demand (a dossier, a what-if). Every closure result is tested against the traversal | count for every target; node ids (start excluded) and counts by kind, system, domain, owner on demand |
| Exposure | D-simple | the same, along the arrows | same shape |
| Dependency depth | D condensed | iterative Tarjan, then longest-path DP over the condensation, both directions | `above`, `below` |
| Betweenness, node and edge | D-simple | hand-written chunked Brandes ([ADR 0009](decisions/0009-deterministic-betweenness.md)); directed, endpoints excluded, normalized; on a pool, beside the closures | 12 significant digits |
| Cycles | D | iterative Tarjan, components larger than one | member ids, sorted |
| Islands | U | breadth-first search | components sorted by size, then smallest id |
| Articulation points, bridges | U | iterative Hopcroft–Tarjan, with `separated` and piece sizes in the same pass | ids, `separated`, piece sizes |
| Cross-boundary sharing | D + attributes | distinct systems, domains, owners among direct and transitive dependents | counts and lists |
| Reachability, shortest path | D-simple | one breadth-first traversal against the arrow from the end, then a walk down the distances; among shortest paths, the smallest by node ids in path order | path as node and edge ids |

Closeness, PageRank and any composite are not computed
([ADR 0012](decisions/0012-ranking-without-score.md)).

Budget, from the [graph engine study](studies/graph-engine.md) on a loaded 4-core machine: the
whole catalogue in about 1 s at 10k/40k and about 16 s at 50k/200k, dominated by betweenness.

Against it, the [performance baseline](studies/performance-baseline.md), on a shared 4-core
machine at 10,000 entities: the whole analysis takes 134.3 ms on one thread and 114.3 ms on
four on `generated-large`, the catalog-shaped graph, and 691.4 ms on four threads on
`generated-dense`, the 10k/40k shape of the study with one cycle of 1,738 nodes. The budget is
met on those three. It is **not met on `generated-dense` on one thread**: 2,185.8 ms, of which
2,071.1 ms are betweenness, more than twice what the study measured for the same algorithm on
one thread (939 ms); the difference was not investigated. Nothing was run at 50k/200k. Peak
memory is in the baseline for 10,000 entities only.

### Labels

The rules as built (`crates/target-core/src/analysis/labels.rs`), held on the fixtures by
`crates/target-core/tests/label_fixtures.rs`. Defaults: `p` = 5, every floor 5, `s` = 5; all
are configuration, by flag.

| Label | Rule |
|---|---|
| `fan-in hub`, `fan-out hub` | rank in the top `p`% **and** value ≥ floor |
| `transit point` | node: betweenness rank in the top `p`%, value before normalization at least the transit floor, fan-in ≥ 1 and fan-out ≥ 1. Edge: edge betweenness rank in the top `p`%, same floor |
| `shared resource` | Resource whose direct dependents span ≥ 2 systems or ≥ 2 owners |
| `shared API` | API whose consumers span ≥ 2 systems or ≥ 2 owners |
| `cluster coupling` | articulation point or bridge with `separated ≥ s` ([ADR 0015](decisions/0015-coupling-labels.md)). The only other label an edge can carry |
| `cycle member` | member of a reported cycle (ADR 0014 excludes a component with only its own APIs) |
| `Potential SPOF` | transitive dependents ≥ floor **and** they span ≥ 2 systems or ≥ 2 owners |

Every label prints its rule, thresholds, value, rank and population. Wording rules of brief §6
apply, with "upper bound over declared dependencies"
([ADR 0011](decisions/0011-upper-bound-wording.md)).

### What-if

Mask the requested nodes and edges out of the projection (a second projection, in memory; the
first is not mutated), analyse the reduced graph, and report: entities that lost a required
dependency (directly and transitively), impact by system, domain and owner, change in U's
components, change in cycles, the blast radius counts (upper bounds) and labels that change. Betweenness is
recomputed only on request; the service recomputes it on one thread. The snapshot is never
modified. A masked node can be removed like any other; the
result says it is an excluded type. A ref or edge id absent from the snapshot is `404`; one
present in the snapshot but outside D (an owner, a containment edge) is `400` with the reason.

## 7. API contract

One set of response types (`dto`) serves CLI JSON and HTTP: for one snapshot, configuration and
query, the body of an endpoint is the document the matching command prints, apart from the
differences the table names. Endpoints are those of brief §9. Additions and rules:

| Rule | Detail |
|---|---|
| Envelope | Every response: `snapshot: {id, firstIngestedAt, lastSeenAt, toolVersion}`, `analysis: {excludedTypes, excludedCounts, thresholds}`, then `data`. `lastSeenAt` is carried over HTTP only. Three exceptions: `openapi.json` has no envelope; the sections of a dossier stand beside `snapshot` and `analysis`, without `data`; the diff compares two snapshots and names them `from` and `to` |
| Snapshot pinning | Optional `snapshot=<id>` on every endpoint. `serve` keeps the current and the previous analysis in memory, so a view made of several requests can stay on one snapshot across a refresh |
| Refs | Query parameters only |
| Pagination | `limit` (default 50, max 500) and an opaque `cursor` bound to a snapshot id. A cursor for a snapshot no longer in memory returns `410 Gone` |
| Sorting | `sort=<dimension>` with `-` for descending; ties by entity ref |
| Targets page and facets | Filters `kind`, `system`, `domain`, `owner`, `label` and `q` (a substring of the name or title) select rows and change no value or rank. A page over HTTP carries no edge list, and of the cycles and islands only those its rows cite, each with its size and a sample of its members. Every page carries `facets`: for kind, system, domain, owner and label, each value with the number of targets of the whole snapshot that have it, whatever the filters. The command output keeps the edges and every member |
| Dossier | `format=json` or `md`. Over HTTP `listLimit` (1 to 500, default 20) bounds every list that stands beside its count; the count stays the exact size of the whole list. The command output keeps whole lists |
| Neighborhood | `depth` max 3, at most 500 elements, `truncated: true` and per-node `hiddenNeighbors` counts when capped |
| What-if | At most 50 `remove` and `removeEdge` values; concurrent what-if requests are limited |
| Errors | RFC 9457 problem JSON; unknown ref is `404`; invalid parameter is `400` |
| Health | `/healthz` and `/readyz` need no token and expose nothing but status |
| Contract | The OpenAPI document is generated from the handlers (utoipa); a test compares it with the committed copy from which the plugin types are generated |

## 8. Security model

| Concern | Control |
|---|---|
| Catalog credential | Static token restricted to `catalog.entity.read`. From the environment only. Never logged, never in a snapshot. Type wrapped so that `Debug` prints nothing |
| Inbound access | With `TARGET_API_TOKEN` set, every `/api/` request needs it (constant-time comparison). Without it, `serve` refuses to bind to anything but loopback |
| Methods | GET only; the Backstage proxy also allows only GET (refused methods return 404) |
| Visibility | Every signed-in Backstage user, service principals included, sees the whole graph ([ADR 0008](decisions/0008-service-token-visibility.md)) |
| Untrusted input | Catalog content is untrusted: definition parsers run with the limits of [ADR 0013](decisions/0013-do-not-store-definitions.md); entity strings are escaped in Markdown output; the plugin renders text, never HTML, from the API |
| Data at rest | Snapshots hold the whole catalog minus definitions, and dossiers rank what is most consequential to lose. The volume needs the same protection as the catalog database. On Unix the store creates its directories with the mode `0700` and its files with `0600`: only the user that ran the ingest reads them, so a `target` command or service run as another user on the same data directory is refused by the system. A data directory that already exists keeps its mode (a mount point is the operator's), and files written before this rule keep theirs: tighten those by hand. Nothing is encrypted |
| Logs | Structured JSON; no response bodies from the catalog; no entity payloads |
| Supply chain | `cargo deny` (advisories, licenses) in `mise run check`; serde-saphyr pinned exactly |
| Egress | Only the configured catalog URL. Redirects to another host are not followed |
| Transport | The proxy reaches `serve` over plain HTTP inside the cluster, carrying the bearer token. NetworkPolicy limits who can connect; it does not encrypt. TLS on `serve` or a mesh is the operator's choice and is not built in the MVP ([R22](risks.md)) |

Out of scope by design: per-user permissions, write paths, multi-tenancy.

## 9. Deployment

```mermaid
flowchart TB
  subgraph Kubernetes namespace
    DEP[Deployment target, 1 replica, strategy Recreate]
    SVC[Service target:8080]
    PVC[(PersistentVolumeClaim, optional)]
    SEC[Secret: TARGET_CATALOG_TOKEN, TARGET_API_TOKEN]
    NP[NetworkPolicy: ingress from Backstage pods only]
  end
  BSP[Backstage backend pods] --> SVC --> DEP
  DEP --> PVC
  SEC --> DEP
  DEP -->|HTTPS| BSC[Backstage catalog API]
```

- One static binary in a minimal image, running as a non-root user with a read-only root
  filesystem; the data directory is the only writable path. The image is the `Dockerfile` of
  the repository and the manifests are `deploy/kubernetes`; `mise run smoke` deploys them on
  a kind cluster ([harness](../reference/harness.md)). As built: the image has no base image and holds,
  beside the binary, the CA bundle the catalog's certificate is verified with; the binary is
  linked against musl, and is slower than the one the
  [performance baseline](studies/performance-baseline.md) measured, about twice on `targets`
  at 10,000 entities. Keeping musl, another allocator or a glibc binary on a small base image
  is an open decision ([R26](risks.md)); the service in the image was not benchmarked.
- The binary is built inside the image build and not copied from the machine, so that the image
  depends on the `Dockerfile` and the sources only: the binary `cargo build` makes is linked
  against the C library of the machine and would not run on an empty image, and a musl build on
  the host would need one more toolchain target installed everywhere. The price is a build of
  about four minutes when no layer is cached.
- The PersistentVolumeClaim is in the manifests; a deployment without history replaces it by an
  `emptyDir`. The Secret is not: no token is written in a manifest. The NetworkPolicy selects
  the Backstage pods by a label the operator sets; whether a cluster enforces it was not
  tested ([R29](risks.md)).
- Requests of 250m and 384 Mi, limits of 2 CPUs and 1 Gi, `--threads 2`. The memory of the
  service during a refresh was not measured: the limit is room left, not a measured bound
  ([R33](risks.md)).
- Single replica: the refresh loop and the snapshot store assume one writer, and the store
  takes no lock to enforce it ([R27](risks.md)). `Recreate` avoids two pods on one volume.
- Without a volume, history is lost on restart and the current snapshot is rebuilt from the
  catalog; `/readyz` stays `503` until then.
- Retention: keep the newest `N` snapshots by last-seen time (default 30), plus the latest and
  the one a running service serves. Every catalog change creates a full file, so retention is
  required, not optional.
- Probes go to `/healthz` and `/readyz` directly, not through the proxy.
- Configuration by flags and environment: catalog URL, tokens, listen address, data directory,
  refresh interval, collapse threshold, excluded types, label thresholds, platform entities,
  retention, worker threads, what-if concurrency, log level, and the Backstage app base URL
  used for entity links in dossiers. The two tokens have no flag: environment only.

## 10. Frontend

- New frontend system: `createFrontendPlugin`, `PageBlueprint`, navigation from plugin title and
  icon. Calls `discoveryApi.getBaseUrl('proxy')` then `fetchApi.fetch`.
- Targets view: table, facets, dossier panel, what-if. Topology Explorer: Cytoscape.js canvas
  with dagre, loaded lazily, one instance owned by a `useRef`/`useEffect` wrapper, colors from
  the Backstage theme ([ADR 0006](decisions/0006-cytoscape.md)).
- TARGET links to the Catalog Graph plugin for free-form relation browsing and does not rebuild
  its filters ([plugin study](studies/backstage-plugin.md)).
- Development: the test application of `backstage/` ([harness](../reference/harness.md)): the app with the
  guest sign-in, a backend of app, auth with the guest provider, catalog and proxy on SQLite in
  memory, and `target serve`. No Docker.

## 11. Verification map

| Brief §11 item | Where |
|---|---|
| Fixtures 1-8 with expected properties | `fixtures/backstage/<name>/` entity YAML + `expected.json`; additions from the studies and the review: service → library → resource, a pair joined directly and through a library, sole-provider and multi-provider self-consumption (by `consumesApi` and by `dependsOn`), shared database that is not an articulation point, an articulation point with a leaf beside a second island, `dependsOn` to an API and to a Group, one definition per parse status |
| Fixture 9 | `generated-large`, from the seeded generator of `crates/target-fixtures`, invariants only; `generated-dense`, one large cycle, from the same crate, for the benchmark and for the test that holds the analysis to the traversal definition |
| Unit and property tests | `target-core` |
| Mock catalog | `target-cli` tests: small pages, 401, 403-as-empty, 429 with `Retry-After`, 5xx, change between passes |
| Golden dossiers | `fixtures/backstage/*/golden/` |
| OpenAPI contract | `target-cli` test |
| Benchmarks | `mise run bench`, baseline in [studies/performance-baseline.md](studies/performance-baseline.md) |
| The proxy path and the two views | `mise run e2e`, Chromium through the Backstage proxy; `mise run demo`, point 10 |
| The image and the manifests | `mise run smoke`, on the kind cluster; not in `check`, not in CI |
