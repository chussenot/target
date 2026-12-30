---
title: TARGET build brief
description: Source of intent for building TARGET with a coding agent. Covers product, semantics, decisions, process and gates.
audience: contributors, maintainers
status: active
updated: 2026-12-30
---

# TARGET build brief

Backstage topology and structural resilience intelligence.
Repository: https://github.com/chussenot/target (greenfield, no implementation yet).

You are the lead engineer on TARGET, working with a human operator who reviews your work at defined gates. This file is the source of intent for the project. It is committed as `docs/explanation/brief.md`. Read it at the start of every session. When something you find contradicts it, follow §12.4 instead of deviating silently.

## 0. Operator inputs

The operator fills this in before launch. A blank cell means "use the default". Ask a question only when a blank blocks you.

| Input | Value | Default when blank |
|---|---|---|
| Implementation language | | Rust (§4.1) |
| Backstage version of the target instance | | latest stable; record the version you pin |
| Frontend system of the target instance | | new frontend system |
| Catalog size | | assume 10k entities, 40k relations |
| npm scope for the plugin package | | `@internal` |
| Deployment target for `target serve` | | one container on Kubernetes, single replica |
| Review gates (§12.2) | | on |
| Push and open pull requests | | no, commit locally only |

You never need production credentials. When a step needs the real catalog, the operator runs the binary and shares the output.

## 1. Product

TARGET turns a Backstage Software Catalog into a typed dependency graph and uses it to answer one operational question: where should we look first when we investigate resilience?

It produces two things:

1. A ranked list of **targets**: components, APIs, resources and dependency edges that are structurally important.
2. A **target dossier** for each one: why it stands out, what would be affected if it were unavailable, which concrete surfaces could be probed (API operations, shared resources, dependency edges), who to involve, and what the catalog cannot tell us.

Dossiers are inputs for people and for other tools: architecture reviews, game days, fire drills, experiments run elsewhere. TARGET describes and prioritizes. It never executes anything.

Questions the MVP must answer:

1. What does the declared architecture look like?
2. Which entities have the most dependents, directly and transitively?
3. Which entities sit on many dependency chains?
4. Which resources and APIs are shared across systems, domains and owners?
5. Which entities and edges couple otherwise separate clusters?
6. Where are the dependency cycles?
7. What is the upper-bound blast radius of losing a given entity?
8. For a given target, which API operations and resources are the surfaces to probe, and who consumes them?
9. How complete is the catalog around each finding, and how far should it be trusted?

## 2. Boundaries

**MVP data source.** The Backstage Software Catalog API only, read-only.

**Designed for, not built.** Tsuga API, OpenTelemetry, AWS APIs, GCP APIs, Kubernetes. The extension point is the canonical graph contract (§5): a future source emits canonical nodes and edges with provenance. Do not add a source trait, plugin system or adapter layer until a second source actually exists.

**Excluded permanently.**

- Datadog in every form: no integration, compatibility layer, model, dependency or roadmap item, and no Datadog probe in an export.
- Failure injection.
- Experiment orchestration: start, schedule, stop, approve.
- Infrastructure modification, including any Kubernetes permission.
- Any integration with Toxiproxy or Chaos Mesh.
- Any integration with LitmusChaos but one: TARGET may generate Litmus resources as files. No other form of integration: no client of a Litmus or Kubernetes API, no ChaosCenter call, no dependency on a Litmus library.

TARGET may describe what could be probed, may compute hypothetical removals mathematically, may draft and validate an experiment proposal, may render Litmus resources from it as files, and may attach a result produced elsewhere. That is the whole of its relationship with chaos engineering.

(Amended on 2026-12-30, when [Gate 3](reviews/gate-3.md) approved [ADR 0017](decisions/0017-litmus-resources-as-files.md): until then this list excluded any integration with LitmusChaos and the sentence stopped at hypothetical removals; it states intent, and nothing of what the amendment allows was built on that date.)

**Out of scope for the MVP. Do not create specs or beads for these.** Runtime sources, a database, per-user permissions, write endpoints, notifications, trend dashboards, multi-tenancy.

## 3. Semantics to get right

These rules matter more than any technology choice. An analysis that is fast and wrong on direction or meaning is worse than no analysis, because people will act on it.

### 3.1 Edge direction

A canonical edge `u → v` means **u requires v**. Failure propagates against the arrow: if `v` is unavailable, `u` may be affected. The blast radius of `v` is the set of nodes that can reach `v`.

