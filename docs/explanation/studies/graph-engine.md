---
title: Graph engine
description: Spike 3 of brief §13. Which petgraph and rustworkx-core functions compute each §6 metric, their traps, determinism and timings.
audience: contributors
status: complete
updated: 2026-12-29
---

# Graph engine

## Question

For each §6 metric: which function, under which graph-type constraints, and what is hand-written? Is betweenness bit-stable? Which graph type suits what-if? Is it fast enough at 10k/40k and 50k/200k?

## Method

Code in `spikes/graph-engine/`: 11 tests on tiny graphs with hand-computed answers, a stack-depth probe, a bit-comparison program and a benchmark. The generator (seed 42) has 45% components, 30% APIs, 25% resources, skewed choices (hubs), about 1% parallel edges, and a `back` share of API consumptions that may point anywhere (cycles). Rust 1.100.1, release build, 4 cores shared with other agents (load below).

## Evidence

Versions, latest on crates.io on 2026-12-29: [petgraph 0.8.3](https://docs.rs/petgraph/0.8.3/petgraph/), [rustworkx-core 0.18.1](https://docs.rs/rustworkx-core/0.18.1/rustworkx_core/) (needs Rust 1.85, depends on petgraph 0.8), rayon 1.12.0. Verified by running unless marked otherwise.

### Function per metric (`pg` = petgraph, `rx` = rustworkx-core)

| Metric | Function | Constraint | Hand-written |
|---|---|---|---|
| Fan-in, fan-out | `neighbors_directed` | repeats a neighbor per parallel edge | dedup |
| Blast radius / exposure | `rx::traversal::ancestors` / `descendants` | result includes the start node | group counts; all-nodes pass |
| Depth above/below | `pg::algo::kosaraju_scc` + DP | `rx::dag_algo::longest_path` gives one global path, `None` on a cycle | per-node DP |
| Node, edge betweenness | `rx::centrality::betweenness_centrality`, `edge_betweenness_centrality` | directed; needs `IntoNeighborsDirected` | deduped input; see determinism |
| Cycles | `pg::algo::kosaraju_scc`, keep size > 1 | not `tarjan_scc` (recursive) | filter, sort |
| Islands | `rx::connectivity::connected_components` | weak components even on a directed graph | sort (returns sets) |
| Articulation points, bridges | `rx::connectivity::articulation_points`, `bridges` | `Undirected` enforced by type; input must be simple | build U |
| Cross-boundary sharing | none | | distinct attributes over dependents |
| Reachability | `pg::algo::has_path_connecting` | | |
| Shortest path | `pg::algo::astar`, unit cost, zero heuristic | ties follow edge insertion order | none if insertion is canonical |
| What-if | `StableGraph::remove_node` / `remove_edge` on a clone | | diff |
| Closeness (only if used) | `rx::centrality::closeness_centrality` | not tested | |

### Traps found

- **Betweenness conventions** (directed, 3-node chain, middle node): raw 1; normalized `1/((n-1)(n-2))` = 0.5; with `include_endpoints`, raw 3, normalized `1/(n(n-1))`. Edge betweenness normalizes by `1/(n(n-1))`. `n` counts isolated nodes. For `n <= 2` node normalization is skipped.
- **Parallel edges** count as extra shortest paths: a diamond gives 0.5/0.5; doubling one edge gives 2/3 and 1/3. Self-loops do not change betweenness.
- **Bridges with parallel edges are wrong** in both libraries (two edges between a pair are reported as bridge). U must merge them and drop self-loops.
- **`pg::algo::articulation_points` panics on any `StableGraph`**, with or without holes (bitset sized from `size_hint`).
- **petgraph's `articulation_points` and `bridges` accept a directed graph** without complaint; `articulation_points` gave a wrong answer on `a→b←c` (`bridges`: type bounds read, not run). rustworkx rejects it at compile time.
- `pg::algo::connected_components` and `condensation` do not take `StableGraph`.
- **Recursion:** `tarjan_scc` aborts on a chain of 50k nodes on a 2 MiB stack (spawned/rayon thread default) and 200k on 8 MiB. `kosaraju_scc`, `toposort`, `longest_path` and both libraries' articulation points and bridges passed 200k on 2 MiB.

### Determinism (10k graph, rustworkx parallel threshold 0)

| Run | Differs from sequential (nodes of 10,000; edges of 39,606) | Max relative difference |
|---|---|---|
| Sequential (`usize::MAX`), repeated | 0 | 0 |
| Parallel, 1 thread, 3 runs | 0 | 0 |
| Parallel, 2/4/8 threads, 3 runs each | about 2,300–2,600 nodes; about 7,800–9,100 edges (varies per run) | 2.7e-14 |
| Sequential, edges inserted in reverse | 1,584 nodes | 4.9e-16 |
| Hand-written chunked Brandes, 1/2/4/8 threads | 0 between runs | 0 |

rustworkx adds each source's contribution in completion order. So parallel output is **not** byte-identical, and even sequential bits depend on insertion order. The hand-written version (about 70 lines) uses 64 fixed source chunks summed in order; it matches rustworkx within 1e-6 relative on a 300-node graph.

### Graph type

| Type | Removal | Fit |
|---|---|---|
| `Graph` | swaps the last index into the hole (verified) | ids shift: poor for what-if |
| `StableGraph` | indices stable (verified) | **use it**; rustworkx functions above handle holes |
| `Csr` | no node removal, no parallel edges, no `IntoNeighborsDirected` (docs only) | unusable here |

### Timings (ms)

Columns are `back` = 0.01 / 0.001. Load average 5.2–5.9 at 10k and 2.8–5.2 at 50k (includes this benchmark), so treat as pessimistic.

| Operation | 10k/40k | 50k/200k |
|---|---|---|
| Fan-in or fan-out, all nodes | 0.8 / 0.8 | 8 / 8 |
| Build U | 1.7 / 1.4 | 7 / 6 |
| SCC; depth both ways | 1.1; 3.5 / 1.0; 3.3 | 13; 42 / 11; 36 |
| Components; articulation points; bridges | ~1 each | 9; 10; 11 |
| Blast or exposure, one node (hub) | 0.3 | 4.7 |
| Shortest path, reachability | <0.1 | <0.5 (easy pairs only) |
| What-if clone+remove; with U, components, depths | 0.07; 3.9 | 0.7; 45 |
| Blast all nodes, naive `ancestors` | 792 / 175 | 37,967 / 3,168 |
| Blast all, reused-buffer BFS, 4 threads, with group counts | 242 / 39 | 3,047 / 515 |
| Blast all, SCC bitset union, counts only | 6 / 7 | 277 / 330 |
| Betweenness node, rx sequential / 4 threads | 1,753 / 645 | 48,733 / 21,404 |
| Betweenness edge, rx sequential / 4 threads | 2,807 / 1,692 | 78,041 / 39,321 |
| Hand Brandes node+edge, 1 / 4 threads | 939 / 648 | 20,592 / 12,599 |
| Hand Brandes, 4 threads, `back` 0.001 | 138 | 1,367 |

Betweenness rows without a second value were run at `back` 0.01 only. Shape at 0.01: largest SCC 1,624 (10k) and 6,007 (50k); mean blast 2,100 and 8,015; max fan-in 1,543 and 4,828. At 0.001: largest SCC 69 and none.

### gonum (docs only, [v0.18.0](https://pkg.go.dev/gonum.org/v1/gonum/graph); not run)

| Need | gonum |
|---|---|
| Node, edge betweenness | `network.Betweenness`, `EdgeBetweenness`: unnormalized, maps of non-zero values; parallelism undocumented |
| Closeness | `network.Closeness` |
| SCC, components | `topo.TarjanSCC`, `ConnectedComponents` (undirected) |
| Articulation points, bridges | none listed |
| Shortest path | `path.DijkstraFromTo`, `AStar` |
| Blast radius, depth, what-if diff | hand-written |

## Answer

Rust with petgraph and rustworkx-core is sufficient; no Go prototype is needed.

- Model D as `StableDiGraph` with small weights (indices into a node table), inserting nodes and edges in ref/id order. Derive two views: D-simple (parallel edges merged, no self-loops) for betweenness and degrees, and U (`StableUnGraph`, simple) for connectivity.
- Betweenness: hand-write the chunked deterministic Brandes and keep rustworkx as the test oracle. It is parallel, bit-stable across thread counts and computes node and edge values in one pass (12.6 s against about 60 s for two rustworkx parallel runs at 50k).
- Blast radius for the ranked table: parallel per-node BFS with reused buffers. It also yields distinct system/domain/owner counts. The bitset union is the faster option if only sizes are needed, but takes up to about 310 MB at 50k.
- Cost of betweenness grows with reachable-set size, so cycle density matters more than node count (9x between the two shapes at 50k). Compute it once per snapshot, off the request path.

## Confidence

High for function choice, traps and determinism on one machine and architecture. Medium for timings: synthetic shape, shared machine, single runs for the slow rows. Not verified: real catalog shape, peak memory (memory figures are arithmetic), other CPU architectures, closeness, path timing on long paths.

## Effect on the design

- **Appendix A is stale:** rustworkx-core is 0.18.1, not 0.17.x. Pin it.
- **§4.1 confirmed**, with one correction: the hand-written list is not empty (deduped views, per-node depth, all-node blast radius, deterministic betweenness, what-if diff).
- **§6 determinism:** rustworkx parallel betweenness breaks byte-identical output. Recommended ADR: hand-written deterministic parallel Brandes. Cheaper fallback: `parallel_threshold = usize::MAX`, 7–10x slower than the hand version on 4 threads (node plus edge: 4.6 s at 10k, 127 s at 50k).
- **Specify in the ADR/specs:** betweenness runs on D-simple, so edge betweenness belongs to a `(source, target)` pair and is shared by its class edges; record the normalization (`include_endpoints = false`, directed).
- **Lint or review rule:** never call `tarjan_scc` or `pg::algo::articulation_points`.
