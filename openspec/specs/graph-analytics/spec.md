# graph-analytics Specification

## Purpose

Compute, from one snapshot, the dependency projection D and the coupling projection U, every metric of the catalogue, the labels with their evidence, the ranked targets, paths and what-if removals, with the same bytes on every run.

Conventions used by the scenarios: fixture entities are named by `metadata.name` in namespace `default`; `u → v` means u requires v. Unless its shape says otherwise, a shape entity is a Component of type `service`, joined to others by `dependsOn`, in a System named after the fixture and owned by the Group `team-<fixture>`; those Systems and Groups exist as entities. `n` is the number of unmasked nodes of D for the whole fixture, island included.

Every fixture is its shape plus the same model-exercising island (brief §11). The island has a fixed composition, and none of its entities has a dependency edge to or from a shape entity:

- Component `extra-lib` of type `library`, with no relation;
- Component `extra-svc` of type `service`, declaring `dependsOn` to `component:default/extra-missing`, which does not exist (the dangling relation), and `ownedBy` the Group `team-extra`, which exists;
- API `extra-api` with two providers, the Components `extra-p1` and `extra-p2` of type `service`; the pair is declared from both sides for `extra-p1` (`providesApi` on `extra-p1`, `apiProvidedBy` on `extra-api`);
- no island entity declares a system, and only `extra-svc` declares an owner.

The island therefore adds to D the unmasked nodes `extra-svc`, `extra-api`, `extra-p1`, `extra-p2`, the masked node `extra-lib` and the edges `extra-api → extra-p1` and `extra-api → extra-p2`. Scenarios that say "of the shape" or "shape entity" leave the island out.

Defined shapes, complete for the dependency edges:

- `linear-chain`: `a → b → c → d`.
- `star`: Resource `h`; `s1`, `s2`, `s3`, `s4`, `s5` each `→ h`.
- `fan-out`: `g → d1`, `g → d2`, `g → d3`, `g → d4`, `g → d5`.
- `diamond`: `a → b`, `a → c`, `b → d`, `c → d`.
- `shared-database`: Resource `db` (system `data`, owner `team-data`); `o1`, `o2` (system `orders`, owner `team-orders`), `p1` (`payments`, `team-payments`), `s1` (`shipping`, `team-shipping`) each `→ db`; `w` (`storefront`, `team-web`) `→ o1`, `o2`, `p1`, `s1`; the five systems are in Domain `retail`.
- `bridge`: left cluster in system `left`: `l2 → l1`, `l3 → l2`, `l4 → l3`, `l5 → l4`, `l6 → l5`, `l6 → l1`; right cluster in system `right`: `r1 → r2`, `r2 → r3`, `r3 → r4`, `r4 → r5`, `r5 → r6`, `r1 → r6`; joined only by `l1 → r1`.
- `cycle`: `x → y → z → x`, `in → x`, `z → out`.
- `disconnected`: `a1 → a2 → a3`, `b1 → b2`, and `solo` with no dependency edge.
- `multi-path`: `s → t`, `s → m → t`, `s → p → q → t`.
- `library-pass-through`: `svc → lib → db` (`lib` of type `library`, `db` a Resource); `app → cache` and `app → lib2 → cache` (`lib2` of type `library`); API `mixed-api` provided by `svc` and by `lib`, with no consumer.
- `self-consumption`: API `own-api` provided only by `svc`, which declares `consumesApi` to it, and consumed by `c1` and `c2` (`own-api`, `svc`, `c1` in system `alpha` owned by `team-alpha`; `c2` in system `beta` owned by `team-beta`); API `dep-api` provided only by `dep-svc`, which declares `dependsOn` to it; API `pair-api` provided by `p1` and `p2`, with `p1` declaring `consumesApi` to it.
- `relation-edge-cases` and `api-definitions` are defined by the scenarios of `canonical-graph-model`; `generated-large` is generated and is generated from a seed at test time (fixtures/README.md).

## Requirements

### Requirement: Dependency projection D
The system SHALL build D as a directed graph of Component, API and Resource nodes with the edges of class `technical`, `infrastructure`, `api-consumption` and `api-provision`, where `u → v` means u requires v. It MUST apply, in this order: read provider sets from the snapshot; leave out every edge from a sole provider to its own API; drop self-relations; apply the type mask. Containment and ownership edges MUST NOT enter D.

#### Scenario: Ownership and containment create no path
- **GIVEN** any fixture, whose `ownedBy` edge joins two entities that have no dependency path between them
- **WHEN** D is built with and then without the containment and ownership edges of the snapshot
- **THEN** every metric, label and path result is identical in both cases
- **AND** no path, blast radius or exposure joins the two entities through the owner

#### Scenario: Sole provider consuming its own API
- **GIVEN** `self-consumption` with `svc` the only provider of API `own-api`, `svc` also declaring `consumesApi` to `own-api`, and `c1`, `c2` consuming `own-api`
- **WHEN** D is built
- **THEN** D holds `own-api → svc`, `c1 → own-api` and `c2 → own-api`, and no edge `svc → own-api`
- **AND** the blast radius of `svc` is exactly `own-api`, `c1`, `c2`

#### Scenario: Sole provider requiring its own API through dependsOn
- **GIVEN** `self-consumption` with `dep-svc` the only provider of API `dep-api` and declaring `dependsOn` to `dep-api`
- **WHEN** D is built
- **THEN** D holds `dep-api → dep-svc` and no edge `dep-svc → dep-api`