### 3.2 Relation mapping

Backstage emits every relation as a pair (forward on one entity, inverse on the other). Collapse each pair into one canonical edge and keep both original relation names as provenance.

| Declared relation (inverse) | Canonical edge | Class | In dependency projection |
|---|---|---|---|
| `dependsOn` (`dependencyOf`) | source → target | `technical`, or `infrastructure` when the target is a Resource | yes |
| `consumesApi` (`apiConsumedBy`) | consumer → API | `api-consumption` | yes |
| `providesApi` (`apiProvidedBy`) | API → provider | `api-provision` | yes. The arrow is the reverse of the declaration: the API requires its provider |
| `partOf` (`hasPart`) | child → parent | `containment` | no |
| `ownedBy` (`ownerOf`) | entity → owner | `ownership` | no |
| any other relation | as declared | `unknown` | no, reported by coverage (§8) |

Containment and ownership are grouping dimensions and attributes. They never create a path in any analysis.

Component types are free-form. A component of type `library` is a build-time dependency and cannot be "down". The set of kinds and types included in the dependency projection is configurable, excludes `library` by default, and every output states what was excluded.

### 3.3 Declared dependencies are conjunctive

The catalog has no way to say "either of these". Every declared dependency is read as required. Four consequences:

- Two paths from A to D are not redundancy. They are two ways D's failure reaches A. Never label path multiplicity as "alternative path", "redundancy" or "fallback" on catalog data alone.
- Runtime redundancy (replicas, failover, multi-region) is invisible. An entity with a large blast radius is a **Potential SPOF**: a single catalog entity that many things require. Whether it is redundant in production goes under "unknowns" in its dossier.
- Hard and soft dependencies look the same. Blast radius is an upper bound, and every output that shows one says so.
- The one hint of "either of" in the catalog is an API with several providers. Its meaning is ambiguous. Flag it in coverage and in the dossier. Do not guess.

### 3.4 Two projections, never mixed

- **Dependency projection (D).** Directed. Nodes: Component, API, Resource (after the type filter of §3.2). Edges: the four classes marked "yes" above. Used for everything about impact and propagation.
- **Coupling projection (U).** Undirected simple graph derived from D by dropping direction and merging parallel edges. Used only for connectivity structure: components, articulation points, bridges.

Each metric in §6 names its projection. A result computed on U is never described in propagation terms, and an articulation point is not a SPOF by itself.

### 3.5 Endpoint granularity

The catalog says which component consumes which API, not which operation. Operations therefore inherit the structural position of their API. List them in the dossier as probe surfaces with their consumers. Do not rank operations against each other; that needs runtime data, which is a future source.

## 4. Decisions already made

These are defaults with reasons. Stage A verifies each one with a short spike. Overturn a decision only with evidence, in an ADR, and raise it at Gate 1.

### 4.1 Language: Rust

One static binary, no runtime to ship. `rustworkx-core`, the Rust core of rustworkx built on petgraph, exposes the algorithms natively (betweenness, edge betweenness, closeness, articulation points, bridges, connected components, cycles, longest path), and petgraph covers strongly connected components and traversal. That keeps rustworkx as the engine without a Python service.

Ranked alternatives:

1. Rust with petgraph and rustworkx-core. Default.
2. Go with gonum. Simpler HTTP and CLI story, but gonum's graph packages cover centrality and SCC, not articulation points or bridges, which would be hand-written and separately verified.
3. Python analysis service using rustworkx. Rejected for the MVP: a second deployable and a Python runtime for no analytical gain.

### 4.2 Shape: one binary, pure core

A binary named `target` with CLI subcommands, one of which (`serve`) exposes the HTTP API. The model, analytics and dossier logic live in a library crate with no IO, so they can be tested without a network or a filesystem.

```mermaid
flowchart LR
  subgraph Backstage
    FE[TARGET frontend plugin] --> PX[proxy backend]
    CAT[Catalog API]
  end
  PX -->|GET only| API[target serve]
  CLI[target CLI] --> CORE[core library: model, analytics, dossier]
  API --> CORE
  ING[ingestion] -->|by-query, service token| CAT
  ING --> SNAP[(snapshot files)]
  SNAP --> CORE
```

### 4.3 Backstage integration: frontend plugin plus proxy

A frontend plugin calls `target serve` through the Backstage proxy backend. No custom Backstage backend plugin in the MVP.

