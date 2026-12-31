# TARGET dossier: `component:default/d`

## Target

- **Entity:** `component:default/d`
- **Kind:** Component
- **Declared type:** `service`
- **Declared owner:** `group:default/team-diamond`
- **Declared system:** `system:default/diamond`
- **Domain declared by the system:** not declared
- **Declared lifecycle:** `production`
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `55f786708097b594b4c648f6ed1e845604c9fc6425827020d442be985b24dd81`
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

The target carries no label under these thresholds.

## Impact, upper bound over declared dependencies

What requires the target, directly and through chains of declared dependencies. Every declared dependency is read as required, so each count is an upper bound over declared dependencies: what nobody declared is not in it.

| Impact | Count (upper bound over declared dependencies) | Declared entities |
| --- | ---: | --- |
| Direct dependents | 2 | `component:default/b`, `component:default/c` |
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 3 | `component:default/a`, `component:default/b`, `component:default/c` |
| Declared systems of the transitive dependents | 1 | `system:default/diamond` |
| Declared domains of the transitive dependents | 0 | none |
| Declared owners of the transitive dependents | 1 | `group:default/team-diamond` |

### Transitive dependents by kind and declared attribute, upper bound over declared dependencies

| Counted by | Value | Transitive dependents (upper bound over declared dependencies) |
| --- | --- | ---: |
| kind | Component | 3 |
| declared system | `system:default/diamond` | 3 |
| declared owner | `group:default/team-diamond` | 3 |

## Exposure

What the target itself requires, directly and through chains of declared dependencies.

| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 0 | none |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 0 | none |
| Shared resources among them | 0 | none |

## Surfaces to probe

### Dependency edges

2 declared dependency edges touch the target, on both sides; 2 listed, by edge betweenness and then edge id (at most 10). Each is a declared edge that carries dependency chains: its betweenness counts the shortest chains of declared dependencies that pass over it.

| Declared edge id | Side | Class | Edge betweenness | Before normalization | Labels |
| --- | --- | --- | ---: | ---: | --- |
| `component:default/b technical component:default/d` | requires the target | technical | 0.0267857142857 | 1.5 | - |
| `component:default/c technical component:default/d` | requires the target | technical | 0.0267857142857 | 1.5 | - |

## Investigation questions

Fixed templates, filled with ids and counts of the sections above.

- `component:default/d` has 2 declared direct dependents: `component:default/b` and `component:default/c`. Which of them fail open, serve cached data or treat `component:default/d` as optional?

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
| Owner declared | passed | `group:default/team-diamond` |
| System declared | passed | `system:default/diamond` |
| Every definition of its own or provided APIs parsed | passed | no API definition to parse |
| Direct neighbours that declare a dependency edge themselves | passed | 2 of 2 (at least a share of 0.5): `component:default/b`, `component:default/c` |