#### Scenario: Provider set is read before the mask
- **GIVEN** `library-pass-through`, where API `mixed-api` is provided by `svc` and by `lib`, and `lib` has the excluded type `library`
- **WHEN** D is built with the default excluded types
- **THEN** `mixed-api` is treated as having two providers, and D holds `mixed-api → svc` and `mixed-api → lib`
- **AND** the blast radius of `svc` is exactly `mixed-api` and carries `throughMultiProviderApi` listing `mixed-api`

#### Scenario: Parallel classes stay distinct in D
- **GIVEN** `relation-edge-cases`, where one component both `dependsOn` and `consumesApi` the same API
- **WHEN** D is built
- **THEN** D holds two edges between the pair, one of class `technical` and one of class `api-consumption`

### Requirement: Coupling projection U
The system SHALL derive U from D by merging parallel edges, dropping direction and dropping self-loops, giving an undirected simple graph. U MUST be used only for islands, articulation points and bridges, and D only for impact, propagation, degree, depth and betweenness. A result computed on U MUST NOT be worded as impact or propagation.

#### Scenario: Parallel edges merge in U
- **GIVEN** `relation-edge-cases`, where two D edges of different classes join one pair of nodes and the pair has no other connection
- **WHEN** U is built
- **THEN** U holds one edge for the pair and that edge is reported as a bridge

#### Scenario: Shared database is not an articulation point
- **GIVEN** `shared-database` with Resource `db`; `o1`, `o2`, `p1`, `s1` each `→ db`; and `w → o1`, `w → o2`, `w → p1`, `w → s1`
- **WHEN** the analysis runs
- **THEN** `db` has a blast radius of 5, stated as an upper bound over declared dependencies, and is not an articulation point
- **AND** no output describes an articulation point or a bridge with the words "impact", "blast radius" or "SPOF"

### Requirement: Excluded-type mask
A node whose type is in the configured excluded list (default `library`, exact type names) SHALL stay in D as a masked pass-through: paths cross it, but it is never a target, never labelled, never ranked and never counted in a blast radius, exposure, fan-in, fan-out, sharing count or betweenness population. Every output MUST state the excluded types and the number of nodes excluded. A masked node shown in a path, cycle or what-if result MUST be marked as an excluded type.

#### Scenario: Chain through a library is kept
- **GIVEN** `library-pass-through` with `svc → lib → db`, `mixed-api → svc` and `mixed-api → lib`, where `lib` has type `library` and `db` is a Resource
- **WHEN** the analysis runs with the default excluded types
- **THEN** the blast radius of `db` is exactly `mixed-api`, `svc` with count 2, and the exposure of `svc` is exactly `db` with count 1
- **AND** `lib` appears in no target list, no label and no count
- **AND** the output states excluded types `library` and an excluded count of 3: `extra-lib`, `lib`, `lib2`

#### Scenario: Excluded list is configurable
- **GIVEN** `library-pass-through` with `svc → lib → db`, `mixed-api → svc` and `mixed-api → lib`
- **WHEN** the analysis runs with an empty excluded list
- **THEN** `lib` is a target, the blast radius of `db` is `lib`, `mixed-api`, `svc` with count 3, and the output states that no type was excluded

### Requirement: Fan-in and fan-out
The system SHALL report fan-in (distinct nodes that require the node) and fan-out (distinct nodes it requires) on D with parallel edges merged, each as two numbers with their neighbor ids: `direct`, the unmasked direct neighbors, and `viaExcluded`, the unmasked nodes reached only through a chain of masked nodes. A neighbor joined by several edge classes MUST count once.

#### Scenario: Star
- **GIVEN** `star` with Resource `h` and `s1 → h`, `s2 → h`, `s3 → h`, `s4 → h`, `s5 → h`
- **WHEN** the analysis runs
- **THEN** `h` has fan-in `direct` 5 listing `s1` to `s5`, fan-out `direct` 0, and each `s` has fan-in 0 and fan-out `direct` 1

#### Scenario: Neighbor reached only through a library
- **GIVEN** `library-pass-through` with `svc → lib → db` and `mixed-api → lib`, where `lib` is masked
- **WHEN** the analysis runs
- **THEN** `db` has fan-in `direct` 0 and `viaExcluded` 2 listing `mixed-api` and `svc`
- **AND** `svc` has fan-out `direct` 0 and `viaExcluded` 1 listing `db`, and fan-in `direct` 1 listing `mixed-api`

#### Scenario: Pair joined directly and through a library
- **GIVEN** `library-pass-through` with `app → cache` and `app → lib2 → cache`, where `lib2` is masked
- **WHEN** the analysis runs
- **THEN** `cache` has fan-in `direct` 1 listing `app` and `viaExcluded` 0, and its blast radius is exactly `app`

#### Scenario: Two classes to one neighbor count once
- **GIVEN** `relation-edge-cases`, where one component both `dependsOn` and `consumesApi` the same API
- **WHEN** the analysis runs
- **THEN** that component adds 1, not 2, to the fan-in of the API

### Requirement: Blast radius and exposure
The system SHALL compute on D, for every unmasked node, its blast radius (every unmasked node that can reach it) and its exposure (every unmasked node it can reach), each as a set of node ids without the node itself, with counts by kind, system, domain and owner. Each node counts once whatever the number of paths. A blast radius that contains an API with several providers MUST carry `throughMultiProviderApi` with the ids of those APIs.