```yaml
proxy:
  endpoints:
    '/target':
      target: http://target.<namespace>.svc:8080
      credentials: require
      allowedMethods: ['GET']
      headers:
        Authorization: Bearer ${TARGET_API_TOKEN}
```

The HTTP API is read-only and every endpoint is a GET, which is what makes `allowedMethods: ['GET']` possible. When `TARGET_API_TOKEN` is set, `target serve` rejects requests without it, so the service is not open to everything else on the cluster network.

Known limitation, to record as an ADR: TARGET reads the catalog with a service token, so catalog permission policies are bypassed and every signed-in Backstage user sees the whole graph. Acceptable when the catalog is open to all engineers. If the operator's catalog has restricted entities, the fix is a Backstage backend plugin that checks permissions, and that is a post-MVP decision.

### 4.4 Catalog access

`GET /api/catalog/entities/by-query` with cursor pagination. Authenticate with a static external access token whose access restrictions limit it to reading the catalog. The token comes from the environment, is never logged and never written into a snapshot.

### 4.5 Persistence: files, no database

A snapshot is an immutable canonical JSON file in a data directory. Its id is the hash of its canonical serialization, so ingesting an unchanged catalog twice yields the same id. Analysis results are recomputed deterministically from the snapshot and cached in memory by `serve`. Comparing two snapshots is set arithmetic on nodes and edges.

Introduce SQLite or PostgreSQL only with a demonstrated need and an ADR. No graph database.

Consequence to document: on Kubernetes, snapshot history needs a volume. Without one, history is lost on restart and the current state is rebuilt from the catalog.

### 4.6 Visualization: Cytoscape.js with server-side subgraphs

The explorer never loads the whole graph by default. It starts from a search result or a target and expands neighborhoods, and the server returns subgraphs. Systems and domains render as compound nodes. With a viewport of a few hundred elements, Cytoscape.js is sufficient and brings compound nodes, layered layouts for dependency views and mature interaction.

Fallback: Sigma.js with Graphology if a whole-catalog overview turns out to be required. It renders far larger graphs on WebGL, but grouping nodes is hard to build with it. Decide with measurements on the 10k fixture, not on appearance.

### 4.7 Two views, not four

1. **Targets.** Ranked table with facets (kind, system, domain, owner, classification), a dossier panel, and what-if from the selected target.
2. **Topology Explorer.** Search, neighborhood expansion, relation class filters, direction display, path highlighting, entity details.

Separate "network analytics", "structural resilience" and "investigation prioritization" views would be the same table sorted by different columns. Build one table well.

## 5. Canonical model and snapshots

