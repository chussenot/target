# TARGET dossier: `component:default/c`

## Target

- **Entity:** `component:default/c`
- **Kind:** Component
- **Declared type:** `service`
- **Declared owner:** `group:default/team-linear-chain`
- **Declared system:** `system:default/linear-chain`
- **Domain declared by the system:** not declared
- **Declared lifecycle:** `production`
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `ed5eeb270d123fdbbe939dbd0c4378097d717aac2d9d4701c6837718c7260797`
- **First ingested:** `2026-01-01T00:00:00.000Z`
- **Catalog read:** `file`
- **Ingested by tool version:** `0.3.1`
- **Catalog seen to change during the ingest:** no

## Analysis configuration

- **Tool version:** 0.3.1
- **Excluded component types:** `library` (1 excluded)
- **Nodes of an excluded type:** 1 (crossed by dependency chains, never a target, in no count)
- **Label thresholds:** top percent (p) 5, fan-in floor 5, fan-out floor 5, transit floor 5, Potential SPOF floor 5, separated floor (s) 5
- **Platform entities:** none configured
- **Dependency edges listed:** at most 10
- **Neighbour share threshold:** 0.5

## Why

The target carries no label under these thresholds.

## Impact, upper bound over declared dependencies

What requires the target, directly and through chains of declared dependencies. Every declared dependency is read as required, so each count is an upper bound over declared dependencies: what nobody declared is not in it.

| Impact | Count (upper bound over declared dependencies) | Declared entities |
| --- | ---: | --- |
| Direct dependents | 1 | `component:default/b` |
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 2 | `component:default/a`, `component:default/b` |
| Declared systems of the transitive dependents | 1 | `system:default/linear-chain` |
| Declared domains of the transitive dependents | 0 | none |
| Declared owners of the transitive dependents | 1 | `group:default/team-linear-chain` |

### Transitive dependents by kind and declared attribute, upper bound over declared dependencies

| Counted by | Value | Transitive dependents (upper bound over declared dependencies) |
| --- | --- | ---: |
| kind | Component | 2 |
| declared system | `system:default/linear-chain` | 2 |
| declared owner | `group:default/team-linear-chain` | 2 |

## Exposure

What the target itself requires, directly and through chains of declared dependencies.

| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 1 | `component:default/d` |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 1 | `component:default/d` |
| Shared resources among them | 0 | none |

## Surfaces to probe

### Dependency edges

2 declared dependency edges touch the target, on both sides; 2 listed, by edge betweenness and then edge id (at most 10). Each is a declared edge that carries dependency chains: its betweenness counts the shortest chains of declared dependencies that pass over it.

| Declared edge id | Side | Class | Edge betweenness | Before normalization | Labels |
| --- | --- | --- | ---: | ---: | --- |
| `component:default/b technical component:default/c` | requires the target | technical | 0.0714285714286 | 4 | - |
| `component:default/c technical component:default/d` | required by the target | technical | 0.0535714285714 | 3 | - |

## Investigation questions

Fixed templates, filled with ids and counts of the sections above.

- `component:default/c` has 1 declared direct dependent: `component:default/b`. Does it fail open, serve cached data or treat `component:default/c` as optional?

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
| Owner declared | passed | `group:default/team-linear-chain` |
| System declared | passed | `system:default/linear-chain` |
| Every definition of its own or provided APIs parsed | passed | no API definition to parse |
| Direct neighbours that declare a dependency edge themselves | passed | 1 of 2 (at least a share of 0.5): `component:default/b` |