#### Scenario: Linear chain
- **GIVEN** `linear-chain` with `a → b → c → d`
- **WHEN** the analysis runs
- **THEN** the blast radius of `d` is `a`, `b`, `c`; of `c` is `a`, `b`; of `a` is empty
- **AND** the exposure of `a` is `b`, `c`, `d`; of `d` is empty

#### Scenario: Diamond counts each dependent once
- **GIVEN** `diamond` with `a → b`, `a → c`, `b → d`, `c → d`
- **WHEN** the analysis runs
- **THEN** the blast radius of `d` is `a`, `b`, `c` with count 3, and `a` appears once

#### Scenario: Shared database by system and owner
- **GIVEN** `shared-database` with `o1`, `o2` in system `orders` owned by `team-orders`, `p1` in `payments` owned by `team-payments`, `s1` in `shipping` owned by `team-shipping`, `w` in `storefront` owned by `team-web`, all four systems in domain `retail`, and the edges of the shape
- **WHEN** the analysis runs
- **THEN** the blast radius of `db` is `o1`, `o2`, `p1`, `s1`, `w` with count 5
- **AND** its counts are by system `orders` 2, `payments` 1, `shipping` 1, `storefront` 1; by owner `team-orders` 2 and 1 for each other team; by domain `retail` 5; by kind Component 5

#### Scenario: Blast radius through a multi-provider API
- **GIVEN** `self-consumption` with API `pair-api` provided by `p1` and `p2`, and `p1` declaring `consumesApi` to `pair-api`
- **WHEN** the analysis runs
- **THEN** D holds `pair-api → p1`, `pair-api → p2` and `p1 → pair-api`
- **AND** the blast radius of `p2` is `pair-api`, `p1` and carries `throughMultiProviderApi` listing `pair-api`

#### Scenario: Blast radius contains the direct dependents
- **WHEN** the analysis runs on `generated-large`
- **THEN** for every unmasked node the blast radius contains its `direct` and `viaExcluded` fan-in neighbors, and `u` is in the blast radius of `v` exactly when `v` is in the exposure of `u`

### Requirement: Dependency depth
The system SHALL report for every unmasked node two depths on D with each strongly connected component condensed to one step: `above`, the number of edges of the longest chain of dependents ending at the node, and `below`, the number of edges of the longest chain of dependencies starting at it. A hop through a masked node counts.

#### Scenario: Linear chain
- **GIVEN** `linear-chain` with `a → b → c → d`
- **WHEN** the analysis runs
- **THEN** `a` has `above` 0 and `below` 3, `b` has 1 and 2, `c` has 2 and 1, `d` has 3 and 0

#### Scenario: Longest chain wins over shortest
- **GIVEN** `multi-path` with `s → t`, `s → m → t` and `s → p → q → t`
- **WHEN** the analysis runs
- **THEN** `s` has `below` 3 and `t` has `above` 3, `m` has `above` 1 and `below` 1

#### Scenario: Cycle is one step
- **GIVEN** `cycle` with `x → y → z → x`, `in → x` and `z → out`
- **WHEN** the analysis runs
- **THEN** `in` has `above` 0 and `below` 2; `x`, `y`, `z` each have `above` 1 and `below` 1; `out` has `above` 2 and `below` 0

#### Scenario: Hop through a library counts
- **GIVEN** `library-pass-through` with `mixed-api → svc → lib → db`, where `lib` is masked
- **WHEN** the analysis runs
- **THEN** `svc` has `below` 2 and `above` 1, and `db` has `above` 3

### Requirement: Node and edge betweenness
The system SHALL compute directed shortest-path betweenness on D with parallel edges merged, endpoints excluded, where path sources and destinations are unmasked nodes. Node values are normalized by `1/((n-1)(n-2))` and edge values by `1/(n(n-1))`, with no normalization when `n ≤ 2`. Values MUST be rounded to 12 significant digits, and ranking, ties and thresholds MUST use the rounded value. An edge value belongs to the `(source, target)` pair and is shared by its class edges.

#### Scenario: Linear chain
- **GIVEN** `linear-chain` with `a → b → c → d`
- **WHEN** the analysis runs
- **THEN** the node values are `2/((n-1)(n-2))` for `b` and for `c`, and 0 for `a` and `d`
- **AND** the edge values are `3/(n(n-1))` for `a → b`, `4/(n(n-1))` for `b → c` and `3/(n(n-1))` for `c → d`

#### Scenario: Diamond splits evenly
- **GIVEN** `diamond` with `a → b`, `a → c`, `b → d`, `c → d`
- **WHEN** the analysis runs
- **THEN** `b` and `c` have the same value `0.5/((n-1)(n-2))` byte for byte, `a` and `d` have 0, and each of the four edges has `1.5/(n(n-1))`

#### Scenario: Only shortest paths count
- **GIVEN** `multi-path` with `s → t`, `s → m → t` and `s → p → q → t`
- **WHEN** the analysis runs
- **THEN** `m` has 0, `p` and `q` each have `1/((n-1)(n-2))`, and `s` and `t` have 0

#### Scenario: Star has no transit
- **GIVEN** `star` with `s1` to `s5` each `→ h`
- **WHEN** the analysis runs
- **THEN** every node of the shape has betweenness 0

