# TARGET dossier: `component:default/svc`

## Target

- **Entity:** `component:default/svc`
- **Kind:** Component
- **Declared type:** `service`
- **Declared owner:** `group:default/team-alpha`
- **Declared system:** `system:default/alpha`
- **Domain declared by the system:** not declared
- **Declared lifecycle:** `production`
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `0b10fd8c72b6f4ee1db258c60699d148875a5d110f4cfc13186d8b87158dd3d1`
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
| Direct dependents | 1 | `api:default/own-api` |
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 3 | `api:default/own-api`, `component:default/c1`, `component:default/c2` |
| Declared systems of the transitive dependents | 2 | `system:default/alpha`, `system:default/beta` |
| Declared domains of the transitive dependents | 0 | none |
| Declared owners of the transitive dependents | 2 | `group:default/team-alpha`, `group:default/team-beta` |

### Transitive dependents by kind and declared attribute, upper bound over declared dependencies

| Counted by | Value | Transitive dependents (upper bound over declared dependencies) |
| --- | --- | ---: |
| kind | API | 1 |
| kind | Component | 2 |
| declared system | `system:default/alpha` | 2 |
| declared system | `system:default/beta` | 1 |
| declared owner | `group:default/team-alpha` | 2 |
| declared owner | `group:default/team-beta` | 1 |

## Exposure

What the target itself requires, directly and through chains of declared dependencies.

| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 0 | none |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 0 | none |
| Shared resources among them | 0 | none |

## Surfaces to probe

### API provided by the target: `api:default/own-api`

- **Declared type:** `openapi`
- **Declared providers:** 1: `component:default/svc`
- **Consumers:** 2: `component:default/c1`, `component:default/c2`
- **Definition:** parse status parsed
- **Operations stored in the snapshot:** 1

| Method | Path |
| --- | --- |
| `GET` | `/items` |

Operations are listed in the order of the snapshot and are not ranked. Each has the position of its API: the consumers above are those of the API, and the catalog does not say which operation a consumer uses.

### Dependency edges

1 declared dependency edge touches the target, on both sides; 1 listed, by edge betweenness and then edge id (at most 10). Each is a declared edge that carries dependency chains: its betweenness counts the shortest chains of declared dependencies that pass over it.

| Declared edge id | Side | Class | Edge betweenness | Before normalization | Labels |
| --- | --- | --- | ---: | ---: | --- |
| `api:default/own-api api-provision component:default/svc` | requires the target | api-provision | 0.0192307692308 | 3 | - |

## Investigation questions

Fixed templates, filled with ids and counts of the sections above.

- If `api:default/own-api` is unavailable, do its 2 consumers fail, degrade or serve stale data? Start with consumers outside `alpha`: `component:default/c2`.
- `component:default/svc` has 2 declared dependents, directly or as consumers of an API it provides: `component:default/c1` and `component:default/c2`. Which of them fail open, serve cached data or treat `component:default/svc` as optional?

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
| Owner declared | passed | `group:default/team-alpha` |
| System declared | passed | `system:default/alpha` |
| Every definition of its own or provided APIs parsed | passed | 1 of 1 parsed in full |
| Direct neighbours that declare a dependency edge themselves | passed | 2 of 2 (at least a share of 0.5): `component:default/c1`, `component:default/c2` |
