---
title: Fixtures
description: The format of a fixture (entity YAML plus expected.json), the rules the fixture check enforces, the ten shape fixtures, the island each of them carries, the relation edge cases, and the API definitions.
status: active
updated: 2026-12-29
---

# Fixtures

Small catalogs with known properties (brief §11). The shapes, the island and the default system
and owner are defined by the conventions block of spec `graph-analytics`
(`openspec/changes/target-mvp/specs/graph-analytics/spec.md`): that block is the authority, and
this page only describes how the files hold it.

`mise run fixtures` checks every directory here. The same test (`crates/target-cli/tests/fixtures.rs`)
runs in `mise run check`.

## Layout

```text
fixtures/<name>/entities.yaml   the catalog entities, one YAML document each
fixtures/<name>/expected.json   what is known about them, written by hand
```

## `entities.yaml`

Each document is one entity as `GET /api/catalog/entities/by-query` returns it
([catalog API study](../docs/studies/catalog-api.md)): `apiVersion`, `kind`, `metadata`, `spec`
and `relations`. A file is what the catalog holds after processing, not a `catalog-info.yaml`.

Both `spec` and `relations` are present, because the catalog returns both and each says
something the other does not:

- `relations` is the list `[{type, targetRef}]` the catalog derives. Each declaration gives the
  forward relation on the declaring entity and the inverse on the target. A target that does not
  exist gives only the forward relation: that is a dangling target. `targetRef` is
  `kind:namespace/name` in lower case. The list is sorted by type, then target, without duplicates.
- `spec` is the declaration as its author wrote it (`owner`, `system`, `domain`, `dependsOn`,
  `providesApis`, `consumesApis`). A relation does not say which side declared it
  ([relation semantics study](../docs/studies/relation-semantics.md)); only `spec` does.

In the shape fixtures the two always agree: `relations` is exactly what the catalog derives from
the `spec` fields of the fixture, and the check fails otherwise.

Choices the specs leave open, the same in every shape fixture:

- `metadata` holds `name` and `namespace: default` only. The volatile fields (`uid`, `etag`,
  annotations) are left out. Outside the shape fixtures an entity may also carry a `title`.
- `spec.owner` is written as a full ref (`group:default/team-star`); `spec.system` and
  `spec.domain` as a bare name (`star`), as catalogs commonly do; `providesApis` and
  `consumesApis` as a bare API name; `dependsOn` as `kind:default/name`. One entry differs on
  purpose: in `linear-chain`, `a` declares `component:b`, without a namespace.
- A shape System declares the owner of its members. The Domain `retail` is owned by `team-data`.
  Groups have `type: team`, no parent and no member.
- Components and APIs have `lifecycle: production`. Resources have the type `database`, APIs the
  type `openapi` with a one-operation OpenAPI 3 definition inline in `spec.definition`.
- Only the Systems and Groups that an entity names exist. `shared-database` and `bridge`
  therefore have no System named after the fixture.

## `expected.json`

```json
{
  "fixture": "<name>",
  "catalog": {
    "entityCount": 12,
    "entityCountByKind": {"API": 1, "Component": 8, "Group": 2, "System": 1},
    "entityRefs": ["api:default/extra-api", "..."],
    "relationCount": 31,
    "relations": [{"source": "component:default/a", "type": "dependsOn", "target": "component:default/b"}],
    "danglingTargets": ["component:default/extra-missing"]
  }
}
```

`catalog` holds what can be read without normalizing: the entities by kind, every entity ref, every
declared relation as source (the entity that carries it), type and target, and the targets that are
not entities. Lists are sorted. A pair counts twice, once on each side.

The hand-computed analysis expectations (metrics, labels, cycles, islands, cut points) are not
here yet. Task 2.1 adds them under a second top-level key, `analysis`, beside `catalog`. The check
accepts that key and rejects any other.

## What the check enforces

For every fixture directory:

- `entities.yaml` and `expected.json` parse, with no unknown field;
- the entities agree with every field of `catalog`;
- entity refs are unique, in the namespace `default`;
- the source of every relation of `expected.json` is the entity that carries it;
- every `targetRef` is a full lower-case ref, and relations are sorted without duplicates;
- every relation has its inverse on the target, unless the target is a dangling target.

For the ten shape fixtures also:

- `relations` is what the catalog derives from `spec`;
- the Components, APIs and Resources, their type, system and owner, and their declared dependency
  relations are those of the spec, from a table written by hand in the test;
- the island is present, as the spec defines it, and identical in every fixture;
- no relation joins an island entity and a shape entity;
- `danglingTargets` is exactly `component:default/extra-missing`.

## The island

Every shape fixture carries the same six entities, which exercise the model (brief §11):

| Entity | What it exercises |
|---|---|
| Component `extra-lib`, type `library`, no relation | the excluded type |
| Component `extra-svc`, type `service`, `dependsOn` `component:default/extra-missing`, owned by `team-extra` | the dangling relation, and ownership that creates no path |
| Group `team-extra` | the owner of `extra-svc` |
| API `extra-api` | an API with two providers |
| Components `extra-p1`, `extra-p2`, type `service`, each `providesApis: [extra-api]` | the pair `providesApi` and `apiProvidedBy`, carried on both sides |

No island entity declares a system, and only `extra-svc` declares an owner. The island adds 7
relations to each fixture.

## The shape fixtures

Dependency relations only; `u → v` means u requires v. Counts include the island.

| Fixture | Shape | Entities | Relations |
|---|---|---|---|
| `linear-chain` | `a → b → c → d` | 12 | 31 |
| `star` | Resource `h`; `s1` to `s5` each `→ h` | 14 | 43 |
| `diamond` | `a → b`, `a → c`, `b → d`, `c → d` | 12 | 33 |
| `shared-database` | Resource `db`; `o1`, `o2`, `p1`, `s1` each `→ db`; `w →` those four; five systems in Domain `retail` | 23 | 69 |
| `bridge` | two rings of six, systems `left` and `right`, joined only by `l1 → r1` | 21 | 85 |
| `cycle` | `x → y → z → x`, `in → x`, `z → out` | 13 | 39 |
| `disconnected` | `a1 → a2 → a3`, `b1 → b2`, `solo` | 14 | 39 |
| `multi-path` | `s → t`, `s → m → t`, `s → p → q → t` | 13 | 41 |
| `library-pass-through` | `svc → lib → db`, `app → cache`, `app → lib2 → cache`, API `mixed-api` provided by `svc` and `lib` | 15 | 51 |
| `self-consumption` | `own-api`, `dep-api` and `pair-api` with providers that also require them | 21 | 67 |

## `relation-edge-cases`

Not a shape fixture: no island, and `relations` holds two relations that no `spec` field
declares. One entity or relation per rule of spec `canonical-graph-model` that the shapes do
not exercise; the other specs name the same entities.

| Entity | What it exercises |
|---|---|
| Component `Orders-API`, written `Orders-API` by `checkout` and `orders-api` by `events-db` | one node for refs that differ only in case, the name in its original case |
| Component `checkout`, `dependsOn` and `consumesApis` toward API `payments-api` | two classes between the same pair; `dependsOn` to an API |
| API `payments-api` | an API with a consumer and no provider |
| Component `needs-team`, `dependsOn` Group `team-edge` | `dependsOn` to a Group |
| Component `orders-worker`, `subcomponentOf` `Orders-API` | containment between two components |
| Component `wrong-consumer`, `consumesApis` Component `orders-worker` | `consumesApi` toward a Component |
| Component `wrong-provider`, `providesApis` Resource `events-db` | `providesApi` toward a Resource |
| Component `watcher`, relations `observes` to `checkout` and `dependsOn` to `events-db`, neither in a `spec` | a custom relation type; a relation with no matching declaration |
| Component `legacy-job`, `dependsOn` Location `legacy-host` and `resource:default/missing-db` | an existing entity of a kind that is not ingested; the dangling target |
| Component `loop`, `dependsOn` itself, no owner, no system | the self-relation; an entity with no owner |
| Component `solo-owned`, owned by User `alice`, no system | a User taken as an owner; an owner without a system |
| User `alice`, `memberOf` `team-edge` | an organisation relation |
| Component `ui-kit`, type `web-library`, title with Markdown link and table syntax | a type close to an excluded one; markup in a title |
| Resource `events-db`, `dependencyOf` `orders-api` | a declaration on the target side |