#### Scenario: Bridge edge carries every cross-cluster chain
- **GIVEN** `bridge` with a left cluster `l2 → l1`, `l3 → l2`, `l4 → l3`, `l5 → l4`, `l6 → l5`, `l6 → l1`, a right cluster `r1 → r2`, `r2 → r3`, `r3 → r4`, `r4 → r5`, `r5 → r6`, `r1 → r6`, and the single joining edge `l1 → r1`
- **WHEN** the analysis runs
- **THEN** the edge `l1 → r1` has `36/(n(n-1))`, and `l1` and `r1` each have `30/((n-1)(n-2))`
- **AND** `l2` and `r2` each have `21/((n-1)(n-2))`, and the edges `l2 → l1` and `r1 → r2` each have `28/(n(n-1))`

#### Scenario: Masked node is not an endpoint
- **GIVEN** `library-pass-through` with `svc → lib → db`, where `lib` is masked
- **WHEN** the analysis runs
- **THEN** `n` does not count `lib`, no betweenness value is reported for `lib`, and the path `svc → lib → db` adds `1/(n(n-1))` to each of its two edges

### Requirement: Cycles and the cycle member label
The system SHALL report as a cycle every strongly connected component of D with more than one node, as its sorted member ids, and label each unmasked member `cycle-member`. A component made of exactly one component and APIs it provides MUST NOT be reported as a cycle nor labelled. A cycle holding a multi-provider API MUST carry the note "through a multi-provider API", and a masked member MUST be marked as an excluded type.

#### Scenario: Three-node cycle
- **GIVEN** `cycle` with `x → y → z → x`, `in → x` and `z → out`
- **WHEN** the analysis runs
- **THEN** exactly one cycle is reported for the shape, with members `x`, `y`, `z` in that order
- **AND** `x`, `y` and `z` carry `cycle-member` with the cycle's member ids as evidence, and `in` and `out` do not

#### Scenario: Acyclic shapes report no cycle
- **WHEN** the analysis runs on `linear-chain`, `diamond`, `multi-path` and `star`
- **THEN** no cycle contains a shape entity and no shape entity carries `cycle-member`

#### Scenario: Multi-provider self-consumption is not a cycle
- **GIVEN** `self-consumption` with `pair-api` provided by `p1` and `p2`, and `p1 → pair-api`
- **WHEN** the analysis runs
- **THEN** no cycle is reported for `p1` and `pair-api`, and neither carries `cycle-member`

#### Scenario: Sole-provider self-consumption is not a cycle
- **GIVEN** `self-consumption` with `svc` the only provider of `own-api` and consuming it
- **WHEN** the analysis runs
- **THEN** no cycle contains `svc` or `own-api`

### Requirement: Islands
The system SHALL report the connected components of U as islands, each as its sorted member ids, masked nodes marked, ordered by size descending and then by smallest member id. An island MUST be described as a disconnected part of the declared catalog and never in propagation terms.

#### Scenario: Disconnected
- **GIVEN** `disconnected` with `a1 → a2 → a3`, `b1 → b2` and `solo` having no dependency edge
- **WHEN** the analysis runs
- **THEN** `a1`, `a2`, `a3` form one island, `b1`, `b2` another and `solo` a third of size 1
- **AND** the three appear in that relative order in the island list
- **AND** the list also holds the island `extra-api`, `extra-p1`, `extra-p2` of size 3, placed before the `a` island because its smallest member id sorts first, and the islands `extra-svc` and `extra-lib` of size 1, the last marked as an excluded type

#### Scenario: Connected shape is one island
- **GIVEN** `bridge` with its two clusters of six joined by `l1 → r1`
- **WHEN** the analysis runs
- **THEN** the twelve shape entities form one island of size 12

### Requirement: Articulation points and bridges
The system SHALL report every articulation point and every bridge of U by the standard definitions, each with `separated` and the piece sizes: remove the node or the bridge, take the pieces its own island breaks into, and count the nodes outside the largest piece. Other islands MUST NOT count. A bridge MUST list every D edge id between its two nodes, in both directions and all classes.

#### Scenario: Linear chain
- **GIVEN** `linear-chain` with `a → b → c → d`
- **WHEN** the analysis runs
- **THEN** the articulation points of the shape are `b` and `c`, each with pieces 1 and 2 and `separated` 1
- **AND** the bridges of the shape are `a–b` with `separated` 1, `b–c` with pieces 2 and 2 and `separated` 2, and `c–d` with `separated` 1

#### Scenario: Star
- **GIVEN** `star` with `s1` to `s5` each `→ h`
- **WHEN** the analysis runs
- **THEN** `h` is the only articulation point of the shape, with five pieces of size 1 and `separated` 4, and each of the five edges is a bridge with `separated` 1

#### Scenario: Diamond and multi-path have none
- **WHEN** the analysis runs on `diamond` and on `multi-path`
- **THEN** no shape entity is an articulation point and no shape edge is a bridge

#### Scenario: Bridge between two clusters
- **GIVEN** `bridge` with its two six-node clusters, each a ring in U, joined only by `l1 → r1`
- **WHEN** the analysis runs
- **THEN** the articulation points of the shape are exactly `l1` and `r1`, each with pieces 5 and 6 and `separated` 5
- **AND** the only bridge of the shape is `l1–r1`, with pieces 6 and 6, `separated` 6 and the id of the D edge `l1 → r1`

#### Scenario: Another island does not count
- **GIVEN** `disconnected` with `a1 → a2 → a3` beside the island `b1 → b2`
- **WHEN** the analysis runs
- **THEN** `a2` is an articulation point with pieces 1 and 1 and `separated` 1

