---
title: Fixtures
description: The format of a fixture (entity YAML plus expected.json), the analysis expectations of the shape fixtures with the readings behind them and their test oracle, the rules the fixture check enforces, the fourteen shape fixtures, the island each of them carries, the relation edge cases, the API definitions, the anonymised real catalog, and how generated-large and generated-dense are generated.
status: active
updated: 2026-12-30
---

# Fixtures

Small catalogs with known properties (brief §11). The shapes, the island and the default system
and owner are defined by the conventions block of spec `graph-analytics`
(`openspec/specs/graph-analytics/spec.md`): that block is the authority, and
this page only describes how the files hold it. Three more shapes, `workload-hints`,
`workload-hints-changed` and `proposal-rows`, are defined by the
[design of the change `experiment-proposals`](../openspec/changes/experiment-proposals/design.md).

`mise run fixtures` checks every directory here, then runs the test oracle of the analysis
expectations (`scripts/oracle.py`). The test (`crates/target-cli/tests/fixtures.rs`) also
runs in `mise run check`; the oracle does not.

## Layout

```text
fixtures/backstage/<name>/entities.yaml   the catalog entities, one YAML document each
fixtures/backstage/<name>/expected.json   what is known about them: `catalog` written by hand, `analysis` as below
fixtures/backstage/<name>/golden/         the golden dossiers of one named target, as JSON and as Markdown
scripts/oracle.py                         the test oracle of `analysis`
```

One directory of `fixtures/` to a data source: `backstage/` is the only one today, and every
directory in it is a fixture. Beside it, [`proposals/`](proposals/README.md) holds experiment
proposal files, [`litmus/`](litmus/README.md) exported results of a run, and
[`directories/`](directories/README.md) whole proposals directories. They are not catalogs: this page and
`mise run fixtures` do not cover them.

## Golden dossiers

