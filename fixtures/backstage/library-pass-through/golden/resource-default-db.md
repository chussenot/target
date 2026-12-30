# TARGET dossier: `resource:default/db`

## Target

- **Entity:** `resource:default/db`
- **Kind:** Resource
- **Declared type:** `database`
- **Declared owner:** `group:default/team-library-pass-through`
- **Declared system:** `system:default/library-pass-through`
- **Domain declared by the system:** not declared
- **Declared lifecycle:** not declared
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `7fa81ca54fc7a13319081157f038c290f5ff5802a4adfa5ffc014b693762bb1e`
- **First ingested:** `2026-01-01T00:00:00.000Z`
- **Catalog read:** `file`
- **Ingested by tool version:** `0.2.0`
- **Catalog seen to change during the ingest:** no

## Analysis configuration

- **Tool version:** 0.2.0
- **Excluded component types:** `library` (3 excluded)
- **Nodes of an excluded type:** 3 (crossed by dependency chains, never a target, in no count)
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
| Direct dependents | 0 | none |
| Dependents reached through an excluded type | 2 | `api:default/mixed-api`, `component:default/svc` |
| Transitive dependents (blast radius) | 2 | `api:default/mixed-api`, `component:default/svc` |
| Declared systems of the transitive dependents | 1 | `system:default/library-pass-through` |
| Declared domains of the transitive dependents | 0 | none |
| Declared owners of the transitive dependents | 1 | `group:default/team-library-pass-through` |

### Transitive dependents by kind and declared attribute, upper bound over declared dependencies

| Counted by | Value | Transitive dependents (upper bound over declared dependencies) |
| --- | --- | ---: |
| kind | API | 1 |
| kind | Component | 1 |
| declared system | `system:default/library-pass-through` | 2 |
| declared owner | `group:default/team-library-pass-through` | 2 |

Excluded types crossed: the chains of declared dependencies that reach the target pass through these nodes of an excluded type, which are in no count: `component:default/lib`.

The result passes through the multi-provider API `api:default/mixed-api`, whose declared providers are `component:default/lib`, `component:default/svc`. Each declared provider is read as required. The catalog does not say whether one of them suffices: the meaning of this part of the result is ambiguous.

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
- **Entities that require it directly:** 0

### Dependency edges

1 declared dependency edge touches the target, on both sides; 1 listed, by edge betweenness and then edge id (at most 10). Each is a declared edge that carries dependency chains: its betweenness counts the shortest chains of declared dependencies that pass over it.

| Declared edge id | Side | Class | Edge betweenness | Before normalization | Labels |
| --- | --- | --- | ---: | ---: | --- |
| `component:default/lib infrastructure resource:default/db` | requires the target (source of an excluded type) | infrastructure | 0.0277777777778 | 2 | - |

## Investigation questions

No question: none of the templates has its evidence on this target.

## Unknowns

What the catalog cannot tell about this target.

- Runtime redundancy of the target: the catalog cannot show whether it is replicated in production.
- Whether each declared dependency is hard or soft: the catalog declares that a dependency exists, not what happens without it. Every declared dependency is read as required.
- Which operations each consumer uses: the catalog declares the consumers of an API, not those of its operations.
- Undeclared and implicit infrastructure dependencies, such as DNS, identity, the network or a message bus: what nobody declared is in no list and in no count of this dossier, so the real impact can be larger.
- `api:default/mixed-api` declares the providers `component:default/lib` and `component:default/svc`. The catalog does not say whether either one suffices: each declared provider is read as required, and the impact that passes through this API is ambiguous.

## Confidence

- **Catalog completeness:** medium (1 of 4 checks failed)

Completeness of the catalog around the target, from four pass or fail checks. It describes what the catalog declares; it does not say how likely a failure is.

| Check | Result | Input |
| --- | --- | --- |
| Owner declared | passed | `group:default/team-library-pass-through` |
| System declared | passed | `system:default/library-pass-through` |
| Every definition of its own or provided APIs parsed | passed | no API definition to parse |
| Direct neighbours that declare a dependency edge themselves | failed | 0 of 0 (at least a share of 0.5) |
