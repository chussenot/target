# canonical-graph-model Specification

## Purpose

Turn catalog entities and their relations into canonical nodes, typed directed edges with
provenance, API definition records with extracted operations, and findings, so that every
analysis reads one unambiguous graph in which an edge `u → v` means u requires v.

## Requirements

### Requirement: Node identity is the normalized entity ref

Each ingested entity SHALL produce exactly one node whose id is its entity ref in the form
`kind:namespace/name`, lower-cased, with the default namespace made explicit. The original
case of the name SHALL be kept in a separate field. Normalizing the same entities again MUST
NOT add a node.

#### Scenario: Refs differing only in case give one node

- **GIVEN** the fixture `relation-edge-cases`, where one component is referenced as `component:default/Orders-API` and as `component:default/orders-api`
- **WHEN** the fixture is normalized
- **THEN** exactly one node has the id `component:default/orders-api`
- **AND** its name field reads `Orders-API`

#### Scenario: Normalizing twice is idempotent

- **WHEN** the fixture `diamond` is normalized twice
- **THEN** both results hold the same node ids and the same edge ids, each once

### Requirement: Node carries catalog attributes without the API definition

A node SHALL carry kind, type, name, namespace, title, owner ref, system ref, domain ref,
lifecycle, tags and source provenance. The domain SHALL be resolved through the node's system.
The original catalog entity SHALL be kept with the node minus `spec.definition`, and no
analysis result SHALL depend on it.

#### Scenario: Domain is resolved through the system

- **GIVEN** a component of the fixture `shared-database` whose system declares a domain
- **WHEN** the fixture is normalized
- **THEN** the component's node carries that system ref and that domain ref

#### Scenario: Stored entity holds no definition text

- **WHEN** the fixture `api-definitions` is normalized
- **THEN** no stored API entity contains a `spec.definition` value
- **AND** every other field of each original entity is still present

### Requirement: Relation pair collapses into one canonical edge

A forward relation and its inverse between the same two entities SHALL produce exactly one
edge, whether the catalog delivers one side or both. The edge id SHALL be derived only from
source, class and target. Edges of different classes between the same two nodes SHALL stay
distinct edges.

#### Scenario: Both sides of a pair give one edge

- **GIVEN** the fixture `linear-chain`, whose island declares `providesApi` on `extra-p1` and `apiProvidedBy` on `extra-api`
- **WHEN** the fixture is normalized
- **THEN** exactly one `api-provision` edge joins `extra-api` and `extra-p1`
- **AND** its declared relation names are `providesApi` and `apiProvidedBy`

#### Scenario: One side of a pair gives the same edge
- **GIVEN** the fixture `linear-chain`, where only `a` declares its `dependsOn` to `b` and nothing is declared on `b`
- **WHEN** the fixture is normalized
- **THEN** exactly one `technical` edge runs from `a` to `b`

#### Scenario: Two classes between the same nodes stay apart

- **GIVEN** a component of the fixture `relation-edge-cases` that declares both `dependsOn` and `consumesApi` toward the same API
- **WHEN** the fixture is normalized
- **THEN** two edges join the pair, one `technical` and one `api-consumption`, with different ids

### Requirement: Dependency declarations become requires-edges classed by target kind

`dependsOn` SHALL give an edge from the declaring entity to its target: class `technical`
when the target is a Component, `infrastructure` when it is a Resource, and `technical` plus
a `dependsOn-api` finding when it is an API. `consumesApi` SHALL give an `api-consumption`
edge from consumer to API. A `dependsOn` whose target is a Group, User, System, Domain or an
ignored kind SHALL give no dependency edge and a `dependsOn-non-dependency-target` finding.

#### Scenario: Resource target is infrastructure

- **GIVEN** the fixture `shared-database`, where several components declare `dependsOn` the database resource
- **WHEN** the fixture is normalized
- **THEN** each of those components is the source of an `infrastructure` edge whose target is the database

#### Scenario: dependsOn to an API keeps the declared name

- **GIVEN** the fixture `relation-edge-cases`, where a component declares `dependsOn` an API
- **WHEN** the fixture is normalized
- **THEN** a `technical` edge runs from the component to the API with declared name `dependsOn`
- **AND** a `dependsOn-api` finding names that edge

