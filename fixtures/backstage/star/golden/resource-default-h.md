# TARGET dossier: `resource:default/h`

## Target

- **Entity:** `resource:default/h`
- **Kind:** Resource
- **Declared type:** `database`
- **Declared owner:** `group:default/team-star`
- **Declared system:** `system:default/star`
- **Domain declared by the system:** not declared
- **Declared lifecycle:** not declared
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `984097da129f7bcdcfd124827b1412b6e28587b8a29e59a41647514dd4336e1d`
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

1 label. Each label is one rule on the declared graph, with its evidence; there is no combined score.

### Fan-in hub

The direct fan-in ranks in the top p percent of the nodes of the dependency projection and is at least the fan-in floor.

- **Value:** direct fan-in 5, at least the floor of 5
- **Rank:** rank 1 of 10 (top 5 percent: rank 1 or better)
- **Direct dependents:** 5: `component:default/s1`, `component:default/s2`, `component:default/s3`, `component:default/s4`, `component:default/s5`

## Impact, upper bound over declared dependencies

What requires the target, directly and through chains of declared dependencies. Every declared dependency is read as required, so each count is an upper bound over declared dependencies: what nobody declared is not in it.

| Impact | Count (upper bound over declared dependencies) | Declared entities |
| --- | ---: | --- |
| Direct dependents | 5 | `component:default/s1`, `component:default/s2`, `component:default/s3`, `component:default/s4`, `component:default/s5` |
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 5 | `component:default/s1`, `component:default/s2`, `component:default/s3`, `component:default/s4`, `component:default/s5` |
| Declared systems of the transitive dependents | 1 | `system:default/star` |
| Declared domains of the transitive dependents | 0 | none |
| Declared owners of the transitive dependents | 1 | `group:default/team-star` |

### Transitive dependents by kind and declared attribute, upper bound over declared dependencies

| Counted by | Value | Transitive dependents (upper bound over declared dependencies) |
| --- | --- | ---: |
| kind | Component | 5 |
| declared system | `system:default/star` | 5 |
| declared owner | `group:default/team-star` | 5 |

## Exposure

What the target itself requires, directly and through chains of declared dependencies.

| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 0 | none |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 0 | none |
| Shared resources among them | 0 | none |

## Surfaces to probe

### Resource, the target itself: `resource:default/h`

- **Declared type:** `database`
- **Entities that require it directly:** 5

| Requires it directly | Declared system | Declared owner |
| --- | --- | --- |
| `component:default/s1` | `system:default/star` | `group:default/team-star` |
| `component:default/s2` | `system:default/star` | `group:default/team-star` |
| `component:default/s3` | `system:default/star` | `group:default/team-star` |
| `component:default/s4` | `system:default/star` | `group:default/team-star` |
| `component:default/s5` | `system:default/star` | `group:default/team-star` |

### Dependency edges

5 declared dependency edges touch the target, on both sides; 5 listed, by edge betweenness and then edge id (at most 10). Each is a declared edge that carries dependency chains: its betweenness counts the shortest chains of declared dependencies that pass over it.

| Declared edge id | Side | Class | Edge betweenness | Before normalization | Labels |
| --- | --- | --- | ---: | ---: | --- |
| `component:default/s1 infrastructure resource:default/h` | requires the target | infrastructure | 0.0111111111111 | 1 | - |
| `component:default/s2 infrastructure resource:default/h` | requires the target | infrastructure | 0.0111111111111 | 1 | - |
| `component:default/s3 infrastructure resource:default/h` | requires the target | infrastructure | 0.0111111111111 | 1 | - |
| `component:default/s4 infrastructure resource:default/h` | requires the target | infrastructure | 0.0111111111111 | 1 | - |
| `component:default/s5 infrastructure resource:default/h` | requires the target | infrastructure | 0.0111111111111 | 1 | - |

## Investigation questions

Fixed templates, filled with ids and counts of the sections above.

- `resource:default/h` has 5 declared direct dependents: `component:default/s1`, `component:default/s2`, `component:default/s3`, `component:default/s4` and `component:default/s5`. Which of them fail open, serve cached data or treat `resource:default/h` as optional?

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
| Owner declared | passed | `group:default/team-star` |
| System declared | passed | `system:default/star` |
| Every definition of its own or provided APIs parsed | passed | no API definition to parse |
| Direct neighbours that declare a dependency edge themselves | passed | 5 of 5 (at least a share of 0.5): `component:default/s1`, `component:default/s2`, `component:default/s3`, `component:default/s4`, `component:default/s5` |