### Requirement: Cross-boundary sharing and shared labels
The system SHALL report for every unmasked node the distinct systems, domains and owners among its direct and among its transitive dependents, as counts with lists; a dependent lacking one is grouped apart and adds no distinct value. A Resource is labelled `shared-resource`, and an API `shared-api`, when its direct dependents (for an API, its consumers) span at least 2 systems or at least 2 owners. The evidence MUST list the systems, owners and dependent ids.

#### Scenario: Shared database
- **GIVEN** `shared-database` with the systems and owners of the shape
- **WHEN** the analysis runs
- **THEN** `db` has, among direct dependents, 3 systems (`orders`, `payments`, `shipping`) and 3 owners
- **AND** among transitive dependents, 4 systems and 4 owners, adding `storefront` and `team-web`

#### Scenario: Star in one system
- **GIVEN** `star` with `h` and `s1` to `s5` all in system `star` and owned by `team-star`
- **WHEN** the analysis runs
- **THEN** `h` has 1 system and 1 owner among direct and among transitive dependents

#### Scenario: Shared database is a shared resource
- **GIVEN** `shared-database`, where the direct dependents of `db` span 3 systems and 3 owners
- **WHEN** the analysis runs
- **THEN** `db` carries `shared-resource` with 3 systems, 3 owners and the ids `o1`, `o2`, `p1`, `s1`

#### Scenario: Resource used inside one system is not shared
- **GIVEN** `star`, where Resource `h` and its five dependents are in system `star` and owned by `team-star`
- **WHEN** the analysis runs
- **THEN** `h` does not carry `shared-resource`

#### Scenario: API consumed from two systems
- **GIVEN** `self-consumption` with `c1` in system `alpha` owned by `team-alpha` and `c2` in system `beta` owned by `team-beta`, both consuming `own-api`
- **WHEN** the analysis runs
- **THEN** `own-api` carries `shared-api` with 2 systems, 2 owners and the ids `c1`, `c2`, and `svc` is not among its consumers

#### Scenario: API with one consumer is not shared
- **GIVEN** `self-consumption`, where `pair-api` is consumed only by `p1`
- **WHEN** the analysis runs
- **THEN** `pair-api` does not carry `shared-api`

### Requirement: API consumer set
The consumers of an API SHALL be defined once and used by every analysis and output: the unmasked sources of the `api-consumption` edges of D that end at the API, and of the `technical` edges of D that come from a `dependsOn` to it. An edge left out of D, such as that of a sole provider to its own API, gives no consumer, and a source joined to the API by both classes counts once.

#### Scenario: Sole provider is not its own consumer
- **GIVEN** `self-consumption`
- **WHEN** the analysis runs
- **THEN** the consumers of `own-api` are exactly `c1` and `c2`, `dep-api` has no consumer, and the consumers of `pair-api` are exactly `p1`

#### Scenario: Consumer through dependsOn and consumesApi counts once
- **GIVEN** `relation-edge-cases`, where one component both `dependsOn` and `consumesApi` the same API
- **WHEN** the analysis runs
- **THEN** that component appears once among the consumers of the API

### Requirement: Reachability and shortest dependency path
The system SHALL answer whether one entity can reach another in D and return one shortest dependency path as ordered node ids and edge ids. Among shortest paths of equal length it MUST return the one that is smallest when node ids are compared in path order. Masked nodes on the path are shown and marked; a masked endpoint is refused. When no path exists the result MUST say that there is no declared dependency path, and MUST NOT answer with the reverse direction or with a path of U.

#### Scenario: Linear chain
- **GIVEN** `linear-chain` with `a → b → c → d`
- **WHEN** the path from `a` to `d` and the path from `d` to `a` are requested
- **THEN** the first is `a`, `b`, `c`, `d` with its three edge ids, and the second reports no declared dependency path from `d` to `a`

#### Scenario: Tie broken by id
- **GIVEN** `diamond` with `a → b`, `a → c`, `b → d`, `c → d`
- **WHEN** the path from `a` to `d` is requested
- **THEN** the path is `a`, `b`, `d`, and the output does not call `a`, `c`, `d` an alternative path

#### Scenario: Shortest among several
- **GIVEN** `multi-path` with `s → t`, `s → m → t` and `s → p → q → t`
- **WHEN** the path from `s` to `t` is requested
- **THEN** the path is `s`, `t` with the single edge `s → t`

#### Scenario: Different islands
- **GIVEN** `disconnected` with `a1 → a2 → a3` and `b1 → b2`
- **WHEN** the path from `a1` to `b2` is requested
- **THEN** the result reports no declared dependency path, although both are in the snapshot

#### Scenario: Path through a library
- **GIVEN** `library-pass-through` with `svc → lib → db`
- **WHEN** the path from `svc` to `db` is requested
- **THEN** the path is `svc`, `lib`, `db` with `lib` marked as an excluded type

### Requirement: Label evidence and thresholds
Every label SHALL carry its evidence: the rule, its thresholds, the metric value, the rank and population where the rule uses a rank, and the supporting ids, as a sample with its exact total or as a group listed once. Thresholds MUST be configurable and printed in every output; defaults: `p` 5, fan-in, fan-out, transit and potential-SPOF floors 5, `s` 5. Rank is 1 plus the number of members with a strictly greater value; "top `p` percent" means rank ≤ max(1, ceil(p × population / 100)).

#### Scenario: Evidence on a labelled target
- **GIVEN** `star`, where `h` carries `fan-in-hub`
- **WHEN** the targets are listed
- **THEN** the label shows its rule, `p` 5, floor 5, value 5, rank 1, the population size and the ids `s1` to `s5`