**Node.** Stable id (the normalized entity ref, `kind:namespace/name`, lower-cased by Backstage's rules), kind, type, name, namespace, title, owner ref, system ref, domain ref (resolved through the system), lifecycle, tags, source provenance, and the original catalog entity.

**Edge.** Deterministic id from (source, class, target), source, target, class, the declared relation names that produced it, provenance (which source, which entity declared it).

**Identity rules.**

- The same entity can never appear twice. Re-ingestion never duplicates nodes or edges.
- A relation pair collapses into one edge. Different relation classes between the same two nodes stay distinct edges.
- A relation whose target does not exist in the catalog is a coverage finding (§8), not a node.
- Entity kinds ingested: Component, API, Resource, System, Domain, Group, and User only when referenced as an owner. Unknown kinds are counted by coverage and otherwise ignored.

**Snapshot.** Contains everything needed to reproduce every analysis and dossier offline: nodes, edges, parsed API operations, ingestion metadata (catalog URL, time, tool version, filters applied). Snapshots are immutable; what-if works on a copy in memory.

API definitions can be large. Store the parsed operations and a hash of the definition; decide in Stage B whether the raw definition is kept.

## 6. Analytics

| Metric | Projection | Definition | Read as |
|---|---|---|---|
| Fan-in | D | distinct direct dependents | many things require it directly |
| Fan-out | D | distinct direct dependencies | it requires many things |
| Blast radius | D | every node that can reach it, with counts by kind, system, domain, owner | upper-bound impact |
| Exposure | D | every node it can reach | everything that must be up for it to work |
| Dependency depth | D, cycles condensed | longest chain above and below | how deep it sits |
| Betweenness, node and edge | D, directed | shortest-path betweenness | transit point of dependency chains |
| Cycles | D | strongly connected components larger than one node | mutual dependencies |
| Islands | U | connected components | disconnected parts of the catalog |
| Articulation points, bridges | U | standard definitions | coupling points between clusters |
| Cross-boundary sharing | D plus attributes | distinct systems, domains and owners among dependents | shared resource or shared API |

Also provide reachability and shortest dependency path between two entities, for explanation and path highlighting.

Compute closeness or any other metric only if a dossier field or a view uses it.

**What-if.** Remove nodes or edges from a copy of the graph and report the difference: entities that lose a required dependency, impact by system, domain and owner, and the change in U's components. Recompute centralities only on request, since they dominate the cost.

**Naming rules for all outputs.** "Potential SPOF", never "SPOF". "Upper bound" next to every blast radius. "Declared" for anything read from the catalog. No "redundant", "alternative path" or "fallback".

**Determinism.** The same snapshot and tool version produce byte-identical output. Sort every list by value then entity ref. Check whether parallel execution changes floating-point results from run to run; if it does, force sequential execution or define a rounding rule in an ADR.

## 7. Targets and dossiers

### 7.1 Classification

A target carries one or more labels, each with its evidence (metric, value, rank or threshold, supporting node and edge ids):

`fan-in hub`, `fan-out hub`, `transit point`, `shared resource`, `shared API`, `cluster coupling`, `cycle member`, `potential SPOF`.

High connectivity alone does not make a potential SPOF. Define each label's rule in the spec, with a fixture that triggers it and one that does not.

### 7.2 Ranking

No opaque score. Each dimension is shown on its own and the table sorts by any of them. The default order is by blast radius. If a composite priority is introduced, it must be reproducible by hand from the contributing values displayed next to it, with its weights in configuration and in the output. Decide in an ADR.

### 7.3 Dossier content

One JSON document per target, with a Markdown rendering generated from that JSON and nothing else.

- **Target.** Ref, kind, type, owner, system, domain, lifecycle, link to the Backstage entity page.
- **Snapshot.** Id, ingestion time, tool version.
- **Why.** Classification labels with evidence.
- **Impact, upper bound.** Direct dependents, transitive dependents, affected systems, domains and owning teams.
- **Exposure.** What the target itself requires, shared resources among them.
- **Surfaces to probe.**
  - Provided APIs: type, consumers, and operations extracted from the definition (method and path for OpenAPI, channel and action for AsyncAPI, service and method for gRPC), with the parse status.
  - Resources: type and the other entities that share them.
  - Dependency edges: the consumer-to-target edges that carry the most dependency chains.
- **Investigation questions.** A small fixed set of templates filled from the evidence, phrased as questions and independent of any tool. Examples:
  - "If `<api>` is unavailable, do its `<n>` consumers fail, degrade or serve stale data? Start with consumers outside `<system>`: `<list>`."
  - "`<resource>` is required by components of `<k>` teams across `<m>` systems. What happens to each when it is slow rather than down?"
  - "`<a>`, `<b>` and `<c>` require each other. Can any of them start alone?"
- **Unknowns.** Runtime redundancy, dependency criticality, operation-level usage, missing or unparseable API definitions, sparse relations around the target.
- **Confidence.** Rule-based and displayed with its inputs (for example: owner and system present, definitions parse, share of neighbors declaring any relation). It describes catalog completeness. It is not a probability.

Every number in a dossier is traceable to node and edge ids in the snapshot.

## 8. Catalog coverage

The analysis is only as good as the declared relations. In a sparsely filled catalog, hubs reflect which teams maintain their descriptors, not the architecture. The coverage report is therefore the first capability built and the basis of a go or no-go decision (§12.3).

It reports, overall and broken down by owner and system:

- Entity counts by kind and type.
- Share of components with at least one outgoing dependency edge, and with at least one incoming.
- Components and resources with no dependency edge at all.
- Relations whose target does not exist.
- APIs without provider, without consumer, with several providers, without a parseable definition.
- Resources nobody depends on.
- Entities without owner or system.
- Relation types of class `unknown`.
- What the type filter excluded.

The tool reports. The operator decides whether the catalog supports the analysis.

## 9. Interfaces

Sketches to refine in Stage B. The JSON output of the CLI and the HTTP API share one set of types.

```
target ingest      catalog → snapshot file, prints the snapshot id
target coverage    catalog completeness report
target targets     ranked targets
target dossier <entity-ref>
target whatif --remove <entity-ref>... [--remove-edge <src>,<class>,<dst>]
target diff <snapshot-a> <snapshot-b>
target serve       HTTP API
```

Common flags: `--snapshot <id|latest|path>`, `--format table|json|md`, `--data-dir`. `target ingest --from-file` loads entity YAML or a canonical graph file, for fixtures and offline work.

```
GET /healthz
GET /readyz                       ready once a snapshot is loaded
GET /api/v1/snapshots
GET /api/v1/snapshots/diff        ?from=&to=
GET /api/v1/coverage
GET /api/v1/targets               ?kind=&system=&domain=&owner=&label=&sort=&limit=&cursor=
GET /api/v1/dossier               ?ref=&format=json|md
GET /api/v1/graph/neighborhood    ?ref=&depth=&direction=&classes=
GET /api/v1/graph/path            ?from=&to=
GET /api/v1/graph/overview        aggregated by system and domain
GET /api/v1/whatif                ?remove=&remove=&removeEdge=
GET /api/v1/openapi.json
```

- Entity refs travel as query parameters, never as path segments. They contain `:` and `/`, and encoded slashes do not survive every proxy.
- Every response carries the snapshot id and ingestion time.
- `serve` refreshes from the catalog on an interval, one refresh at a time, and keeps serving the previous snapshot when a refresh fails.
- The API is described by an OpenAPI document, and the plugin's TypeScript types are generated from it.
- Structured JSON logs with snapshot id and durations. Listen on localhost unless told otherwise.

## 10. Backstage plugin

A frontend plugin following the conventions of the pinned Backstage version, calling the proxy through Backstage's discovery and fetch APIs. It provides the two views of §4.7 and a navigation entry.

Before building, study the existing Catalog Graph plugin and state in one paragraph what TARGET adds beyond it. Do not rebuild what it already does.

Use the smallest development environment that exercises the proxy path end to end at least once. A full Backstage instance in Docker Compose is justified only if nothing lighter does that.

Optional, only after §15 is met: a dossier tab on the catalog entity page.

## 11. Verification

Graph analysis here is correctness-sensitive. Treat it that way.

**Fixtures with known properties.** Each is a set of Backstage entity YAML files plus an expected-properties file computed by hand:

1. Linear chain
2. Star
3. Diamond
4. Shared database
5. Bridge between two clusters
6. Cycle
7. Disconnected components
8. Several paths between the same endpoints
9. Large catalog from a seeded generator (invariants asserted, not values)

Every fixture also exercises the model: relation pairs, an `ownedBy` edge that must not create a path, a `library` component, a dangling relation, an API with two providers.

**Tests.**

- Unit tests against the expected-properties files for every metric of §6 and every label of §7.1.
- Property-based tests for invariants: blast radius contains the direct dependents; removing a node never enlarges anyone's exposure; ingestion is idempotent; output is byte-identical across runs; an ownership or containment edge never changes a D or U result.
- Integration tests against a mock catalog server that paginates with a small page size and exercises authentication failure, rate limiting and server errors.
- Golden files for dossiers in JSON and Markdown.
- A contract test that the OpenAPI document matches the handlers.
- Benchmarks on the large fixture. Record a baseline in `docs/explanation/studies/` before any optimization.

Do not weaken a test to make it pass. Fix the cause, or report that you cannot.

## 12. Process

### 12.1 Stages

**Stage 0. Bootstrap.** Check the toolchain. Check the installed OpenSpec and Beads versions and read their own help and generated instructions instead of relying on memory, since both changed their workflows in 2026. Create a short `CLAUDE.md` (pointer to this brief, invariants of §3, commands), `docs/reference/status.md`, `.gitignore`, `mise.toml`.

**Stage A. Research.** Run the spikes of §13, in parallel subagents where possible. Each produces `docs/explanation/studies/<slug>.md`, two pages at most: question, method, evidence with links and versions, answer, confidence, effect on the design. Spike code lives in `spikes/`, is disposable, and never becomes production code without going through specs and beads.

**Stage B. Architecture.** `docs/explanation/architecture.md` with Mermaid diagrams: context, components, data flow, crate boundaries, canonical schema, metric catalogue, API contract, security model, deployment. One ADR per decision of §4, confirming or overturning it. A risk register.

**Gate 1.**

**Stage C. OpenSpec.** Specifications describe behavior and verifiable outcomes, with scenarios that reference the fixtures. No implementation detail. Proposed capabilities, to adjust to the architecture: `catalog-ingestion`, `canonical-graph-model`, `catalog-coverage`, `graph-analytics`, `target-dossier`, `snapshot-management`, `http-api`, `topology-visualization`. Validation is not a capability; it is how each spec is verified. Specs pass the tool's own validation.

**Stage D. Beads.** Build the implementation graph from the specs.

- One epic per slice of §12.3.
- Every bead traces to a spec requirement and names its verification command and done criteria.
- Every bead is executable by a fresh agent with no access to this conversation.
- Dependencies are real blockers only. No duplicate and no speculative beads.
- The critical path and the parallel workstreams are identified.
- Check: the ready queue contains only unblocked Slice 1 beads, and the graph has no cycle.

**Gate 2.**

**Stage E. Implementation.** By slices, in order.

**Stage F. MVP verification.** §15.

### 12.2 Gates

At a gate, write `docs/explanation/reviews/gate-<n>.md` and stop. The packet contains:

1. Decisions that need a human call, ranked, each with your recommendation.
2. Where the work departs from this brief, and why.
3. Open risks.
4. The findings of an independent review: a subagent with fresh context checks the deliverables against this brief and reports.

Gate 1 covers Stages A and B. Gate 2 covers Stages C and D together. If the operator set review gates to off in §0, the independent review replaces the operator, its findings are resolved or recorded, and you proceed.

### 12.3 Slices

| Slice | Delivers | Ends with |
|---|---|---|
| 1. Ingest and coverage | catalog client, normalization, snapshot files, `ingest`, `coverage` | **Data gate**: the operator runs coverage on the real catalog and decides whether to continue |
| 2. Analytics and dossiers | projections, metrics, classification, ranking, API operation extraction, `targets`, `dossier`, `whatif`, `diff` | demo on fixtures |
| 3. HTTP API | `serve`, OpenAPI contract, refresh loop, health endpoints | demo with curl |
| 4. Backstage plugin | proxy configuration, Targets view, Topology Explorer | demo in Backstage |
| 5. MVP verification | demo script, benchmark baseline, documentation | §15 |

Each slice ends with working, tested software, a short list of demo commands, and an updated `docs/reference/status.md`.

### 12.4 Working rules

- When evidence contradicts this brief, do not follow the brief blindly and do not deviate silently. Write up the conflict as a draft ADR with a recommendation. Raise it at the next gate, or immediately if it blocks you.
- State what you verified and how. Mark anything you could not verify.
- For Backstage, OpenSpec, Beads and every library, trust the pinned version's documentation and the installed tool over your memory. Record versions.
- Keep the working context lean. Long findings go into files; conversation carries summaries.
- Make the change that was specified. Note adjacent improvements as beads rather than doing them in passing.

### 12.5 Session protocol

At the start of a session, read `CLAUDE.md`, this brief and `docs/reference/status.md`. From Stage D on, the Beads ready queue is the work queue. At the end of a session, update `docs/reference/status.md`, update the beads you touched, and commit.

## 13. Research spikes

Each spike answers closed questions. Keep them short.

1. **Catalog API.** On the pinned version: the pagination contract and maximum page size of `by-query`; field selection; whether each entity lists both forward and inverse relations; ref normalization rules; whether API definitions arrive inlined; payload size at 10k entities; rate limits; how to restrict a static token to catalog reads; what a filtered or permission-restricted response looks like.
2. **Relation semantics.** Which relation types exist on the pinned version beyond the five pairs of §3.2; how complete the pairs are in practice; what a dangling relation looks like; `subcomponentOf`; APIs with several providers. Measure relation density on at least one public example catalog.
3. **Graph engine.** For each metric of §6: the petgraph or rustworkx-core function, its graph-type constraints (directed or undirected), and what must be written by hand. Bit-level stability of betweenness under parallel execution. Graph type suited to what-if. Timing at 10k/40k and 50k/200k. Compare with gonum in a table only; build a Go prototype only if the Rust spike fails.
4. **API definition parsing.** Minimal, lenient extraction of operations from OpenAPI 3, Swagger 2, AsyncAPI and protobuf definitions. What to do with GraphQL. Size limits. Prefer reading the few fields needed over full validating parsers.
5. **Visualization.** Cytoscape.js, Sigma.js with Graphology, and reuse of Backstage's own graph components. Measure on the 10k fixture: a neighborhood of 500 elements and the whole graph. Layered layouts, compound nodes, bundle size, license, compatibility with the pinned Backstage frontend stack.
6. **Backstage plugin.** Current frontend plugin conventions on the pinned version; calling a proxy endpoint; the lightest development setup; what the Catalog Graph plugin does and where it stops; any agent skills Backstage publishes for plugin work.
7. **Prior art.** Tools and papers on dependency-graph risk analysis and failure propagation in service graphs. One page: metric definitions worth reusing, known pitfalls, what users found useless.

## 14. Repository conventions

- Rust version pinned in `rust-toolchain.toml`.
- `mise` is the task runner. No Makefile. At minimum: `mise run check` (format, lint with warnings as errors, tests), `mise run fixtures`, `mise run bench`, `mise run demo`.
- Conventional commits. Cocogitto owns versions and the changelog.
- Every Markdown file carries YAML front matter.
- ADRs in `docs/explanation/decisions/NNNN-<slug>.md`, each pricing its alternatives, not only naming the winner.
- Research, measurements and field evidence in `docs/explanation/studies/`.
- Diagrams are Mermaid inside Markdown.
- The README explains why the project exists and links to the docs instead of repeating them.
- Recurring subagent roles are written down as `.claude/agents/<role>.md` and referenced, not inlined.
- Commit locally in small commits. Push and open pull requests only if §0 says so. Never commit a secret.
- **Naming trap.** `target/` is Cargo's build directory. Ignore it with the anchored pattern `/target/`, never the bare `target/`, which would silently ignore any directory of that name. Name directories and packages `target-core`, `target-cli`, `backstage-plugin-target`; only the binary is called `target`.

## 15. MVP acceptance

`mise run demo` shows, on the fixtures and through a real proxy path:

1. Ingestion of a paginated catalog into a snapshot, idempotent across two runs.
2. A coverage report that finds the dangling relation, the multi-provider API and the excluded library.
3. A typed, directed graph in which ownership creates no path.
4. Ranked targets with labels and evidence.
5. Cluster coupling found on the bridge fixture; a cycle found on the cycle fixture.
6. A potential SPOF identified on the shared-database fixture, with its upper-bound blast radius by system and owner.
7. A dossier in JSON and Markdown listing API operations, consumers, shared resources, investigation questions, unknowns and confidence.
8. A what-if removal with a before and after comparison, the snapshot unchanged.
9. Byte-identical output across two runs on the same snapshot.
10. The Targets view and the Topology Explorer in Backstage, served through the proxy with GET only.
11. A recorded performance baseline on the large fixture.

## Appendix A. Pointers checked on 2026-12-29

Starting points, not authority. Re-verify against the versions you pin.

- rustworkx-core (0.17.x): pure Rust on petgraph; modules for centrality, connectivity, DAG algorithms and shortest paths. https://docs.rs/rustworkx-core/latest/rustworkx_core/
- Backstage catalog API: `GET /entities/by-query` with `filter`, `fields`, `limit` and cursor pagination through `pageInfo.nextCursor`; a predicate form over POST exists in recent versions. https://backstage.io/docs/features/software-catalog/software-catalog-api
- Backstage proxy: `proxy.endpoints` with `credentials` (default `require`), `allowedMethods`, `allowedHeaders`, `headers`. https://backstage.io/docs/plugins/proxying
- Backstage service-to-service auth: static tokens under `backend.auth.externalAccess`, with `accessRestrictions`; a token without restrictions can do anything. https://backstage.io/docs/auth/service-to-service-auth
- Backstage frontend system: the new system is stable and is the default for new apps; plugins use `createFrontendPlugin` and blueprints. https://backstage.io/docs/frontend-system/
- Graph rendering: Cytoscape.js renders on canvas with an experimental WebGL mode and supports compound nodes; Sigma.js renders on WebGL for much larger graphs. The comparison at https://www.sigmajs.org/compare/ is written by Sigma's maintainers; read it with that in mind.
- gonum graph packages: `network` (betweenness, closeness, PageRank), `topo` (SCC, components, cycles). https://pkg.go.dev/gonum.org/v1/gonum/graph
- OpenSpec: workflow and slash commands were reworked around an artifact-guided flow. https://github.com/Fission-AI/OpenSpec
- Beads: now backed by Dolt; `bd ready`, `bd dep add`, `bd update --claim`, `bd prime`. https://github.com/steveyegge/beads