#### Scenario: dependsOn to a Group is not a dependency

- **GIVEN** the fixture `relation-edge-cases`, where a component declares `dependsOn` a Group
- **WHEN** the fixture is normalized
- **THEN** no edge of a dependency class joins the component and the Group
- **AND** a `dependsOn-non-dependency-target` finding has the component as subject

### Requirement: providesApi is reversed so the API requires its provider

A `providesApi` relation or its inverse `apiProvidedBy` SHALL give one `api-provision` edge
whose source is the API and whose target is the providing component. The declared relation
names SHALL be kept unchanged on the edge.

#### Scenario: API points at its provider

- **GIVEN** the fixture `star`, whose island has `extra-p2` providing `extra-api`
- **WHEN** the fixture is normalized
- **THEN** the `api-provision` edge has `extra-api` as source and `extra-p2` as target
- **AND** no `api-provision` edge has `extra-p2` as source

### Requirement: Containment and ownership are edges that never class as dependencies

`partOf` and its inverse SHALL give a `containment` edge from child to parent, including a
component that is a subcomponent of another component, which SHALL stay distinguishable from
system membership by the target kind. `ownedBy` and its inverse SHALL give an `ownership`
edge from entity to owner. Neither SHALL ever receive a dependency class.

#### Scenario: Ownership is not a dependency edge

- **GIVEN** the fixture `linear-chain`, whose shape components are owned by the group `team-linear-chain` and whose `extra-svc` is owned by `team-extra`
- **WHEN** the fixture is normalized
- **THEN** each owned entity has one `ownership` edge to its owner
- **AND** no `technical`, `infrastructure`, `api-consumption` or `api-provision` edge touches either group

#### Scenario: Subcomponent is containment between components

- **GIVEN** the fixture `relation-edge-cases`, where a component declares `subcomponentOf` another component
- **WHEN** the fixture is normalized
- **THEN** one `containment` edge runs from the child component to the parent component

### Requirement: API relation whose API side is not an API gives no dependency edge

A `consumesApi` or `providesApi` relation, or its inverse, whose API side resolves to an existing
entity that is not of kind API SHALL give no dependency edge and one
`relation-target-kind-mismatch` finding naming the declaring entity, the relation type, the
target ref and the kind found. The entity on the API side MUST NOT be counted as an API, as a
provider or as a consumer because of that relation.

#### Scenario: consumesApi toward a Component

- **GIVEN** the fixture `relation-edge-cases`, where a component declares `consumesApi` toward another Component
- **WHEN** the fixture is normalized
- **THEN** no `api-consumption` edge joins the two components
- **AND** one `relation-target-kind-mismatch` finding has the declaring component as subject and names kind Component

#### Scenario: providesApi toward a Resource

- **GIVEN** the fixture `relation-edge-cases`, where a component declares `providesApi` toward a Resource
- **WHEN** the fixture is normalized
- **THEN** no `api-provision` edge touches the Resource, and the finding names the relation type `providesApi` and kind Resource

### Requirement: Organisation relations are recognized and other relations are unknown

`memberOf`, `hasMember`, `childOf` and `parentOf` SHALL be recognized as organisation
relations: they produce no edge and no finding. Any relation type outside the five pairs and
these four SHALL be stored as declared with class `unknown` and SHALL produce an
`unknown-relation` finding naming the type.

#### Scenario: Group membership does not flood unknown

- **GIVEN** the fixture `relation-edge-cases`, which holds a `memberOf` relation and a custom relation type
- **WHEN** the fixture is normalized
- **THEN** no edge and no finding exist for the `memberOf` relation
- **AND** one `unknown` edge and one `unknown-relation` finding exist for the custom type

### Requirement: Dangling relation is a finding and never a node

A relation whose target ref is absent from the set of all refs the ingestion saw, before any
kind filtering, SHALL produce a `dangling` finding with the declaring entity, the relation
type and the missing ref, plus the note that the target may have failed catalog processing.
It SHALL produce no node and no edge. A target of an ignored kind that exists MUST NOT be
reported as dangling.

#### Scenario: Missing target is reported once

- **GIVEN** the fixture `bridge`, whose `extra-svc` declares `dependsOn` to `component:default/extra-missing`, which does not exist
- **WHEN** the fixture is normalized
- **THEN** exactly one `dangling` finding exists, with `extra-svc` as declaring entity and that ref as missing
- **AND** no node and no edge carry that ref

