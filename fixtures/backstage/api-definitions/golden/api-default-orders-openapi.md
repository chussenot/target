# TARGET dossier: `api:default/orders-openapi`

## Target

- **Entity:** `api:default/orders-openapi`
- **Kind:** API
- **Declared type:** `openapi`
- **Declared owner:** `group:default/team-apis`
- **Declared system:** not declared
- **Domain declared by the system:** not declared
- **Declared lifecycle:** `production`
- **Entity page:** No app base URL is configured: no link to the entity page.

## Snapshot

- **Snapshot:** `7248d5dda092a1a2715414cdfdc52b4ab306baba39809e48a42aae82042ad817`
- **First ingested:** `2026-01-01T00:00:00.000Z`
- **Catalog read:** `file`
- **Ingested by tool version:** `0.3.1`
- **Catalog seen to change during the ingest:** no

## Analysis configuration

- **Tool version:** 0.3.1
- **Excluded component types:** `library` (0 excluded)
- **Nodes of an excluded type:** 0 (crossed by dependency chains, never a target, in no count)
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
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 0 | none |
| Declared systems of the transitive dependents | 0 | none |
| Declared domains of the transitive dependents | 0 | none |
| Declared owners of the transitive dependents | 0 | none |

## Exposure

What the target itself requires, directly and through chains of declared dependencies.

| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 0 | none |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 0 | none |
| Shared resources among them | 0 | none |

## Surfaces to probe

### API, the target itself: `api:default/orders-openapi`

- **Declared type:** `openapi`
- **Declared providers:** 0
- **Consumers:** 0
- **Definition:** parse status parsed
- **Operations stored in the snapshot:** 4

| Method | Path |
| --- | --- |
| `DELETE` | `/orders/{id}` |
| `GET` | `/orders` |
| `POST` | `/orders` |
| `POST` | `orderShipped` |

Operations are listed in the order of the snapshot and are not ranked. Each has the position of its API: the consumers above are those of the API, and the catalog does not say which operation a consumer uses.

### Dependency edges

No declared dependency edge touches the target.

## Investigation questions

No question: none of the templates has its evidence on this target.

## Unknowns

What the catalog cannot tell about this target.

- Runtime redundancy of the target: the catalog cannot show whether it is replicated in production.
- Whether each declared dependency is hard or soft: the catalog declares that a dependency exists, not what happens without it. Every declared dependency is read as required.
- Which operations each consumer uses: the catalog declares the consumers of an API, not those of its operations.
- Undeclared and implicit infrastructure dependencies, such as DNS, identity, the network or a message bus: what nobody declared is in no list and in no count of this dossier, so the real impact can be larger.
- No dependency relation is declared around the target, so an empty impact may reflect an incomplete descriptor.

## Confidence

- **Catalog completeness:** low (2 of 4 checks failed)

Completeness of the catalog around the target, from four pass or fail checks. It describes what the catalog declares; it does not say how likely a failure is.

| Check | Result | Input |
| --- | --- | --- |
| Owner declared | passed | `group:default/team-apis` |
| System declared | failed | not declared |
| Every definition of its own or provided APIs parsed | passed | 1 of 1 parsed in full |
| Direct neighbours that declare a dependency edge themselves | failed | 0 of 0 (at least a share of 0.5) |
