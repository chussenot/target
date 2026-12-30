# TARGET dossier: `resource:default/db`

## Target

- **Entity:** `resource:default/db`
- **Kind:** Resource
- **Declared type:** `database`
- **Declared owner:** `group:default/team-data`
- **Declared system:** `system:default/data`
- **Domain declared by the system:** `domain:default/retail`
- **Declared lifecycle:** not declared
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7`
- **First ingested:** `2026-01-01T00:00:00.000Z`
- **Catalog read:** `file`
- **Ingested by tool version:** `0.1.0`
- **Catalog seen to change during the ingest:** no

## Analysis configuration

- **Tool version:** 0.1.0
- **Excluded component types:** `library` (1 excluded)
- **Nodes of an excluded type:** 1 (crossed by dependency chains, never a target, in no count)
- **Label thresholds:** top percent (p) 5, fan-in floor 5, fan-out floor 5, transit floor 5, Potential SPOF floor 5, separated floor (s) 5
- **Platform entities:** none configured
- **Dependency edges listed:** at most 10
- **Neighbour share threshold:** 0.5

## Why

2 labels. Each label is one rule on the declared graph, with its evidence; there is no combined score.

### Potential SPOF

The blast radius, an upper bound over declared dependencies, counts at least the Potential SPOF floor, and the transitive dependents span at least 2 declared systems or at least 2 declared owners.

- **Value:** blast radius 5, upper bound over declared dependencies, at least the Potential SPOF floor of 5
- **Transitive dependents (upper bound over declared dependencies):** 5: `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1`, `component:default/w`
- **Declared systems among them:** 4: `system:default/orders`, `system:default/payments`, `system:default/shipping`, `system:default/storefront`
- **Declared owners among them:** 4: `group:default/team-orders`, `group:default/team-payments`, `group:default/team-shipping`, `group:default/team-web`

### Shared resource

A Resource whose direct dependents span at least 2 declared systems or at least 2 declared owners.

- **Direct dependents:** 4: `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1`
- **Declared systems among them:** 3: `system:default/orders`, `system:default/payments`, `system:default/shipping`
- **Declared owners among them:** 3: `group:default/team-orders`, `group:default/team-payments`, `group:default/team-shipping`

## Impact, upper bound over declared dependencies

What requires the target, directly and through chains of declared dependencies. Every declared dependency is read as required, so each count is an upper bound over declared dependencies: what nobody declared is not in it.

| Impact | Count (upper bound over declared dependencies) | Declared entities |
| --- | ---: | --- |
| Direct dependents | 4 | `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1` |
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 5 | `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1`, `component:default/w` |
| Declared systems of the transitive dependents | 4 | `system:default/orders`, `system:default/payments`, `system:default/shipping`, `system:default/storefront` |
| Declared domains of the transitive dependents | 1 | `domain:default/retail` |
| Declared owners of the transitive dependents | 4 | `group:default/team-orders`, `group:default/team-payments`, `group:default/team-shipping`, `group:default/team-web` |

### Transitive dependents by kind and declared attribute, upper bound over declared dependencies

| Counted by | Value | Transitive dependents (upper bound over declared dependencies) |
| --- | --- | ---: |
| kind | Component | 5 |
| declared system | `system:default/orders` | 2 |
| declared system | `system:default/payments` | 1 |
| declared system | `system:default/shipping` | 1 |
| declared system | `system:default/storefront` | 1 |
| declared domain | `domain:default/retail` | 5 |
| declared owner | `group:default/team-orders` | 2 |
| declared owner | `group:default/team-payments` | 1 |
| declared owner | `group:default/team-shipping` | 1 |
| declared owner | `group:default/team-web` | 1 |

## Exposure

What the target itself requires, directly and through chains of declared dependencies.

| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 0 | none |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 0 | none |
| Shared resources among them | 0 | none |

## Surfaces to probe

### Resource, the target itself: `resource:default/db`

- **Declared type:** `database`
- **Label:** Shared resource
- **Entities that require it directly:** 4

| Requires it directly | Declared system | Declared owner |
| --- | --- | --- |
| `component:default/o1` | `system:default/orders` | `group:default/team-orders` |
| `component:default/o2` | `system:default/orders` | `group:default/team-orders` |
| `component:default/p1` | `system:default/payments` | `group:default/team-payments` |
| `component:default/s1` | `system:default/shipping` | `group:default/team-shipping` |

### Dependency edges

4 declared dependency edges touch the target, on both sides; 4 listed, by edge betweenness and then edge id (at most 10). Each is a declared edge that carries dependency chains: its betweenness counts the shortest chains of declared dependencies that pass over it.

| Declared edge id | Side | Class | Edge betweenness | Before normalization | Labels |
| --- | --- | --- | ---: | ---: | --- |
| `component:default/o1 infrastructure resource:default/db` | requires the target | infrastructure | 0.0138888888889 | 1.25 | - |
| `component:default/o2 infrastructure resource:default/db` | requires the target | infrastructure | 0.0138888888889 | 1.25 | - |
| `component:default/p1 infrastructure resource:default/db` | requires the target | infrastructure | 0.0138888888889 | 1.25 | - |
| `component:default/s1 infrastructure resource:default/db` | requires the target | infrastructure | 0.0138888888889 | 1.25 | - |

## Investigation questions

Fixed templates, filled with ids and counts of the sections above.

- `resource:default/db` is required by components of 3 teams across 3 systems. What happens to each when it is slow rather than down?
- `resource:default/db` has 4 declared direct dependents: `component:default/o1`, `component:default/o2`, `component:default/p1` and `component:default/s1`. Which of them fail open, serve cached data or treat `resource:default/db` as optional?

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
| Owner declared | passed | `group:default/team-data` |
| System declared | passed | `system:default/data` |
| Every definition of its own or provided APIs parsed | passed | no API definition to parse |
| Direct neighbours that declare a dependency edge themselves | passed | 4 of 4 (at least a share of 0.5): `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1` |
