# Tasks

Order is the order of work. Each group is a slice of `docs/explanation/brief.md` §12.3 and ends with
working, tested software. Unless a task names another command, it is verified by
`mise run check` passing with the tests it adds.

## 1. Slice 1: ingest and coverage

- [x] 1.1 Scaffold the Rust workspace (`target-core` without IO, `target-cli` with the binary `target`), clippy configuration banning `tarjan_scc` and petgraph's `articulation_points`, `cargo deny`; verify `mise run check` runs format, clippy and tests and `target --version` prints
- [x] 1.2 Implement the canonical model, RFC 8785 serialization and the content-derived snapshot id; verify with unit tests that key order and set order of the input never change the id
- [x] 1.3 Define the fixture format (entity YAML plus `expected.json`) and write the entity files of every shape fixture (`linear-chain`, `star`, `diamond`, `shared-database`, `bridge`, `cycle`, `disconnected`, `multi-path`, `library-pass-through`, `self-consumption`) exactly as spec `graph-analytics` defines them, each with the fixed model-exercising island; verify `mise run fixtures` checks every fixture against its `expected.json` entity and relation counts
- [x] 1.4 Implement normalization of entities into nodes, edges, provenance and findings, with fixture `relation-edge-cases`; verify every scenario of spec `canonical-graph-model` up to "Edge provenance" has a passing test
- [x] 1.5 Implement API definition records and operation extraction with limits, with fixture `api-definitions`; verify the definition scenarios of `canonical-graph-model`, hostile inputs included
- [x] 1.6 Implement the snapshot store: atomic write, latest pointer, last-seen, selection, listing, retention; verify the scenarios of `snapshot-management` except diff
- [x] 1.7 Implement the catalog client against a mock catalog server that serves fixture entities in small pages; verify the client-level behavior of `catalog-ingestion`: pagination to exhaustion, deduplication, two passes, drift, retries, authentication failure, zero entities and token hygiene
- [x] 1.8 Implement `target ingest` from a catalog and from files, with the common flags; verify the remaining scenarios of `catalog-ingestion` (snapshot written, id, findings, outcome report) and that a fixture ingested from files and through the mock server gives one snapshot id
- [x] 1.9 Implement the coverage report and `target coverage` in table, JSON and Markdown; verify the scenarios of `catalog-coverage`, and that the report on `shared-database` lists the dangling relation, the two-provider API and the excluded library
- [x] 1.10 Add a live test against the Backstage test application in `backstage/`: two ingests give one id, coverage matches the example catalog; verify `scripts/live_test.sh` passes locally and document it in `docs/reference/harness.md`
- [x] 1.11 Write the Slice 1 demo commands in `docs/how-to/run-the-demo.md`, the operator instructions for the data gate, and update `docs/reference/status.md`; verify every documented command runs as written
- [ ] 1.12 Data gate, for the operator: run `target ingest` and `target coverage` on the real catalog with a read-only token, share the report, and decide whether the catalog supports the analysis; verify the decision is recorded in `docs/explanation/reviews/data-gate.md`

## 2. Slice 2: analytics and dossiers