17 entities, 64 relations.

## `api-definitions`

Not a shape fixture: no island, one Group, and fifteen APIs that have neither provider nor
consumer. One API per parse status and per definition format of spec `canonical-graph-model`,
and the hostile definitions that fit in an entity file. A definition is the text of
`spec.definition`; it is never stored, and the checks of `crates/target-core/tests/api_definitions.rs`
hold each API to the row below.

| API | `spec.type` | Definition | Status | Operations |
|---|---|---|---|---|
| `orders-openapi` | `openapi` | OpenAPI 3.1 YAML with `paths` and `webhooks`, a server host and an example credential | `parsed` | 4 |
| `billing-swagger` | `openapi` | Swagger 2 JSON with a host | `parsed` | 3 |
| `events-asyncapi2` | `asyncapi` | AsyncAPI 2.6, `publish` on one channel and `subscribe` on another | `parsed` | 2 |
| `events-asyncapi3` | `asyncapi` | AsyncAPI 3.0, one `receive` and one `send` operation | `parsed` | 2 |
| `inventory-grpc` | `grpc` | proto3, two services in package `shop.inventory.v1` | `parsed` | 3 |
| `catalog-graphql` | `graphql` | a schema that names its query root, with a type extension | `parsed` | 5 |
| `merge-keys` | `openapi` | OpenAPI YAML whose path items come from `<<:` merge keys | `parsed` | 5 |
| `partial-ref` | `openapi` | OpenAPI YAML with one `$ref` path item | `partial` | 2 |
| `no-operations` | `openapi` | OpenAPI YAML with empty `paths` | `no-operations` | 0 |
| `unresolved-text` | `openapi` | a `$text` object with a URL, not text | `unresolved-placeholder` | 0 |
| `unsupported-editions` | `grpc` | a protobuf editions file | `unsupported-format` | 0 |
| `invalid-duplicate-key` | `openapi` | YAML that declares one path twice | `invalid` | 0 |
| `limit-alias-bomb` | `openapi` | a YAML alias bomb of 566 bytes, 9^10 nodes when expanded | `limit-exceeded` | 0 |
| `limit-deep-nesting` | `openapi` | YAML nested 70 levels deep | `limit-exceeded` | 0 |
| `missing-empty` | `openapi` | the empty string | `missing` | 0 |

The host names under `internal.corp.invalid` and the string `fixture-credential-0001` occur only
inside definitions: the check that no definition text reaches a snapshot searches for them.

What this fixture cannot hold, and where it is tested instead (`crates/target-core/src/apidef/tests.rs`):

- **A definition that is not valid UTF-8.** An entity file is UTF-8 text, and so is the JSON the
  catalog API returns: a definition read from either is always valid UTF-8. The case exists only
  for definition bytes read on their own, and is tested on `apidef::record_bytes`.
- **A definition beyond a size limit** (16 MiB of JSON or YAML, 6 MiB of protobuf, 4 MiB of
  GraphQL) and **one with more than 10,000 operations**: generated in the tests.
- An absent definition, a bare URL or path, and the corners of each format.

16 entities, 30 relations.

`generated-large` arrives with a later task.