#### Scenario: Thresholds are configuration
- **GIVEN** `star`
- **WHEN** the analysis runs with the fan-in floor set to 6
- **THEN** `h` does not carry `fan-in-hub`, and the output states the fan-in floor 6

#### Scenario: Tied values share a rank
- **GIVEN** `diamond`, where `b` and `c` have equal betweenness
- **WHEN** the analysis runs
- **THEN** `b` and `c` have the same betweenness rank

### Requirement: Hub labels
The system SHALL label an unmasked node `fan-in-hub` when its `direct` fan-in ranks in the top `p` percent of unmasked D nodes and is at least the fan-in floor, and `fan-out-hub` by the same rule on `direct` fan-out with the fan-out floor. Rank alone or floor alone MUST NOT give the label.

#### Scenario: Star hub is a fan-in hub
- **GIVEN** `star` with `s1` to `s5` each `→ h`, and no other fixture entity with fan-in above 4
- **WHEN** the analysis runs with default thresholds
- **THEN** `h` carries `fan-in-hub` with value 5 and rank 1, and no `s` carries it

#### Scenario: Fan-out hub at the default floor
- **GIVEN** `fan-out` with `g →` each of `d1` to `d5`, and no other fixture entity with fan-out above 2
- **WHEN** the analysis runs with default thresholds
- **THEN** `g` carries `fan-out-hub` with value 5 and rank 1, and no `d` carries it
- **AND** `g` carries no other label, and no entity of the fixture carries `fan-in-hub`

#### Scenario: Rank 1 below the floor is not a hub
- **GIVEN** `shared-database`, where `db` has fan-in 4 and `w` has fan-out 4, the highest of the fixture
- **WHEN** the analysis runs with default thresholds
- **THEN** `db` does not carry `fan-in-hub` and `w` does not carry `fan-out-hub`

#### Scenario: Fan-out hub at a lower floor
- **GIVEN** `shared-database`, where `w → o1`, `w → o2`, `w → p1`, `w → s1`
- **WHEN** the analysis runs with the fan-out floor set to 4
- **THEN** `w` carries `fan-out-hub` with value 4 and rank 1, and `o1` does not

### Requirement: Transit point label
The system SHALL label an unmasked node `transit-point` when its betweenness ranks in the top `p` percent of unmasked D nodes, reaches the transit floor before normalization, and its fan-in and fan-out, `direct` plus `viaExcluded`, are each at least 1. It SHALL label a dependency edge `transit-point` when its edge betweenness ranks in the top `p` percent of the edge rank population and reaches the same floor. The wording MUST say transit of declared dependency chains, not impact.

#### Scenario: Bridge ends and bridge edge
- **GIVEN** `bridge` with its two six-node clusters joined by `l1 → r1`
- **WHEN** the analysis runs with default thresholds
- **THEN** `l1` and `r1` share betweenness rank 1 and both carry `transit-point`
- **AND** the edge `l1 → r1` has edge betweenness rank 1 and carries `transit-point`

#### Scenario: Zero betweenness is never a transit point
- **GIVEN** `star`, where every shape node has betweenness 0
- **WHEN** the analysis runs with `p` set to 100
- **THEN** no shape node and no shape edge carries `transit-point`

### Requirement: Cluster coupling label
The system SHALL label an articulation point or a bridge `cluster-coupling` when its `separated` is at least `s`. The evidence MUST print `separated`, the piece sizes and `s`, and for a bridge the D edge ids. The label describes connectivity of the declared graph and MUST NOT be worded as a Potential SPOF or as impact.

#### Scenario: Bridge fixture is labelled
- **GIVEN** `bridge`, where `l1` and `r1` have `separated` 5 and the bridge `l1–r1` has `separated` 6
- **WHEN** the analysis runs with `s` 5
- **THEN** `l1`, `r1` and the edge `l1 → r1` carry `cluster-coupling`, and no other shape entity or edge does

#### Scenario: Leaf neighbors do not make a coupling
- **GIVEN** `star`, where `h` has `separated` 4, and `linear-chain`, where the largest `separated` is 2
- **WHEN** the analysis runs with `s` 5
- **THEN** no shape entity or edge of either fixture carries `cluster-coupling`, while `h`, `b` and `c` are still reported as articulation points

### Requirement: Edge labels and edge rank population
A dependency edge SHALL carry no label other than `transit-point` and `cluster-coupling`, attached to its `(source, target)` pair. The population of an edge rank SHALL be the `(source, target)` pairs of D, parallel classes merged, whose two endpoints are unmasked. An edge with a masked endpoint MUST NOT carry a label and MUST NOT enter that population.

#### Scenario: Edge through a library is never labelled
- **GIVEN** `library-pass-through`, where `svc → lib`, `lib → db`, `app → lib2`, `lib2 → cache` and `mixed-api → lib` each have a masked endpoint
- **WHEN** the analysis runs with `p` set to 100 and the transit floor set to 1
- **THEN** none of those five edges carries a label, and the edge `app → cache` carries `transit-point`
- **AND** the edge rank population of the fixture is 4: `app → cache`, `mixed-api → svc`, `extra-api → extra-p1` and `extra-api → extra-p2`

#### Scenario: Population on the bridge fixture
- **GIVEN** `bridge`
- **WHEN** the analysis runs
- **THEN** the edge rank population is 15, the 13 edges of the shape and the 2 of the island, and `l1 → r1` has rank 1 in it