`golden/<kind>-<namespace>-<name>.json` and `.md` are the bytes `target dossier <ref>` prints in
the `json` and `md` formats, with the default configuration, for a snapshot of the fixture
ingested at `2026-01-01T00:00:00.000Z`. The test `golden_files` of
`crates/target-cli/tests/dossier.rs` lists the targets and compares bytes; it never writes a
golden file by itself. After a change of the dossier that is meant, write them again and read
the diff, which is what a reader of a dossier will see change
([Add a fixture](../docs/how-to/add-a-fixture.md#golden-dossiers)):

```sh
TARGET_UPDATE_GOLDEN=1 mise x -- cargo test --locked -p target-cli --test dossier golden_files
```

A golden file holds the tool version: a version bump rewrites all of them. The Markdown files
are exempt from the front matter gate (`scripts/check-docs.sh`), since they are compared byte
for byte.

## `entities.yaml`

Each document is one entity as `GET /api/catalog/entities/by-query` returns it
([catalog API study](../docs/explanation/studies/catalog-api.md)): `apiVersion`, `kind`, `metadata`, `spec`
and `relations`. A file is what the catalog holds after processing, not a `catalog-info.yaml`.

Both `spec` and `relations` are present, because the catalog returns both and each says
something the other does not:

- `relations` is the list `[{type, targetRef}]` the catalog derives. Each declaration gives the
  forward relation on the declaring entity and the inverse on the target. A target that does not
  exist gives only the forward relation: that is a dangling target. `targetRef` is
  `kind:namespace/name` in lower case. The list is sorted by type, then target, without duplicates.
- `spec` is the declaration as its author wrote it (`owner`, `system`, `domain`, `dependsOn`,
  `providesApis`, `consumesApis`). A relation does not say which side declared it
  ([relation semantics study](../docs/explanation/studies/relation-semantics.md)); only `spec` does.

In the shape fixtures the two always agree: `relations` is exactly what the catalog derives from
the `spec` fields of the fixture, and the check fails otherwise.

Choices the specs leave open, the same in every shape fixture:

- `metadata` holds `name` and `namespace: default` only. The volatile fields (`uid`, `etag`,
  annotations) are left out. Outside the shape fixtures an entity may also carry a `title`.
  [`workload-hints`, `workload-hints-changed` and `proposal-rows`](#the-fixtures-of-the-experiment-proposals)
  alone carry `annotations`: those of Backstage for Kubernetes, and no other.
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

The fourteen shape fixtures hold a second top-level key, `analysis`, described below. The check rejects
any other key.

## `analysis`

What the analysis of spec `graph-analytics` must give on the fixture under the default
configuration. No analysis code wrote these values: they come from the definitions of the spec,
and beads 2.2 to 2.8 are tested against them. Ids are node ids (`kind:default/name`) and edge ids
(`source class target`). Every list is sorted.

```json
{
  "thresholds": {"excludedTypes": ["library"], "topPercent": 5, "fanInFloor": 5, "fanOutFloor": 5,
                 "transitFloor": 5, "potentialSpofFloor": 5, "separatedFloor": 5},
  "n": 10,
  "masked": ["component:default/extra-lib"],
  "rankPopulations": {"nodes": {"size": 10, "topRank": 1}, "edges": {"size": 7, "topRank": 1}},
  "d": {"edges": ["<edge id>"], "leftOut": ["<edge id>"]},
  "dSimple": [{"source": "..", "target": "..", "edgeIds": [".."],
               "betweenness": {"num": 1, "den": 1, "rank": 1}, "labels": []}],
  "nodes": {"<node id>": {
    "kind": "Resource",
    "fanIn": {"direct": {"count": 5, "ids": [".."]}, "viaExcluded": {"count": 0, "ids": []}, "rank": 1},
    "fanOut": {"direct": {"count": 0, "ids": []}, "viaExcluded": {"count": 0, "ids": []}, "rank": 7},
    "blastRadius": {"count": 5, "ids": [".."], "throughMultiProviderApi": [],
                    "byKind": {}, "bySystem": {}, "byDomain": {}, "byOwner": {}},
    "exposure": {"count": 0, "ids": [], "byKind": {}, "bySystem": {}, "byDomain": {}, "byOwner": {}},
    "depth": {"above": 1, "below": 0},
    "betweenness": {"num": 0, "den": 1, "rank": 1},
    "sharing": {"direct": {"systems": {"count": 1, "ids": [".."]}, "domains": {}, "owners": {}},
                "transitive": {"systems": {}, "domains": {}, "owners": {}}},
    "consumers": {"count": 0, "ids": []},
    "labels": [{"id": "fan-in-hub", "value": 5, "floor": 5, "rank": 1, "population": 10, "ids": [".."]}]
  }},
  "cycles": [{"members": [".."], "throughMultiProviderApi": false}],
  "notReportedAsCycle": [[".."]],
  "islands": [{"size": 6, "members": [".."]}],
  "articulationPoints": [{"id": "..", "pieces": [1, 1], "separated": 1, "masked": false}],
  "bridges": [{"nodes": ["..", ".."], "pieces": [1, 2], "separated": 1, "edgeIds": [".."], "masked": false}]
}
```

| Key | Holds |
|---|---|
| `thresholds` | the default configuration the labels were derived under |
| `n` | the number of unmasked nodes of D, island included: the normalization population of betweenness |
| `masked` | the nodes of an excluded type; they are in D, in U and in no count |
| `rankPopulations` | the size of the node and of the edge rank population, and `topRank`, the last rank inside the top `p` percent: `max(1, ceil(p × size / 100))` |
| `d.edges`, `d.leftOut` | the edges of D, parallel classes kept, and the edges of a sole provider to its own API, which D leaves out |
| `dSimple` | one entry per `(source, target)` pair, with the class edges it merges, its edge betweenness and its labels |
| `nodes` | every unmasked node of D |
| `cycles`, `notReportedAsCycle` | the strongly connected components of more than one node: those reported, and those ADR 0014 keeps out |
| `islands` | the connected components of U, by size descending then smallest member id |
| `articulationPoints`, `bridges` | those of U, with the piece sizes in ascending order and `separated` |

A betweenness value is exact and **before normalization**: `{"num": 3, "den": 2}` is the `1.5` of
`1.5/(n(n-1))`. The analysis divides a node value by `(n-1)(n-2)` and an edge value by `n(n-1)`,
then rounds to 12 significant digits. `rank` is 1 plus the number of population members with a
strictly greater value. `consumers` is present on APIs only, `throughMultiProviderApi` on blast
radii only. A label holds its identifier and the evidence its rule needs: `value`, `floor`,
`rank` and `population` for a rule on a rank; `systems`, `owners` and `ids` for a rule on
sharing; `separated`, `pieces` and `floor` for `cluster-coupling`, with `edgeIds` on an edge;
`ids` (the members) for `cycle-member`.

This is the form of `expected.json`, which the oracle writes: whole lists, repeated on every
node. It is not the form the tool prints. In the output of `target targets` and of `target
dossier`, an id list of a label's evidence is `{"total": n, "sample": [...]}`, and the evidence
of `cycle-member` holds no `ids` at all: it names the cycle (`group`, `size`), whose members are
listed once: under `groups` of the targets document, and under `supporting` of the label in the
why section of a dossier.

### Readings

Where the spec, the architecture and the ADRs leave a choice, the values follow these readings.
Each is a decision for the review of bead 2.1, not a settled rule: a different decision changes
the values named.

1. **`throughMultiProviderApi` of a blast radius** lists the APIs with several providers that are
   *members* of the blast radius. The node itself is not a member: the blast radius of `pair-api`
   (`p1`) carries none, and that of `p1` (`pair-api`) carries `pair-api`.
2. **Direct dependents**, for `sharing.direct` and for `shared-resource`, are the `direct` fan-in.
   A dependent reached only through a masked node counts among the transitive dependents only: in
   `library-pass-through`, `db` has no direct dependent and two transitive ones.
3. **U counts masked nodes.** Island sizes, piece sizes and `separated` count every node of U. A
   masked node can be an articulation point, and an edge with a masked endpoint a bridge: both are
   recorded with `"masked": true` and never labelled (`lib` and `lib–db` in `library-pass-through`).
4. **Depth condenses every strongly connected component**, including one that is not reported as
   a cycle: `p1` and `pair-api` share one depth.
5. **Betweenness and masked nodes.** The length of a path counts the hops through masked nodes,
   and a masked node can be inside a shortest path; only its ends must be unmasked. So
   `mixed-api → lib → db` (2 edges) is the one shortest path of that pair, `mixed-api → svc → lib → db`
   is not, and `svc` has betweenness 0. A pair with a masked endpoint has an edge betweenness and
   neither a rank nor a label.
6. **Transit floor.** The floor of `transit-point` is compared with the value before
   normalization, for a node and for an edge alike. Under the defaults this labels the edges
   `x → y` and `y → z` of `cycle` (7 each, rank 1 of 7) besides `l1 → r1` of `bridge`.
7. **`potential-spof` spans the dependents only.** The systems and owners counted are those of the
   blast radius; the node's own system is not one of them. In `bridge`, `r1` (6 dependents, all
   in `left`) is not labelled, and `r2` to `r6` are: their blast radius holds `r1` or more of
   `right` beside the six of `left`.
8. **A bridge labels every pair it joins.** `cluster-coupling` is attached to each `(source, target)`
   pair of D-simple between the two nodes of the bridge.
9. **Counts by system, domain and owner** hold the dependents that declare one. A dependent that
   declares none is in no group, so a map can sum to less than `count`. Keys are node ids.
10. **The component of ADR 0014** is an entity of kind Component: a strongly connected component
    is kept out of the cycles when it holds exactly one Component and, besides it, only APIs that
    this Component provides.
11. **Ranks use exact values.** No two values of a shape fixture differ by less than the 12
    significant digits of the rounding, so the ranks are those of the rounded values.

### The oracle

`scripts/oracle.py` is a test oracle: never shipped, sharing no code with `crates/`, and
deliberately naive (plain Python, no graph library, every shortest path enumerated, every
articulation point and bridge found by removing it). It recomputes `analysis` from
`entities.yaml` and compares it with the committed file.

```sh
python3 -I scripts/oracle.py                 # check the fourteen shape fixtures
python3 -I scripts/oracle.py --print star    # print the analysis of one
python3 -I scripts/oracle.py --write         # rewrite `analysis`, `catalog` untouched
```

The text of `analysis` was emitted by `--write`. Its values are held three ways: the oracle; the
values the scenarios of the spec state, transcribed by hand in
`crates/target-cli/tests/fixtures/scenarios.rs`; and the consistency checks of
`crates/target-cli/tests/fixtures/analysis.rs`, which recompute from the recorded edge list what
needs no analysis. A value that only the oracle holds (a betweenness the spec does not state, for
instance) is checked by the path-count identity and by nothing else: change it only with a
derivation by hand.

## What the check enforces

For every fixture directory:

- `entities.yaml` and `expected.json` parse, with no unknown field;
- the entities agree with every field of `catalog`;
- entity refs are unique, in the namespace `default`;
- the source of every relation of `expected.json` is the entity that carries it;
- every `targetRef` is a full lower-case ref, and relations are sorted without duplicates;
- every relation has its inverse on the target, unless the target is a dangling target.

For the fourteen shape fixtures also:

- `relations` is what the catalog derives from `spec`;
- the Components, APIs and Resources, their type, system and owner, and their declared dependency
  relations are those of the spec, from a table written by hand in the test;
- the island is present, as the spec defines it, and identical in every fixture;
- no relation joins an island entity and a shape entity;
- `danglingTargets` is exactly `component:default/extra-missing`.

And for every fixture, the entities that carry annotations, their keys and their texts are those
of a table written by hand in the test: one that is not in the table fails.

For the `analysis` of the fourteen shape fixtures (`fixtures/analysis.rs`):

- it parses with no unknown field, under the default thresholds;
- `masked`, `nodes` and `n` are the library components and the other Components, APIs and
  Resources of the entity files;
- `d.edges`, `d.leftOut` and `dSimple` are what the declared relations give, `providesApi`
  reversed and the sole-provider edges left out;
- every set is sorted, without duplicates, made of unmasked nodes, and its count is its size;
  the counts by kind, system, domain and owner are those of the entity files;
- `v` is in the exposure of `u` exactly when `u` is in the blast radius of `v`, and both are what
  the recorded edges reach; fan-in and fan-out are the neighbours the edges give, and are reached;
- depth grows strictly along every chain and is equal inside a strongly connected component;
- the edge betweenness values sum to the sum of the shortest-path lengths over the ordered pairs
  of unmasked nodes, and the node values to that sum less one per pair (at most, when a masked
  node is inside a path); values are in lowest terms; every rank follows from the values;
- every node of a cycle has the others in both sets, no pair of mutually reachable nodes is left
  out, and a component kept out of the cycles is one Component and APIs it provides;
- islands, articulation points and bridges are what removing nothing, one node or one edge leaves
  of the recorded edges, with their piece sizes, `separated` and D edge ids;
- sharing and consumers are those of the dependents in the entity files;
- every node and pair carries exactly the labels its recorded values give under the recorded
  thresholds, each with the evidence the node records.

And `fixtures/scenarios.rs` holds every value a scenario of spec `graph-analytics` states under
the default configuration, one test per scenario.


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
| `fan-out` | `g →` each of `d1` to `d5` | 14 | 43 |
| `diamond` | `a → b`, `a → c`, `b → d`, `c → d` | 12 | 33 |
| `shared-database` | Resource `db`; `o1`, `o2`, `p1`, `s1` each `→ db`; `w →` those four; five systems in Domain `retail` | 23 | 69 |
| `bridge` | two rings of six, systems `left` and `right`, joined only by `l1 → r1` | 21 | 85 |
| `cycle` | `x → y → z → x`, `in → x`, `z → out` | 13 | 39 |
| `disconnected` | `a1 → a2 → a3`, `b1 → b2`, `solo` | 14 | 39 |
| `multi-path` | `s → t`, `s → m → t`, `s → p → q → t` | 13 | 41 |
| `library-pass-through` | `svc → lib → db`, `app → cache`, `app → lib2 → cache`, API `mixed-api` provided by `svc` and `lib` | 15 | 51 |
| `self-consumption` | `own-api`, `dep-api` and `pair-api` with providers that also require them | 21 | 67 |

`fan-out` was added after the independent review of the MVP ([review](../docs/explanation/reviews/mvp.md),
finding m4): until then no fixture carried `fan-out-hub` under the default thresholds, and the
label was tested at a lowered floor only. Its `analysis` was emitted by the oracle, as the others
were; the values of its scenario (fan-out 5, rank 1 of 10, the only label of the fixture) can be
read off the shape.

### The fixtures of the experiment proposals

They have the island and an `analysis` like the other shapes, and entities that carry the
Kubernetes annotations of Backstage. The annotations are in `raw` of a snapshot, never in its
`content`: they change no id and no analysis.

| Fixture | Shape | Entities | Relations |
|---|---|---|---|
| `workload-hints` | `u1` to `u5`, in the systems `web` (`u1` to `u3`) and `mobile`, each `→` nine hubs; API `hub-api` provided by `hub-selector` alone | 25 | 163 |
| `workload-hints-changed` | `workload-hints` where `u5` no longer requires `hub-id`, and without `hub-both` | 24 | 147 |
| `proposal-rows` | `web` and `mobile`, of two systems, each `→` the APIs `orders-api`, `pay-api` and `orphan-api` and the Resources `cache` and `ledger`; `orders` provides `orders-api`, `pay-a` and `pay-b` provide `pay-api` | 20 | 77 |

The nine hubs differ by their annotations, written here after `backstage.io/kubernetes-`:

| Hub | Annotations |
|---|---|
| `hub-selector` | `label-selector: app=hub-selector`, `namespace: shop` |
| `hub-id` | `id: hub-id-workload` |
| `hub-both` | `id: hub-both-workload`, `label-selector: app=hub-both` |
| `hub-name` | none |
| `hub-empty` | `label-selector` and `namespace`, both the empty text |
| `hub-set` | `label-selector: app in (hub-set, hub-set-canary)` |
| `hub-multi` | `label-selector: app=hub-multi,tier=web` |
| `hub-invalid` | `label-selector: app=hub invalid!`, which is not a label selector |
| `hub-cluster` | `label-selector: app=hub-cluster`, `namespace: shop`, `cluster: prd-eu` |

In `proposal-rows`, `orders` declares `app=orders` in `shop`, `cache` declares `app=cache` in
`data`, and `ledger` declares nothing.

Labels under the defaults. A blast radius is an upper bound over declared dependencies.

- In `workload-hints` every hub carries `potential-spof`, with a blast radius of 5.
  `hub-selector` has 6, since `hub-api` requires its provider, and also carries `fan-in-hub`. The
  five consumers, which require nine hubs each, carry `fan-out-hub`.
- In `workload-hints-changed` `hub-id` has a blast radius of 4 and no label. `u5`, which requires
  one hub less than the others, has none either.
- In `proposal-rows` the three APIs carry `shared-api` and the two Resources `shared-resource`,
  and nothing else; `web` and `mobile` carry `fan-out-hub`. With the Potential SPOF floor set to
  2, the three APIs, the two Resources and the three providers also carry `potential-spof`.

### Which fixture carries each label under the defaults

Brief §7.1 asks for a fixture that triggers each label and one that does not. Under the default
thresholds, on shape entities:

| Label | Carried by | Not carried by |
|---|---|---|
| `fan-in-hub` | `h` of `star` (fan-in 5) | `db` of `shared-database` (fan-in 4, rank 1, below the floor) |
| `fan-out-hub` | `g` of `fan-out` (fan-out 5) | `w` of `shared-database` (fan-out 4, rank 1, below the floor) |
| `transit-point` | `l1`, `r1` and the edge `l1 → r1` of `bridge`; the edges `x → y`, `y → z` of `cycle` | every node of `star` |
| `shared-resource` | `db` of `shared-database` | `h` of `star` (one system, one owner) |
| `shared-api` | `own-api` of `self-consumption` | `extra-api`, in every fixture (no consumer) |
| `cluster-coupling` | `l1`, `r1` and the edge `l1 → r1` of `bridge` | `h` of `star`, `b` and `c` of `linear-chain` (separated below `s`) |
| `cycle-member` | `x`, `y`, `z` of `cycle` | `svc` and `own-api` of `self-consumption` |
| `potential-spof` | `db` of `shared-database`; `r2` to `r6` of `bridge` | `h` of `star` (one system, one owner) |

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

## `real-catalog`

Not a shape fixture, and not written by hand: the catalog of a real organisation, as its
Backstage returned it, made anonymous and reduced to what `target ingest` makes a snapshot of
by `scripts/anonymise.py`. It holds what no drawn shape has: the degrees, the depth and the
omissions of a catalog people maintain.

```sh
uv run --no-project --with pyyaml python -I scripts/anonymise.py "$DUMP" fixtures/backstage/real-catalog
uv run --no-project --with pyyaml python -I scripts/anonymise.py --reduce fixtures/backstage/real-catalog
```

`$DUMP` is a directory of one YAML file per entity. The second form applies the same rules to
the fixture that exists, once. The script writes both files, so here `expected.json` proves
only that the two agree and that the rules of every fixture hold: the relations are sorted,
lower case and carried on both sides.

| Kept | Replaced or dropped |
|---|---|
| the entities an ingest makes a node of: every Component, API, Resource, System, Domain and Group, and the Users one of them is owned by | every other entity, and every relation toward one |
| between them, the five relation pairs `target` stores: `dependsOn` and `dependencyOf`, `consumesApi` and `apiConsumedBy`, `providesApi` and `apiProvidedBy`, `partOf` and `hasPart`, `ownedBy` and `ownerOf` | every other relation type |
| the dangling targets of those relations, as `missing-<number>` | every name, by `<kind>-<number>`, numbered per kind in the order of a hash of the ref it had |
| of `spec`: `lifecycle`, and the declarations of owner, system, domain, dependencies and APIs | every other `spec` field; every namespace, by `default`; every apiVersion, by `backstage.io/v1alpha1` |
| a type that is a well-known value of Backstage's descriptor format and that `target` reads: `service`, `website`, `library`; `openapi`, `asyncapi`, `graphql`, `grpc`; `database`; `team` | every other type, by `<kind>-type-<n>`, where n is the rank of the value by number of entities within its kind: entities of one type keep one token |
| API definitions: the one-operation OpenAPI text for the type `openapi` | titles, descriptions, annotations, links, tags, profiles, and the definitions of the other types |

6,524 entities, 35,420 relations, 121 dangling targets. `target ingest` makes of it 6,524 nodes
and 17,518 edges, with 411 findings. A test (`real_catalog_holds_only_what_an_ingest_keeps`, in
`crates/target-cli/tests/ingest.rs`) fails when the fixture holds an entity an ingest makes no
node of, or a relation `target` does not store.

## `generated-large`

Not a directory here: a catalog of 10,000 entities and 40,000 declared relations (the size the
brief assumes) is generated when a test or the benchmark needs it, never committed. The ninth
fixture of brief §11: its invariants are asserted, not its values.

The generator is `crates/target-fixtures` (module `generated_large`), a workspace member that
`target-cli` names under `[dev-dependencies]` only: it is in no build of the `target` binary. It
draws from its own integer generator, so one seed gives the same bytes on every machine.
`generated-large` is the seed **20261229** with 10,000 entities and 40,000 relations
(`Spec::large()`); `Spec::sized(n)` is the same shape with `n` entities and `4n` relations.

```sh
mise x -- cargo run --release -p target-fixtures --bin generated-large -- "$DIR"   # writes $DIR/entities.yaml
mise x -- cargo run --release -p target-fixtures --bin generated-large -- --seed 7 --entities 2000 "$DIR"
target ingest --from-file "$DIR"
```

The file has the format of every `entities.yaml` above and goes through `target ingest
--from-file` like any fixture. A **relation** here is a declaration: one `owner`, `system` or
`domain` field, or one entry of `dependsOn`, `providesApis` or `consumesApis`. The catalog
derives a forward relation from each and the inverse when the target exists, so the `relations`
arrays of `generated-large` hold 79,980 entries, and its snapshot 10,000 nodes and 39,980 edges
(20 declarations are dangling).

The shape is the one of a catalog, not of a uniform random graph:

| Trait | In `generated-large` |
|---|---|
| Kinds | 62 Groups, 20 Domains, 303 Systems, 6,739 Components, 1,865 APIs, 1,011 Resources |
| Systems in domains, owners | contiguous systems share a domain, about one in ten declares none; members mostly take the team of their system, some another, a few none; a few members declare no system |
| Skewed fan-in | half of the dependency declarations stay in the declaring system; the others lean towards the first systems, and a share goes to a pool of shared Resources and APIs (the greatest direct fan-in is 396, the mean about 2) |
| Mostly acyclic | every declaration of the fill goes to an earlier position of the layout; ten cycles of two or three services are planted, and nothing else is a cycle |
| Self-consumption | the sole provider of the first API consumes it, and so does one of the two providers of the second |
| API providers | most APIs have one provider, 101 have two or three, 89 have none |
| `library` components | 549, declaring and declared like the others |
| Dangling relations | 20 `dependsOn` to Components that do not exist |
| Weak components | the last systems are satellites that nothing joins to the others, and a few Components declare and receive no dependency: 267 islands |

What holds it:

- `crates/target-fixtures/src/generated_large.rs`: the same spec gives the same bytes, the counts
  are those asked, every relation has its inverse unless its target is dangling.
- `crates/target-cli/tests/generated_large.rs`, at 2,000 entities in `mise run check` and at the
  full size with `mise x -- cargo test --release -p target-cli --test generated_large -- --ignored`: the
  invariants of brief §11 and the scenarios of spec `graph-analytics` that name the fixture, and
  that the snapshot holds exactly the cycles, libraries, dangling targets and multi-provider APIs
  the generator says it planted.
- `mise run bench` measures every command on it (`docs/reference/harness.md`).

## `generated-dense`

Not a fixture of brief §11 and not a likely catalog: the second catalog of `mise run bench`,
generated like `generated-large` and never committed, where the analysis costs the most.
`generated-large` is nearly acyclic and half of its declarations are owners and systems, so a
blast radius there is small. `generated-dense` has the shape the graph engine study measured
at 10k/40k ([docs/explanation/studies/graph-engine.md](../docs/explanation/studies/graph-engine.md)): 10,000
Components, APIs and Resources that are all in D, 40,000 dependency declarations that are
40,000 edges of D, and a share of the API consumption declared against the order of the call
stack, which closes one cycle of 1,738 nodes. The mean blast radius is about 2,150 nodes, an
upper bound over declared dependencies, where `generated-large` has about 40.

The generator is the module `generated_dense` of `crates/target-fixtures`, with the seed of
`generated-large`:

```sh
mise x -- cargo run --release -p target-fixtures --bin generated-large -- --dense "$DIR"
mise x -- cargo run --release -p target-fixtures --bin generated-large -- --dense --entities 2000 --back-per-mille 40 "$DIR"
```

With `--dense`, `--entities` counts the Components, APIs and Resources, and `--relations` the
dependency declarations (four per entity unless told otherwise). The Groups, Systems and
Domains come on top (385 at the full size), and so do the owner and system declarations: the
catalog holds 10,385 entities and 60,626 declared relations. `--back-per-mille` is how many
API consumptions in a thousand may name any API, also one provided before the consumer
(20 unless told otherwise): the higher, the larger the cycle.

| Trait | In `generated-dense` |
|---|---|
| Kinds | 4,500 Components, all `service`, 3,000 APIs, 2,500 Resources; no `library`, so nothing is masked |
| Call stack | a Component depends on Components after it in the order and consumes APIs provided after it; every API has one provider |
| Hubs | a target is drawn with a cubic skew towards the end of the order |
| One large cycle | 20 API consumptions in a thousand name any API: one cycle of 1,738 nodes |
| Two classes on one pair | one declaration in a hundred is a `dependsOn` on an API the Component already consumes: 40,000 edges of D, 39,650 of D-simple |
| Attributes | every entity declares an owner and a system, every system a domain; they are counted and create no path |
| Weak components | the Resources no draw reached declare and receive nothing: 318 islands |

What holds it:

- `crates/target-fixtures/src/generated_dense.rs`: the same spec gives the same bytes, the counts
  are those asked, every API has one provider, and a consumption goes against the order only when
  the spec allows it.
- `crates/target-cli/tests/generated_large.rs`, `the_dense_catalog_is_counted_as_its_traversals_count_it`,
  at 2,000 entities in `mise run check` and at the full size behind `--ignored`: every dependency
  declaration is an edge of D, the largest cycle holds a twentieth of the nodes or more, what the
  analysis holds of every blast radius and exposure is what one traversal of the node gives, and
  `target targets` prints the same bytes on one thread and on four.
- `mise run bench` measures every command and the service on it, under the prefix `dense.`
  ([docs/explanation/studies/performance-baseline.md](../docs/explanation/studies/performance-baseline.md)).
