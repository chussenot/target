# TARGET dossier: `component:default/r1`

## Target

- **Entity:** `component:default/r1`
- **Kind:** Component
- **Declared type:** `service`
- **Declared owner:** `group:default/team-bridge`
- **Declared system:** `system:default/right`
- **Domain declared by the system:** not declared
- **Declared lifecycle:** `production`
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `93b69bcb4f04203359d881974b0d55597d92d909f726f5ed4df7222b03417036`
- **First ingested:** `2026-01-01T00:00:00.000Z`
- **Catalog read:** `file`
- **Ingested by tool version:** `0.3.0`
- **Catalog seen to change during the ingest:** no

## Analysis configuration

- **Tool version:** 0.3.0
- **Excluded component types:** `library` (1 excluded)
- **Nodes of an excluded type:** 1 (crossed by dependency chains, never a target, in no count)
- **Label thresholds:** top percent (p) 5, fan-in floor 5, fan-out floor 5, transit floor 5, Potential SPOF floor 5, separated floor (s) 5
- **Platform entities:** none configured
- **Dependency edges listed:** at most 10
- **Neighbour share threshold:** 0.5

## Why

2 labels. Each label is one rule on the declared graph, with its evidence; there is no combined score.

### Cluster coupling

An articulation point or a bridge of the declared graph, direction dropped, whose removal leaves at least s nodes of its own island outside the largest piece (separated ≥ s). The island, its pieces and the separated count are counts of nodes, nodes of an excluded type included. It describes connectivity of the declared graph only.

- **Value:** connectivity of the declared graph, direction dropped: without it, 5 nodes are outside the largest piece (at least s = 5); pieces of 5 and 6 out of the 12 nodes of `island:component:default/l1`

### Transit point

Transit of declared dependency chains: the betweenness ranks in the top p percent of its population and is at least the transit floor before normalization; a node also has at least one dependent and one dependency.

- **Value:** transit of declared dependency chains: betweenness 0.142857142857 (30 before normalization, at least the transit floor of 5)
- **Rank:** rank 1 of 16 (top 5 percent: rank 1 or better)
- **Neighbours:** fan-in 1, fan-out 2

## Impact, upper bound over declared dependencies

What requires the target, directly and through chains of declared dependencies. Every declared dependency is read as required, so each count is an upper bound over declared dependencies: what nobody declared is not in it.

| Impact | Count (upper bound over declared dependencies) | Declared entities |
| --- | ---: | --- |
| Direct dependents | 1 | `component:default/l1` |
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 6 | `component:default/l1`, `component:default/l2`, `component:default/l3`, `component:default/l4`, `component:default/l5`, `component:default/l6` |
| Declared systems of the transitive dependents | 1 | `system:default/left` |
| Declared domains of the transitive dependents | 0 | none |
| Declared owners of the transitive dependents | 1 | `group:default/team-bridge` |

### Transitive dependents by kind and declared attribute, upper bound over declared dependencies

| Counted by | Value | Transitive dependents (upper bound over declared dependencies) |
| --- | --- | ---: |
| kind | Component | 6 |
| declared system | `system:default/left` | 6 |
| declared owner | `group:default/team-bridge` | 6 |

## Exposure

What the target itself requires, directly and through chains of declared dependencies.

| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 2 | `component:default/r2`, `component:default/r6` |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 5 | `component:default/r2`, `component:default/r3`, `component:default/r4`, `component:default/r5`, `component:default/r6` |
| Shared resources among them | 0 | none |

## Surfaces to probe

### Dependency edges

3 declared dependency edges touch the target, on both sides; 3 listed, by edge betweenness and then edge id (at most 10). Each is a declared edge that carries dependency chains: its betweenness counts the shortest chains of declared dependencies that pass over it.

| Declared edge id | Side | Class | Edge betweenness | Before normalization | Labels |
| --- | --- | --- | ---: | ---: | --- |
| `component:default/l1 technical component:default/r1` | requires the target | technical | 0.15 | 36 | Cluster coupling, Transit point |
| `component:default/r1 technical component:default/r2` | required by the target | technical | 0.116666666667 | 28 | - |
| `component:default/r1 technical component:default/r6` | required by the target | technical | 0.0291666666667 | 7 | - |

- `component:default/l1` requires `component:default/r1`, Cluster coupling: connectivity of the declared graph, direction dropped: without it, 6 nodes are outside the largest piece (at least s = 5); pieces of 6 and 6 out of the 12 nodes of `island:component:default/l1`
- `component:default/l1` requires `component:default/r1`, Transit point: transit of declared dependency chains: edge betweenness 0.15 (36 before normalization, at least the transit floor of 5), rank 1 of 15 (top 5 percent: rank 1 or better)

## Investigation questions

Fixed templates, filled with ids and counts of the sections above.

- `component:default/r1` has 1 declared direct dependent: `component:default/l1`. Does it fail open, serve cached data or treat `component:default/r1` as optional?

## Unknowns

What the catalog cannot tell about this target.

- Runtime redundancy of the target: the catalog cannot show whether it is replicated in production.
- Whether each declared dependency is hard or soft: the catalog declares that a dependency exists, not what happens without it. Every declared dependency is read as required.
- Which operations each consumer uses: the catalog declares the consumers of an API, not those of its operations.
- Undeclared and implicit infrastructure dependencies, such as DNS, identity, the network or a message bus: what nobody declared is in no list and in no count of this dossier, so the real impact can be larger.

## Confidence

- **Catalog completeness:** high (0 of 4 checks failed)

Completeness of the catalog around the target, from four pass or fail checks. It describes what the catalog declares; it does not say how likely a failure is.

| Check | Result | Input |
| --- | --- | --- |
| Owner declared | passed | `group:default/team-bridge` |
| System declared | passed | `system:default/right` |
| Every definition of its own or provided APIs parsed | passed | no API definition to parse |
| Direct neighbours that declare a dependency edge themselves | passed | 2 of 3 (at least a share of 0.5): `component:default/l1`, `component:default/r2` |