### Requirement: Potential SPOF label
The system SHALL label an unmasked node `potential-spof` (display text "Potential SPOF") when the count of its blast radius is at least the potential-SPOF floor and its transitive dependents span at least 2 systems or at least 2 owners. High connectivity alone MUST NOT give the label. The evidence MUST include the count worded as an upper bound over declared dependencies, the systems and owners, and `throughMultiProviderApi` when it applies.

#### Scenario: Shared database is a potential SPOF
- **GIVEN** `shared-database`, where `db` has a blast radius of 5 spanning 4 systems and 4 owners
- **WHEN** the analysis runs with default thresholds
- **THEN** `db` carries `potential-spof` with value 5, floor 5, the 4 systems and the 4 owners
- **AND** no other shape entity carries it

#### Scenario: Hub inside one system and team is not a potential SPOF
- **GIVEN** `star`, where `h` has a blast radius of 5 within one system and one owner
- **WHEN** the analysis runs with default thresholds
- **THEN** `h` carries `fan-in-hub` and does not carry `potential-spof`

#### Scenario: Below the floor
- **GIVEN** `shared-database`
- **WHEN** the analysis runs with the potential-SPOF floor set to 6
- **THEN** `db` does not carry `potential-spof`

### Requirement: Target ranking and sorting
`target targets` SHALL list every unmasked D node with each dimension in its own column and its labels, sorted by default by blast radius count descending then entity ref, sortable by any dimension with ties by entity ref, and filterable by kind, system, domain, owner and label. There MUST be no composite score. Dependency edges that carry a label are listed separately, one row per `(source, target)` pair with its class edge ids. The output states how many targets carry each label.

#### Scenario: Default order
- **GIVEN** `linear-chain` with `a → b → c → d`
- **WHEN** `target targets` runs
- **THEN** among the shape entities the order is `d` (3), `c` (2), `b` (1), `a` (0)

#### Scenario: Ties by entity ref
- **GIVEN** `star` with `s1` to `s5` each `→ h`
- **WHEN** `target targets` runs
- **THEN** `h` comes before every `s`, and `s1` to `s5`, all with blast radius 0, appear in entity-ref order

#### Scenario: Sort by another dimension
- **GIVEN** `shared-database`
- **WHEN** `target targets` runs sorted by fan-out descending
- **THEN** `w` (4) comes first among the shape entities and `db` (0) last

#### Scenario: No composite score and operations unranked
- **WHEN** `target targets --format json` runs on any fixture
- **THEN** no field combines several dimensions into one score, and no API operation appears as a ranked row

#### Scenario: Label counts
- **GIVEN** `cycle` with `x → y → z → x`
- **WHEN** `target targets` runs
- **THEN** the output states a count of at least 3 for `cycle-member`, and a count for every other label, 0 included

### Requirement: Platform marking
The operator SHALL be able to mark platform entities by configuration. A marked entity is shown with a platform badge and can be filtered in or out on request; it MUST NOT be dropped by default, and marking MUST NOT change any metric, rank, label or order of any entity. The output states the configured marking.

#### Scenario: Marked database stays and keeps its numbers
- **GIVEN** `shared-database` with `db` configured as a platform entity
- **WHEN** `target targets` runs
- **THEN** `db` is listed first among the shape entities with a platform badge, blast radius 5 and its labels, identical to the run without marking

#### Scenario: Filtering out is explicit
- **GIVEN** `shared-database` with `db` configured as a platform entity
- **WHEN** `target targets` runs with the filter that hides platform entities
- **THEN** `db` is absent, the output states that platform entities were filtered out and how many, and every other row is unchanged

### Requirement: What-if removal
`target whatif --remove <ref>... [--remove-edge <src>,<class>,<dst>]` SHALL remove the named nodes and edges from an in-memory copy and report: entities that lose a required dependency directly (they require a removed node, or are the source of a removed edge) and transitively (they reach one of those), counts by system, domain and owner, the change in U's islands and the change in cycles. The snapshot MUST stay unchanged.

#### Scenario: Removing the shared database
- **GIVEN** `shared-database`
- **WHEN** `target whatif --remove resource:default/db` runs
- **THEN** `o1`, `o2`, `p1`, `s1` lose a required dependency directly and `w` transitively, worded as an upper bound over declared dependencies
- **AND** the counts are by system `orders` 2, `payments` 1, `shipping` 1, `storefront` 1
- **AND** the island of the shape goes from 6 nodes to 5 and stays one island
- **AND** the snapshot id and the stored snapshot are the same before and after

#### Scenario: Removing the bridge edge
- **GIVEN** `bridge` with its two six-node clusters joined by `l1 → r1`
- **WHEN** `target whatif --remove-edge component:default/l1,technical,component:default/r1` runs
- **THEN** `l1` loses a required dependency directly and `l2` to `l6` transitively, and no `r` is listed
- **AND** the island of 12 becomes two islands of 6

#### Scenario: Removing a cycle member
- **GIVEN** `cycle` with `x → y → z → x`, `in → x` and `z → out`
- **WHEN** `target whatif --remove component:default/y` runs
- **THEN** `x` loses a required dependency directly, `z` and `in` transitively, `out` is not listed, and the cycle `x`, `y`, `z` is reported as gone

#### Scenario: Removal never enlarges an exposure
- **WHEN** any node or edge is removed on `generated-large`
- **THEN** the exposure of every remaining node is a subset of its exposure before

#### Scenario: Removing a masked node
- **GIVEN** `library-pass-through` with `svc → lib → db` and `mixed-api → lib`
- **WHEN** `target whatif --remove component:default/lib` runs
- **THEN** the result marks `lib` as an excluded type and lists `mixed-api` and `svc` as losing a required dependency directly

