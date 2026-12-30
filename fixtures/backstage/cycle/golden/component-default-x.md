# TARGET dossier: `component:default/x`

## Target

- **Entity:** `component:default/x`
- **Kind:** Component
- **Declared type:** `service`
- **Declared owner:** `group:default/team-cycle`
- **Declared system:** `system:default/cycle`
- **Domain declared by the system:** not declared
- **Declared lifecycle:** `production`
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `8cc8b537d5d93e1d6f54ee3d837199f8053fca4fbe23be4d7817905d3e30c028`
- **First ingested:** `2026-01-01T00:00:00.000Z`
- **Catalog read:** `file`
- **Ingested by tool version:** `0.2.0`
- **Catalog seen to change during the ingest:** no

## Analysis configuration

- **Tool version:** 0.2.0
- **Excluded component types:** `library` (1 excluded)
- **Nodes of an excluded type:** 1 (crossed by dependency chains, never a target, in no count)
- **Label thresholds:** top percent (p) 5, fan-in floor 5, fan-out floor 5, transit floor 5, Potential SPOF floor 5, separated floor (s) 5
- **Platform entities:** none configured
- **Dependency edges listed:** at most 10
- **Neighbour share threshold:** 0.5

## Why

1 label. Each label is one rule on the declared graph, with its evidence; there is no combined score.

### Cycle member

A member of a reported cycle: a group of more than one node that require each other through declared dependencies. One component with APIs it provides is not reported.

- **Cycle:** declared dependencies form a cycle of 3 nodes, `cycle:component:default/x`
- **Members:** 3: `component:default/x`, `component:default/y`, `component:default/z`

## Impact, upper bound over declared dependencies

What requires the target, directly and through chains of declared dependencies. Every declared dependency is read as required, so each count is an upper bound over declared dependencies: what nobody declared is not in it.

| Impact | Count (upper bound over declared dependencies) | Declared entities |
| --- | ---: | --- |
| Direct dependents | 2 | `component:default/in`, `component:default/z` |
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 3 | `component:default/in`, `component:default/y`, `component:default/z` |
| Declared systems of the transitive dependents | 1 | `system:default/cycle` |
| Declared domains of the transitive dependents | 0 | none |
| Declared owners of the transitive dependents | 1 | `group:default/team-cycle` |

### Transitive dependents by kind and declared attribute, upper bound over declared dependencies

| Counted by | Value | Transitive dependents (upper bound over declared dependencies) |
| --- | --- | ---: |
| kind | Component | 3 |
| declared system | `system:default/cycle` | 3 |
| declared owner | `group:default/team-cycle` | 3 |

## Exposure

What the target itself requires, directly and through chains of declared dependencies.

| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 1 | `component:default/y` |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 3 | `component:default/out`, `component:default/y`, `component:default/z` |
| Shared resources among them | 0 | none |

## Surfaces to probe

### Dependency edges

3 declared dependency edges touch the target, on both sides; 3 listed, by edge betweenness and then edge id (at most 10). Each is a declared edge that carries dependency chains: its betweenness counts the shortest chains of declared dependencies that pass over it.

| Declared edge id | Side | Class | Edge betweenness | Before normalization | Labels |
| --- | --- | --- | ---: | ---: | --- |
| `component:default/x technical component:default/y` | required by the target | technical | 0.0972222222222 | 7 | Transit point |
| `component:default/in technical component:default/x` | requires the target | technical | 0.0555555555556 | 4 | - |
| `component:default/z technical component:default/x` | requires the target | technical | 0.0416666666667 | 3 | - |

- `component:default/x` requires `component:default/y`, Transit point: transit of declared dependency chains: edge betweenness 0.0972222222222 (7 before normalization, at least the transit floor of 5), rank 1 of 7 (top 5 percent: rank 1 or better)

## Investigation questions

Fixed templates, filled with ids and counts of the sections above.

- `component:default/x`, `component:default/y` and `component:default/z` require each other. Can any of them start alone?
- `component:default/x` has 2 declared direct dependents: `component:default/in` and `component:default/z`. Which of them fail open, serve cached data or treat `component:default/x` as optional?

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
| Owner declared | passed | `group:default/team-cycle` |
| System declared | passed | `system:default/cycle` |
| Every definition of its own or provided APIs parsed | passed | no API definition to parse |
| Direct neighbours that declare a dependency edge themselves | passed | 3 of 3 (at least a share of 0.5): `component:default/in`, `component:default/y`, `component:default/z` |
