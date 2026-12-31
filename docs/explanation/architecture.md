---
title: TARGET architecture
description: Context, boundaries, components, data flow, canonical schema, metric catalogue, API contract, security model, deployment and the documents of an experiment proposal. Approved at Gates 1, 3 and 4, then kept in step with what was built.
audience: contributors
status: approved
updated: 2026-12-31
---

# TARGET architecture

Approved at Gate 1 on 2026-12-29 ([the gate packet](reviews/gate-1.md)), and at Gate 3 on
2026-12-30 for the experiment proposals ([the gate packet](reviews/gate-3.md)). The sections say
what is built. [Section 13](#13-tools-for-agents), the tools for agents, was approved at [Gate 4](reviews/gate-4.md) on
2026-12-31. Intent is in [the brief](brief.md) and the change briefs, for [experiment proposals](brief-experiment-proposals.md) and for [agents](brief-mcp.md);
evidence is in [studies](studies/index.md); each decision has an [ADR](decisions/index.md). Where this
document and a brief differ, the difference is an ADR and is listed in a gate packet. Risks are in
[risks.md](risks.md).

Pinned versions: Rust 1.100.1, rustworkx-core 0.18.1 (test oracle only), Backstage 1.58.0
(catalog-backend 4.1.0, React 18.3.1), Node 26, Cytoscape.js 3.35.1, Litmus 3.33.0
(`litmuschaos.io/v1alpha1`, operator mode).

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
  CLI -->|drafts, packages, results: files| DIR[(proposals directory)]
  DIR -->|read only| SRV
```

TARGET reads the catalog, its own snapshot files and the files of the experiment proposals it is given.
The service writes snapshot files and nothing else. The command line also writes a package where the
caller says, and a result beside its proposal.

### From a label to a result

```mermaid
flowchart LR
  LAB[label on a target] --> DOS[dossier]
  DOS --> DRAFT[draft]
  DRAFT -->|a person completes and merges a file| PROP[proposal file]
  PROP --> PKG[package]
  PKG -->|someone else applies and starts it| RUN[run on a cluster]
  RUN -->|someone exports the ChaosResult| RES[result file]
  RES -.->|shown beside, never merged into| LAB
```

TARGET computes the draft, validates the proposal file, renders the package and turns an exported
ChaosResult into a result file. Completing, applying, starting and exporting are done by people,
outside TARGET. One fault, pod deletion; one hypothesis, of kind `replica-tolerance`: the target keeps
answering while one of its pods is deleted; one platform, Litmus. The Litmus package is
"exported, run once on kind; not yet run by the operator".

### Boundaries

**TARGET executes nothing.** It opens no connection to a cluster, holds no kubeconfig, and offers no
control that applies, starts, schedules, stops or approves
([ADR 0017](decisions/0017-litmus-resources-as-files.md)). Deliberately not built:

- A write route, a store of proposals in the service, a recorded approval.
- Any fault but pod deletion; the dependent-tolerance hypothesis; drafts for edges, cycles,
  multi-provider APIs.
- ChaosCenter mode; a second platform; an abstraction over platforms.
- Headers, tokens or secrets in a probe.
- A ServiceAccount, Role or RoleBinding in a package.
- Bulk generation; a third view; an archive built by the service.
- Workload hints in `content` of the snapshot.
- Any effect of a result on a label, a rank or a dimension.
- Datadog, in any form.

## 2. Components and crate boundaries

```mermaid
flowchart TB
  subgraph target-cli [crate target-cli: binary target]
    CMD[cli: ingest coverage targets dossier whatif diff proposal result serve]
    FIL[proposals directory, package and result files]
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
    GEN[proposal: hints, draft or refusal, origin comparison]
    DTO[dto: response types shared by CLI and HTTP]
  end
  subgraph target-proposal [crate target-proposal: no IO, no clock]
    CON[contract, schema, validation, id, digest, canonical JSON]
  end
  subgraph target-litmus [crate target-litmus: no IO, no clock]
    PKG[package: engine, vendored fault file, README]
    RUN[reading of a ChaosResult]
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
  DOS --> GEN --> CON
  MODEL --> CON
  CMD --> FIL --> CON
  HTTP --> FIL
  CMD --> PKG --> CON
  HTTP --> PKG
  CMD --> RUN --> CON
```

| Crate | Depends on | Must not depend on |
|---|---|---|
| `target-core` | `target-proposal`, for canonical JSON and the types of a draft; serde, serde_json, rayon, thiserror, the four definition parsers (serde_json, serde-saphyr, protox-parse, apollo-parser), the schema derives of utoipa on the response types (rustworkx-core and petgraph in tests only, as an oracle) | `target-litmus`, tokio, reqwest, axum, std::fs, std::net, system time |
| `target-cli` | `target-core`, `target-proposal`, `target-litmus`, tokio, reqwest (rustls), axum on hyper, clap, utoipa, tracing, subtle, sha2. Owns every read and write of a file, the proposals directory included | |
| `target-proposal` | serde, serde_json, serde-saphyr, schemars, sha2, thiserror (jsonschema in tests only). Owns the types of a proposal, a result and a package manifest, their YAML and JSON readers, their YAML writer, their JSON Schema and their validation, and canonical JSON and SHA-256, behind every snapshot id; `target-core` re-exports them ([ADR 0018](decisions/0018-contract-and-adapter-crates.md)) | any crate of TARGET; std::fs, std::net, system time |
| `target-litmus` | `target-proposal`, serde, serde_json, serde-saphyr, thiserror (jsonschema and serde_yaml_ng in tests only). Owns the export of a complete proposal ([§12.6](#126-the-package)) and the reading of an exported ChaosResult ([§12.7](#127-results)) | any other crate of TARGET, a Kubernetes client; std::fs, std::net, system time |
| `target-fixtures` | serde_json | anything of the product: it is the seeded generator of `generated-large` and `generated-dense`, a development dependency of `target-cli` and never in the binary |

`scripts/crate-deps.sh` holds the rules between the crates of TARGET, in `check`, and `deny.toml` bans
the Kubernetes client crates ([ADR 0018](decisions/0018-contract-and-adapter-crates.md)).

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

### A proposal

```mermaid
sequenceDiagram
  participant P as person
  participant T as target
  participant G as proposals directory
  participant K as cluster of someone else
  P->>T: proposal draft, an entity ref and a label
  T->>T: dossier of the target, raw entity, rule table of ADR 0024
  T-->>P: a draft with the source of each field, or a typed refusal
  P->>G: completes the file, review and merge
  P->>T: proposal validate, proposal export
  T-->>P: a package, or a typed refusal and no file
  P->>K: applies the package, starts the engine, exports the ChaosResult
  P->>T: result attach
  T->>G: one result file beside the proposal
  T->>G: serve reads the directory, never writes
```

| Step | Input | Output | Deterministic in |
|---|---|---|---|
| Generation (`target-core`) | the dossier, built in memory with whole lists; the raw entity of the target, or of the single provider of an API; the analysis configuration | a draft, or a refusal with a reason id | the snapshot file, the tool version, the analysis configuration |
| Validation (`target-proposal`) | one file | valid or not; complete or each reason it is not | the file |
| Export (`target-litmus`) | a complete proposal; the allow-list of environments | a package, or a refusal; never a partial package | the file, the tool version, the allow-list |
| Attachment (`target-cli`) | the proposal file, a ChaosResult file, optionally the ChaosEngine file | a result file | the three files |
| Status (`target-cli`) | the directory, the served snapshot | completeness, origin, results | the directory, the snapshot, the analysis configuration |

No step reads a clock. A draft is computed for one target on request; nothing drafts in bulk.

Which labels give a draft, and which are refused:
[Experiment proposals](../reference/experiment-proposals.md#which-labels-give-a-draft).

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
| Envelope | Every response: `snapshot: {id, firstIngestedAt, lastSeenAt, toolVersion}`, `analysis: {excludedTypes, excludedCounts, thresholds}`, then `data`. `lastSeenAt` is carried over HTTP only. Five exceptions: `openapi.json` has no envelope; the sections of a dossier stand beside `snapshot` and `analysis`, without `data`; the diff compares two snapshots and names them `from` and `to`; a package and the results of a proposal depend on no snapshot and carry `toolVersion` alone |
| Snapshot pinning | Optional `snapshot=<id>` on every endpoint. `serve` keeps the current and the previous analysis in memory, so a view made of several requests can stay on one snapshot across a refresh |
| Refs | Query parameters only |
| Pagination | `limit` (default 50, max 500) and an opaque `cursor` bound to a snapshot id. A cursor for a snapshot no longer in memory returns `410 Gone` |
| Sorting | `sort=<dimension>` with `-` for descending; ties by entity ref |
| Targets page and facets | Filters `kind`, `system`, `domain`, `owner`, `label` and `q` (a substring of the name or title) select rows and change no value or rank. A page over HTTP carries no edge list, and of the cycles and islands only those its rows cite, each with its size and a sample of its members. Every page carries `facets`: for kind, system, domain, owner and label, each value with the number of targets of the whole snapshot that have it, whatever the filters. The command output keeps the edges and every member |
| Dossier | `format=json` or `md`. Over HTTP `listLimit` (1 to 500, default 20) bounds every list that stands beside its count; the count stays the exact size of the whole list. The command output keeps whole lists |
| Neighborhood | `depth` max 3, at most `limit` elements (1 to 500, default 500), `truncated: true` and per-node `hiddenNeighbors` counts when capped |
| What-if | At most 50 `remove` and `removeEdge` values; concurrent what-if requests are limited |
| Proposals | `proposals`, `proposal`, `proposal/package` and `results` ([HTTP API](../reference/http-api.md)). The service reads `--proposals-dir` and never writes there; without it, drafts are still answered ([ADR 0020](decisions/0020-proposals-are-files.md)). It exports with the operator's allow-list, which no request can widen. A proposal as `format=yaml` is the file itself, with no envelope |
| Refusals | A label that gives no draft and a proposal that cannot be exported are answers: `200` with a typed body ([ADR 0028](decisions/0028-package-as-one-json-document.md)) |
| Errors | RFC 9457 problem JSON; unknown ref is `404`; invalid parameter is `400` |
| Health | `/healthz` and `/readyz` need no token and expose nothing but status |
| Contract | The OpenAPI document is generated from the handlers (utoipa); a test compares it with the committed copy from which the plugin types are generated. The schemas of a proposal in it are those of its published JSON Schema ([ADR 0019](decisions/0019-rust-types-are-the-schema.md)) |

## 8. Security model

| Concern | Control |
|---|---|
| Catalog credential | Static token restricted to `catalog.entity.read`. From the environment only. Never logged, never in a snapshot. Type wrapped so that `Debug` prints nothing |
| Inbound access | With `TARGET_API_TOKEN` set, every `/api/` request needs it (constant-time comparison). Without it, `serve` refuses to bind to anything but loopback |
| Agents | They read through ten read-only [tools](../reference/agent-tools.md) of a second Backstage plugin, and see what a signed-in user sees: the whole graph and every stored proposal. A user needs the permission `target.analysis.read`. A static token needs `target` among its restrictions, or none at all, and the policy is not asked about it. The permission closes the tools, not the graph: the proxy still answers a user it denies ([ADR 0032](decisions/0032-agent-authorization.md)). The tools give no Litmus package |
| Text of the catalog read by a model | It travels as the value of a field, never in a sentence the plugin writes. What an agent does with it is outside TARGET ([R69](risks.md)) |
| Records of the calls of agents | The audit events of the MCP Actions backend name the caller and hold the refused calls; the log of the plugin holds the tool, the snapshot and the duration, and no other parameter |
| Methods | GET only; the Backstage proxy also allows only GET (refused methods return 404). No route writes or executes |
| Visibility | Every signed-in Backstage user, service principals included, sees the whole graph ([ADR 0008](decisions/0008-service-token-visibility.md)) and every stored proposal: namespaces, selectors, in-cluster addresses, service account names |
| Untrusted input | Catalog content is untrusted: definition parsers run with the limits of [ADR 0013](decisions/0013-do-not-store-definitions.md); entity strings are escaped in Markdown output; the plugin renders text, never HTML, from the API. Proposal files, result files and exported ChaosResults are untrusted too: closed types, the limits of the YAML reader, a bound on count and size |
| Credentials in a proposal | None. A proposal and a package hold no secret, token or header; a URL with user information or a query is refused |
| Kubernetes permissions | TARGET needs none, creates none and ships none. The README of a package lists the eleven rules Litmus publishes for pod deletion |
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
- A proposals directory is an optional read-only mount, `deploy/kubernetes/proposals`. TARGET fills none:
  how it is filled is the operator's choice, with a price
  ([ADR 0020](decisions/0020-proposals-are-files.md), [R42](risks.md)).
- Retention: keep the newest `N` snapshots by last-seen time (default 30), plus the latest and
  the one a running service serves. Every catalog change creates a full file, so retention is
  required, not optional.
- Probes go to `/healthz` and `/readyz` directly, not through the proxy.
- Configuration by flags and environment: catalog URL, tokens, listen address, data directory,
  refresh interval, collapse threshold, excluded types, label thresholds, platform entities,
  retention, worker threads, what-if concurrency, the proposals directory, the environments an export
  is allowed for, log level, and the Backstage app base URL
  used for entity links in dossiers. The two tokens have no flag: environment only.

## 10. Frontend

- New frontend system: `createFrontendPlugin`, `PageBlueprint`, navigation from plugin title and
  icon. Calls `discoveryApi.getBaseUrl('proxy')` then `fetchApi.fetch`.
- Targets view: table, facets, dossier panel, what-if. Topology Explorer: Cytoscape.js canvas
  with dagre, loaded lazily, one instance owned by a `useRef`/`useEffect` wrapper, colors from
  the Backstage theme ([ADR 0006](decisions/0006-cytoscape.md)).
- An **Experiments** section, last in the dossier panel of the Targets view, for the selected target. No
  third view: [ADR 0007](decisions/0007-two-views.md) stands. Label, proposal, package and result are
  four blocks. A draft shows the source of each field and is completed in a file, outside the plugin; a
  stored proposal shows its three facts side by side; a package is previewed and its files saved from a
  `Blob`, so the proxy configuration does not change; the results stand beside the labels with their
  limits. No control writes or executes ([the plugin](../reference/plugin.md)).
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

For the experiment proposals ([change brief](brief-experiment-proposals.md) §11):

| Item | Where |
|---|---|
| Fixtures with Kubernetes annotations, one per label and per source | `workload-hints`, `workload-hints-changed`, `proposal-rows`; the shape fixtures keep no annotation |
| Golden drafts and packages | `fixtures/proposals/` |
| Determinism of drafts and exports; an incomplete proposal always refuses; one `inferred` field blocks | tests of `target-core`, `target-proposal` and `target-litmus` |
| The dependency rule and the schema file | `check`: `scripts/crate-deps.sh`, the committed-copy test |
| Manifests against the pinned CRDs | `check`, a test of `target-litmus`. The schemas accept anything directly under `.spec`: it catches wrong types, missing quotes and malformed probes, not a misspelt top-level field ([R36](risks.md)) |
| Every existing document byte-identical | the golden files and fixtures that existed before the change |
| Server-side dry run; a full run under Litmus 3.33.0 | `mise run litmus -- dry-run` and `mise run litmus-run`, on kind clusters of the harness, outside `check` ([R44](risks.md)) |
| The eleven acceptance points | `mise run demo-proposals` |

## 12. The documents of an experiment proposal

What the four documents hold and why they are shaped this way; their fields, bounds and messages are in
the [reference](../reference/experiment-proposals.md). The rest of the change is in the sections above.
The numbers start at 12.4 because the code cites them. The decisions are ADRs
[0017](decisions/0017-litmus-resources-as-files.md) to
[0028](decisions/0028-package-as-one-json-document.md); the risks are R35 to R63.

### 12.4 The contract

`ResilienceExperimentProposal`, `apiVersion: target.internal/v1alpha1`
([ADR 0026](decisions/0026-contract-identity-and-resolution-section.md)). YAML or JSON, one
schema generated from the Rust types and committed
([ADR 0019](decisions/0019-rust-types-are-the-schema.md)). Unknown fields are refused. No
status, no time, no credential, no float.

| Section | Holds |
|---|---|
| envelope | `apiVersion`, `kind`, `id`, title, description, optional owner and team |
| `origin` | snapshot id, tool version, analysis configuration, target ref, label id, the evidence of the label as integers and text, a pointer to the dossier |
| `hypothesis` | kind (`replica-tolerance`), statement, expected behaviour, what would support it, what would contradict it |
| `workload` | environment, namespace, workload kind, selector, service account. Brief §6 calls it "Target" |
| `fault` | pod deletion: share of pods per round, duration and interval in whole seconds. No termination parameter: a deletion is never forced |
| `validation` | probes, each with the entity it observes, a URL, the expected status and timings; the recovery observation |
| `safety` | approval required, as a declaration for the executor; allowed environments; abort conditions; constraints; what the executor's account must be able to do |
| `executionRequirements` | Litmus version and mode; what must exist in the cluster |
| `resolution` | one entry per fact about the world: its source, its rule, its evidence, and for a guess the suggestion |

**The four sources.**

| Source | Means | In the document | Export |
|---|---|---|---|
| `declared` | read from the Kubernetes annotations of the raw entity, by a rule with an id | the value, and in its entry the annotation key and text | allowed |
| `supplied` | written by a person in the file | the value | allowed |
| `inferred` | guessed by TARGET, such as a selector from the entity name | no value; the suggestion sits in the entry | blocked |
| `missing` | nothing known | no value | blocked |

The environment, the workload kind, the service account and every probe address are never
`declared`: a draft is almost always incomplete, and the design treats that as the normal
case. How often the selector and the namespace are `declared` on the real catalog is not
known ([R39](risks.md)). Hints come from `raw`, so they can be older than the catalog and
are not part of the snapshot id ([ADR 0024](decisions/0024-workload-hints-from-raw.md)).

**Identity.** The id is `tgt-<slug>-<10 hexadecimal characters>`, derived from the target
ref, the label id, the hypothesis and the fault: the same on every snapshot, at most 35
characters. The digest is SHA-256 over the canonical JSON of the parsed document. The
ChaosEngine is named `<id>-<12 characters of the digest>`, so the names Litmus derives from
it stay within 63 characters
([ADR 0021](decisions/0021-lifecycle-computed-id-and-digest.md)).

### 12.5 The computed status

Nothing is stored. For each stored proposal, three facts, kept apart:

| Fact | Values | From |
|---|---|---|
| completeness | `complete`; `incomplete` with reasons | the file |
| origin | `current`; `changed` with each difference; `gone`; `unknown` | the label recomputed on the served snapshot under the current analysis configuration |
| results | each result file of this id, of this digest or of another | the directory |

"Approved" is the merge, where the files live. "Exported" is not a state: the export is a
function. The comparison of origins reads `content` and cannot see a hint that changed in
the catalog.

### 12.6 The package

| File | Is |
|---|---|
| `manifests/chaosengine.yaml` | generated: `engineState: stop`; `appns`, `applabel` with one equality requirement, `appkind`; the supplied service account; every tunable of pod deletion as a quoted string; for each probe an `SOT` precondition and a `Continuous` hypothesis probe, both stopping on failure; id, digest prefix and versions in labels, the whole digest, the refs and the snapshot id in annotations |
| `manifests/chaosexperiment-pod-delete.yaml` | the upstream fault file of Litmus 3.33.0, unmodified, identified by its SHA-256. It names no namespace |
| `package.json` | the files and their hashes, proposal id and digest, tool version, Litmus version, the environment |
| `README.md` | the environment and "TARGET cannot tell which cluster this is applied to."; what applying does, one apply command per file with `-n`, the count of ready pods to make before the start, the patch that starts, the patch that stops, how to export the result, what the cluster must already have, and the warnings |

Applying a package starts nothing. It does replace a `pod-delete` ChaosExperiment already in
the namespace, and starts an engine that was waiting for one
([ADR 0022](decisions/0022-operator-mode-litmus-3-33.md)).

**Litmus 3.33.0 has no opt-in of the workload owner**: `annotationCheck` is accepted and
ignored, so it is never written, and no text of TARGET says the owner agreed. What is left:
the stopped engine, the two allow-lists of environments, the precondition probe, the refusal
of any selector Litmus would widen, and the service account, which is the one control a
cluster enforces and is consent for a namespace, not for a workload
([ADR 0023](decisions/0023-inert-export-without-owner-opt-in.md), [R35](risks.md)).

Typed refusals of the export: incomplete, unsupported fault, unsupported parameter,
environment not allowed, Litmus version mismatch. A refusal writes nothing.

Offline, `check` validates the golden manifests against the vendored CRD schemas. Those
schemas accept anything directly under `.spec`, so this catches wrong types, missing quotes
and malformed probes, and not a misspelt top-level field: only a run shows that a package works
([R36](risks.md)).

### 12.7 Results

`target result attach` turns an exported ChaosResult into a result file beside the proposal
([ADR 0025](decisions/0025-results-come-in-by-file.md)). The result is bound by the engine
name. It keeps the verdict as Litmus gave it and adds a reading:

| Reading | When |
|---|---|
| `supports` | `Pass`, every probe passed. It does not show how many pods served the target |
| `contradicts` | a hypothesis probe failed after the precondition passed, whether Litmus says `Fail` or `Stopped` |
| `inconclusive` | aborted from outside, precondition failed, `Error`, or anything the table does not know |

Structural and experimental evidence are separate types, separate documents and separate blocks in the
plugin, and are never merged: [Two kinds of evidence](two-kinds-of-evidence.md).

## 13. Tools for agents

**Built so far:** the backend plugin, its client, the permission, the budget with its reduction, and the ten
actions, served by the test application and by no other instance. To install them:
[Connect an AI agent](../how-to/connect-an-agent.md). The tools: [reference](../reference/agent-tools.md).
This is the design of [the change brief](brief-mcp.md), as
[Gate 4](reviews/gate-4.md) approved it on 2026-12-31. Evidence: [the study](studies/actions-registry-and-mcp.md).

```mermaid
flowchart LR
  A[MCP client] -->|Streamable HTTP, token or sign-in| M[MCP Actions backend]
  M -->|on behalf of the caller| P[target backend plugin: ten read-only actions]
  P -->|GET, bearer token, timeout| S[target serve]
  B[Browser] --> X[Backstage proxy] -->|GET, bearer token| S
```

| Element | Rule | Decision |
|---|---|---|
| Backend plugin | Registers actions; no route of its own, no analysis, no MCP code | [ADR 0029](decisions/0029-agent-backend-plugin.md), [ADR 0030](decisions/0030-actions-registry-not-an-mcp-server.md) |
| Client | One function over `fetch`, typed by a second generation from the OpenAPI document | [ADR 0031](decisions/0031-second-generation-of-types.md) |
| Access | A user needs `target.analysis.read`; a static token needs its restriction to `target`; both read the whole graph. The permission closes the tools, not the proxy | [ADR 0032](decisions/0032-agent-authorization.md) |
| Answers | One route per action; fields dropped by a fixed list, lists cut with exact totals (`atLeast` for unread files past 1,000), 30,000 characters or withheld | [ADR 0033](decisions/0033-agent-actions-and-answers.md) |

| Answer of the service | What the caller gets |
|---|---|
| `invalid-parameter` | `InputError`: refine, with the name of the parameter and no text of the service, whose detail can quote an entity |
| `not-found`, `proposal-not-stored` | `NotFoundError`: refine |
| `snapshot-not-held`, `cursor-gone` | `NotFoundError`: start again from `get-snapshot` |
| `busy` | `ServiceUnavailableError`: wait the seconds of `Retry-After` |
| `timeout`, `no-snapshot`, no answer in time, service down | `ServiceUnavailableError`: stop or try later, without the address |
| An answer over the budget that cannot be cut | `InputError`: the size, and where to read it whole |
| `unauthorized`, `internal`, anything else | `ServiceUnavailableError`: stop, the operator must look; the reason is in the log of the plugin |