#### Scenario: Unknown and non-dependency inputs
- **GIVEN** `shared-database`
- **WHEN** `target whatif --remove component:default/nope` runs, and then `target whatif --remove group:default/team-orders`
- **THEN** the first fails as not found and the second fails as invalid with the reason that a Group is outside the dependency projection, both with a non-zero exit and no partial result

### Requirement: What-if edge removal by edge id
`--remove-edge`, and `removeEdge` over HTTP, SHALL remove exactly the edge named by source, class and target. Edges of other classes between the same two nodes MUST stay, and the pair stays joined in D and in U while one of them remains. An edge id that is not in the snapshot MUST fail as not found, and one of a class outside the dependency projection as invalid.

#### Scenario: One class of two removed
- **GIVEN** `relation-edge-cases`, where one component both `dependsOn` and `consumesApi` the same API
- **WHEN** what-if removes the `technical` edge of the pair
- **THEN** the `api-consumption` edge of the pair is still in the reduced graph, the islands are unchanged, and the component is still a consumer of the API
- **AND** the component is listed as the source of the removed edge

#### Scenario: Class that is not declared for the pair
- **GIVEN** `bridge`, where `l1 → r1` is a `technical` edge
- **WHEN** `target whatif --remove-edge component:default/l1,infrastructure,component:default/r1` runs
- **THEN** the command fails as not found with a non-zero exit and no partial result

### Requirement: What-if betweenness recomputed on request
A what-if result SHALL NOT recompute betweenness by default and SHALL say that it did not. With `--recompute-betweenness` on the command line, or `recomputeBetweenness=true` over HTTP, it SHALL recompute node and edge betweenness on the reduced graph and report the value before and after for every node and edge whose rounded value changed.

#### Scenario: Default leaves betweenness alone
- **GIVEN** `bridge`
- **WHEN** `target whatif --remove-edge component:default/l1,technical,component:default/r1` runs
- **THEN** the result holds no betweenness value and states that betweenness was not recomputed

#### Scenario: Recomputed on the bridge fixture
- **GIVEN** `bridge`
- **WHEN** the same command runs with `--recompute-betweenness`
- **THEN** `l1` and `r1` each go from `30/((n-1)(n-2))` to 0, and the removed edge is reported with its former value `36/(n(n-1))`

### Requirement: Deterministic analysis output
The same snapshot, tool version and configuration SHALL produce byte-identical output for every analysis, whatever the number of worker threads. Every list MUST be sorted by value then entity ref, or by id where it has no value. `targets`, `whatif`, `diff`, `dossier` and `coverage` each accept `--format table|json|md`; the table and the Markdown MUST be rendered from the same data as the JSON.

#### Scenario: Two runs, different thread counts
- **WHEN** `target targets --format json` runs twice on `generated-large`, once with one worker thread and once with several
- **THEN** the two outputs are byte-identical, betweenness values included

#### Scenario: Symmetric nodes tie
- **GIVEN** `diamond`, where `b` and `c` are symmetric
- **WHEN** the targets are sorted by betweenness
- **THEN** `b` and `c` have equal printed values and `b` comes before `c`

#### Scenario: What-if is repeatable
- **WHEN** the same `target whatif` command runs twice on `bridge`
- **THEN** the two outputs are byte-identical

### Requirement: Label identifiers and display text
Each label SHALL have one identifier in lower-case kebab form, used in JSON, in filters and in evidence: `potential-spof`, `transit-point`, `fan-in-hub`, `fan-out-hub`, `cycle-member`, `cluster-coupling`, `shared-resource`, `shared-api`. Text meant for people SHALL use the display text: "Potential SPOF", "Transit point", "Fan-in hub", "Fan-out hub", "Cycle member", "Cluster coupling", "Shared resource", "Shared API". No other casing of either form MUST appear.

#### Scenario: Identifier in JSON, display text in the table
- **WHEN** `target targets` runs on `shared-database` in `json`, `table` and `md` format
- **THEN** the JSON labels of `db` are `potential-spof` and `shared-resource`, and the table and the Markdown show "Potential SPOF" and "Shared resource"

#### Scenario: Filter by identifier
- **WHEN** `target targets` runs on `cycle` filtered by the label `cycle-member`
- **THEN** the rows are exactly `x`, `y` and `z`

### Requirement: Naming rules for analysis output
Every analysis output SHALL write "Potential SPOF" and never a bare "SPOF"; "upper bound over declared dependencies" next to every blast radius and every what-if impact; and "declared" for anything read from the catalog. The words "redundant", "redundancy", "alternative path" and "fallback" MUST NOT appear in any output generated by the tool.

#### Scenario: Blast radius wording
- **WHEN** `target targets` runs on `shared-database` in `table` and in `json` format
- **THEN** the blast radius column or field is qualified as an upper bound over declared dependencies, and the display text of the label on `db` reads "Potential SPOF"

#### Scenario: Several paths are not redundancy
- **WHEN** `target targets` and `target whatif --remove component:default/m` run on `multi-path`
- **THEN** neither output contains "redundant", "redundancy", "alternative path" or "fallback", and `s` is listed as losing a required dependency

#### Scenario: Forbidden words on every fixture
- **WHEN** `target targets` and one `target whatif` run on every fixture in `table`, `json` and `md` format
- **THEN** no output contains a forbidden word, and "SPOF" never appears without "Potential" before it