#### Scenario: Existing entity of an ignored kind is not dangling

- **GIVEN** the fixture `relation-edge-cases`, where a relation targets an existing entity of a kind that is not ingested
- **WHEN** the fixture is normalized
- **THEN** no `dangling` finding names that target

### Requirement: Self-relation is recorded as a finding

A relation whose source and target are the same entity SHALL produce a `self-relation`
finding naming the entity and the relation type. The stored edge SHALL keep its class as
declared; leaving it out of the projections is owned by `graph-analytics`.

#### Scenario: Component depending on itself

- **GIVEN** the fixture `relation-edge-cases`, where a component declares `dependsOn` itself
- **WHEN** the fixture is normalized
- **THEN** one `self-relation` finding has that component as subject
- **AND** the component appears as one node

### Requirement: Multi-provider API keeps every provision edge and is flagged

An API with two or more providers SHALL keep one `api-provision` edge per provider and SHALL
produce one `multi-provider-api` finding listing the API and all its providers. The model
MUST NOT choose, merge or rank the providers.

#### Scenario: Two providers of one API

- **GIVEN** the fixture `diamond`, whose island has `extra-api` provided by `extra-p1` and `extra-p2`
- **WHEN** the fixture is normalized
- **THEN** `extra-api` is the source of exactly two `api-provision` edges
- **AND** exactly one `multi-provider-api` finding exists, listing `extra-api` and both providers

### Requirement: Self-consumption is recorded with its provider count

When a component requires an API that it provides, through `consumesApi` or `dependsOn`, the
model SHALL produce a `self-consumption` finding naming the component, the API, each such
edge, and whether the component is the sole provider or one of several. Provider sets SHALL
be read before any type filter. The edges SHALL stay stored; their treatment in the
projections is owned by `graph-analytics`.

#### Scenario: Sole provider consuming its own API

- **GIVEN** the fixture `self-consumption`, where `svc` is the only provider of `own-api` and declares `consumesApi` on it
- **WHEN** the fixture is normalized
- **THEN** a `self-consumption` finding names `svc` and `own-api` and states sole provider
- **AND** the `api-consumption` edge and the `api-provision` edge are both stored

#### Scenario: Sole provider requiring its own API through dependsOn

- **GIVEN** the fixture `self-consumption`, where `dep-svc` is the only provider of `dep-api` and declares `dependsOn` to it
- **WHEN** the fixture is normalized
- **THEN** a `self-consumption` finding names `dep-svc`, `dep-api` and the `technical` edge, and states sole provider

#### Scenario: One of several providers consuming the API

- **GIVEN** the fixture `self-consumption`, where `p1` is one of the two providers of `pair-api` and declares `consumesApi` on it
- **WHEN** the fixture is normalized
- **THEN** a `self-consumption` finding names `p1` and `pair-api` and states several providers

### Requirement: Edge provenance names the declaring entity or unknown

Every edge SHALL carry the declared relation names that produced it, the source it was read
from, and the entity that declared it, derived from that entity's own declaration with refs
normalized for default kind and namespace. When the declaring entity cannot be derived, the
edge SHALL read `declared-by: unknown` and MUST NOT guess.

#### Scenario: Declaration on the source side

- **GIVEN** the fixture `linear-chain`, where `a` lists `b` under `dependsOn` as `component:b`, without a namespace
- **WHEN** the fixture is normalized
- **THEN** the declaring entity of the edge `a → b` is `a`

#### Scenario: Declaration on the target side

- **GIVEN** the fixture `relation-edge-cases`, where a resource lists a component under `dependencyOf`
- **WHEN** the fixture is normalized
- **THEN** the edge runs from the component to the resource and its declaring entity is the resource

#### Scenario: Relation with no matching declaration

- **GIVEN** the fixture `relation-edge-cases`, where a relation matches no declaration on either entity
- **WHEN** the fixture is normalized
- **THEN** the edge reads `declared-by: unknown`

### Requirement: API definition is recorded by hash, size, format and status

Each API node SHALL have one definition record with the SHA-256 and byte size of the
definition, the detected format, one parse status, a short reason and the extracted
operations. The definition text SHALL NOT be stored anywhere in the snapshot, and the reason
MUST NOT quote definition content.