- [x] 2.1 Add the hand-computed analysis expectations (metrics, labels, cycles, islands, cut points) to every shape fixture's `expected.json`, from the `graph-analytics` scenarios; verify `mise run fixtures` checks their consistency with the entity files
- [x] 2.2 Implement projections D, D-simple and U with the order of operations and the mask; verify the projection scenarios and a property test that ownership and containment edges change no result
- [x] 2.3 Implement fan-in, fan-out, blast radius, exposure and cross-boundary sharing; verify against every fixture's `expected.json` and the property "blast radius contains the direct dependents"
- [x] 2.4 Implement dependency depth, cycles, islands, articulation points, bridges and `separated`; verify against the fixtures
- [x] 2.5 Implement deterministic node and edge betweenness; verify against hand-computed fixtures, against rustworkx-core as an oracle within 1e-6, and bit-identical results at 1, 2, 4 and 8 threads
- [x] 2.6 Implement reachability and shortest dependency path with the documented tie-break; verify on `multi-path` and `disconnected`
- [x] 2.7 Implement labels with evidence, thresholds, platform marking, ranking and `target targets`; verify one positive and one negative fixture per label
- [x] 2.8 Implement what-if removal and `target whatif`; verify the snapshot file is unchanged and the property "removing a node never enlarges anyone's exposure", and the `snapshot-management` scenario that analysis commands never write to a snapshot
- [x] 2.9 Implement snapshot diff and `target diff`; verify added, removed and changed records between two fixture snapshots
- [x] 2.10 Implement the dossier in JSON, its Markdown rendering and `target dossier`; verify golden files for one target per fixture and that every number traces to ids present in the snapshot, and the `snapshot-management` scenario that a snapshot alone is enough for `targets` and `dossier`
- [x] 2.11 Add the seeded generator for `generated-large`, the invariant property tests, the byte-identical output test across two runs, and `mise run bench`; verify the bench prints timings at 10k/40k
- [x] 2.12 Extend `docs/how-to/run-the-demo.md` with the Slice 2 commands and update `docs/reference/status.md`; verify every documented command runs as written
- [x] 2.13 Bound label evidence so that the targets document grows linearly with the snapshot: a label's evidence names its group once (cycle, island, piece) with its size and a capped, sorted sample of member ids instead of repeating every member on every target; verify a seeded 10,000-node graph holding a 2,500-node cycle gives a targets JSON under 50 MB and that fixture label evidence still matches the oracle

## 3. Slice 3: HTTP API

- [x] 3.1 Implement `target serve`: listener, bearer token, loopback rule, health and readiness, problem JSON, structured logs; verify the matching `http-api` scenarios with in-process requests
- [x] 3.2 Implement snapshots, coverage, targets and dossier endpoints with the envelope, filters, sorting and cursor pagination; verify the matching scenarios
- [x] 3.3 Implement neighborhood, path, overview, what-if and diff endpoints with their caps and limits; verify the matching scenarios
- [x] 3.4 Implement the refresh loop, keep-previous, the collapse guard and snapshot pinning; verify against the mock catalog server, including a failing refresh and a collapsing one
- [x] 3.5 Generate the OpenAPI document from the handlers, commit it, and add the contract test; verify the test fails when a handler and the committed document differ
- [x] 3.6 Extend `docs/how-to/run-the-demo.md` with curl commands and update `docs/reference/status.md`; verify every documented command runs as written

## 4. Slice 4: Backstage plugin

- [x] 4.1 Scaffold `plugins/backstage-plugin-target` on the new frontend system, install it in `backstage/`, generate its types from the OpenAPI document, call the API through the proxy, and render a Cytoscape graph inside a Backstage page; verify `mise run backstage` and a browser check of the page
- [x] 4.2 Implement the Targets view: table, facets, sorting, pagination, wording rules; verify with component tests against recorded API responses
- [x] 4.3 Implement the dossier panel and what-if from the selected target; verify with component tests, including that API text is never rendered as HTML
- [x] 4.4 Implement the Topology Explorer: search, neighborhood expansion with truncation, class filters, direction, path highlighting, grouping toggle; verify with component tests
- [x] 4.5 Add an end-to-end browser test through the Backstage proxy with `target serve` on a fixture, covering both views and the unavailable and unauthorized states; verify the test passes and the stub log shows GET only
- [x] 4.6 Extend `docs/how-to/run-the-demo.md` with the Backstage steps and update `docs/reference/status.md`; verify the steps as written

## 5. Slice 5: MVP verification

- [x] 5.1 Implement `mise run demo` covering the eleven points of brief §15; verify it exits 0 and prints one line per point
- [x] 5.2 Record the performance baseline on `generated-large` in `docs/explanation/studies/performance-baseline.md`; verify the numbers come from `mise run bench` output committed beside it
- [x] 5.3 Add the container image and Kubernetes manifests of architecture §9 and a smoke test on the kind cluster; verify `/readyz` answers in the cluster
- [x] 5.4 Finish the README and documentation, run an independent review against brief §15, resolve or record its findings, and update `docs/reference/status.md`; verify `mise run check` and `mise run demo`

## Workflow follow-up

- Archive the change once the operator has accepted the MVP.