#### Scenario: Record replaces the text

- **WHEN** the fixture `api-definitions` is normalized
- **THEN** every API has a record with a 64-character hexadecimal hash and a byte size
- **AND** no host name or credential string that occurs only inside a definition occurs anywhere in the result

### Requirement: Operations are extracted per definition format

Extraction SHALL detect the format from content and SHALL yield: for OpenAPI 3 and Swagger 2,
method and path under paths and webhooks; for AsyncAPI 2 and 3, channel and the action as the
application performs it; for protobuf, service qualified by package and method; for GraphQL,
root type and field, honoring schema declarations and type extensions. It MUST NOT validate
the document or follow references or URLs.

#### Scenario: OpenAPI and Swagger

- **GIVEN** the OpenAPI 3 and Swagger 2 definitions of the fixture `api-definitions`
- **WHEN** the fixture is normalized
- **THEN** each declared method and path pair is one operation and nothing else is

#### Scenario: AsyncAPI 2 and 3 read the same

- **GIVEN** in the fixture `api-definitions`, an AsyncAPI 2 definition with `publish` on one channel and `subscribe` on another, and an AsyncAPI 3 definition with a `receive` and a `send` operation
- **WHEN** the fixture is normalized
- **THEN** the AsyncAPI 2 `publish` channel gives action `receive` and its `subscribe` channel gives action `send`
- **AND** the AsyncAPI 3 operations keep their declared actions

#### Scenario: gRPC and GraphQL

- **GIVEN** the protobuf and GraphQL definitions of the fixture `api-definitions`
- **WHEN** the fixture is normalized
- **THEN** each RPC is one operation named by `package.Service` and method
- **AND** each field of the Query, Mutation and Subscription roots, including fields added by a type extension, is one operation

### Requirement: Every definition receives exactly one parse status

The status SHALL be one of `parsed`, `partial`, `no-operations`, `unresolved-placeholder`,
`unsupported-format`, `invalid`, `limit-exceeded` and `missing`. `partial` SHALL mean that
operations were extracted and something was skipped; a definition with a status other than
`parsed` or `partial` SHALL have no operations.

#### Scenario: One definition per status

- **GIVEN** the fixture `api-definitions`, which holds one definition for each of the eight statuses
- **WHEN** the fixture is normalized
- **THEN** each status occurs on the API built for it
- **AND** the API with a `$ref` path item is `partial` and still lists its other operations

#### Scenario: Statuses that are easy to confuse

- **WHEN** the fixture `api-definitions` is normalized
- **THEN** the empty definition is `missing`, the `$text` placeholder is `unresolved-placeholder`, the protobuf editions file is `unsupported-format`, and the YAML with a duplicate key is `invalid`

### Requirement: Hostile definitions are bounded and never stop normalization

Definitions SHALL be parsed under fixed limits: 16 MiB for JSON and YAML, 6 MiB for protobuf,
4 MiB for GraphQL, YAML depth 64 and 10,000 aliases, and 10,000 operations kept. Exceeding a
size or structural limit SHALL give `limit-exceeded`; reaching the operation cap SHALL give
`partial`. A hostile, malformed or wrongly encoded definition MUST NOT abort normalization or
change the result for any other entity.

#### Scenario: Alias bomb

- **GIVEN** the fixture `api-definitions`, which holds a YAML alias bomb smaller than 1 kB
- **WHEN** the fixture is normalized
- **THEN** that API's status is `limit-exceeded` with no operations
- **AND** every other API of the fixture has the status it has without the bomb

#### Scenario: Merge keys are applied

- **GIVEN** the fixture `api-definitions`, which holds an OpenAPI YAML whose path items come from `<<:` merge keys
- **WHEN** the fixture is normalized
- **THEN** the operations under the merged keys are extracted and the status is `parsed`

#### Scenario: Deep nesting and bad encoding

- **GIVEN** the fixture `api-definitions`, which holds a YAML definition nested deeper than 64 levels and a definition whose bytes are not valid UTF-8
- **WHEN** the fixture is normalized
- **THEN** the first is `limit-exceeded`, the second is `invalid`, and normalization completes with every other API unchanged
