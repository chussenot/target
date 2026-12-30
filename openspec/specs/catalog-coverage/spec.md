# catalog-coverage Specification

## Purpose

Report how completely the catalog declares its entities and dependencies, overall and by
owner and system, so that the operator can decide whether the catalog supports the analysis.
The report states facts read from one snapshot and makes no decision.

## Requirements

### Requirement: Coverage command renders one report in three formats

`target coverage` SHALL produce the coverage report of one snapshot and SHALL accept
`--format table`, `--format json` and `--format md`. The three formats SHALL carry the same
measures and the same counts. An unknown format value SHALL fail with a non-zero exit status
and no report.

#### Scenario: Same counts in every format

- **WHEN** `target coverage` runs on the fixture `shared-database` once per format
- **THEN** every count in the table and Markdown outputs equals the corresponding value in the JSON output

#### Scenario: Unknown format

- **WHEN** `target coverage --format xml` runs
- **THEN** the command exits with a non-zero status and prints no report

### Requirement: Coverage states its snapshot and analysis configuration

Every coverage output SHALL state the snapshot id, the tool version and the excluded
component types in force. The same snapshot, tool version and configuration SHALL give
byte-identical output in each format, with every list ordered by entity ref.

#### Scenario: Two runs are identical

- **WHEN** `target coverage --format json` runs twice on the same snapshot of the fixture `bridge`
- **THEN** the two outputs are byte-identical

#### Scenario: Header names the filter

- **WHEN** `target coverage --format md` runs on the fixture `star` with the default configuration
- **THEN** the output states the snapshot id, the tool version and the excluded type `library`

### Requirement: Entity counts by kind and component type

The report SHALL give the number of entities per kind, including kinds that are counted but
not ingested, and a table of every component type with its count, so that the operator can
see which types to exclude. API and Resource types SHALL be counted the same way.

#### Scenario: Every component type is listed

- **GIVEN** the fixture `library-pass-through`, whose components have the types `service` and `library`
- **WHEN** coverage runs on it
- **THEN** the component type table has one row for `service` and one for `library`, and the row counts add up to the Component count

#### Scenario: Ignored kind is counted

- **GIVEN** the fixture `relation-edge-cases`, which holds an entity of a kind that is not ingested
- **WHEN** coverage runs on it
- **THEN** the kind table has a row for that kind with its count, marked as not ingested

### Requirement: Share of components with declared dependency edges

The report SHALL give, as numerator and denominator, the components with at least one
outgoing and those with at least one incoming dependency edge, counted on the stored edges of
class `technical`, `infrastructure`, `api-consumption` and `api-provision`, self-relations
left out. Components of an excluded type SHALL be left out of both and counted under the type
filter. A zero denominator SHALL read as not applicable, never as 0% or 100%.

#### Scenario: Chain ends

- **GIVEN** the fixture `linear-chain`
- **WHEN** coverage runs on it
- **THEN** `a` counts as having an outgoing dependency edge and not an incoming one, and `d` the reverse
- **AND** the outgoing share is 3 of 7 (`a`, `b`, `c`) and the incoming share is 5 of 7 (`b`, `c`, `d`, `extra-p1`, `extra-p2`), `extra-lib` being left out of both

#### Scenario: Stored edges count, self-relations do not
- **GIVEN** the fixture `self-consumption`, where `svc` consumes the API it alone provides, and the fixture `relation-edge-cases`, where a component's only dependency relation is a `dependsOn` to itself
- **WHEN** coverage runs on each
- **THEN** `svc` counts as having an outgoing and an incoming dependency edge
- **AND** the self-depending component counts in neither numerator

#### Scenario: No component in scope

- **GIVEN** the fixture `star`, whose components all have the type `service` or `library`
- **WHEN** coverage runs with the excluded types set to `library` and `service`
- **THEN** both shares read as not applicable

### Requirement: Entities without any dependency edge are listed

The report SHALL list by entity ref every component and resource that is neither source nor
target of an edge of a dependency class, and separately every resource that is the target of
none. Ownership and containment edges SHALL NOT count as dependency edges here.

#### Scenario: Owned but isolated component

- **GIVEN** the fixture `disconnected`, where `solo` has an owner and a system and no dependency relation
- **WHEN** coverage runs on it
- **THEN** `solo` is listed among components with no dependency edge, and so is `extra-svc`, whose only dependency relation is dangling

#### Scenario: Shared database is depended on

- **GIVEN** the fixture `shared-database`
- **WHEN** coverage runs on it
- **THEN** the database resource is not listed among resources nobody depends on

### Requirement: API gaps are reported by kind of gap

The report SHALL list APIs without a provider, APIs without a consumer and APIs with several
providers, each with count and entity refs. A multi-provider API SHALL be worded as declared
with several providers whose meaning is ambiguous; the words "redundant", "alternative" and
"fallback" MUST NOT appear.

#### Scenario: Multi-provider API is found

- **GIVEN** the fixture `multi-path`, whose island has `extra-api` provided by `extra-p1` and `extra-p2`
- **WHEN** coverage runs on it
- **THEN** `extra-api` is listed with both provider refs under APIs with several providers, and under APIs without a consumer
- **AND** the output contains none of the words "redundant", "alternative" and "fallback"

#### Scenario: API nobody provides

- **GIVEN** the fixture `relation-edge-cases`, which holds an API with a consumer and no provider
- **WHEN** coverage runs on it
- **THEN** that API is listed under APIs without a provider and not under APIs without a consumer

### Requirement: API definitions are broken down by parse status

The report SHALL count APIs per parse status and per detected format, as recorded by
`canonical-graph-model`, and SHALL list the refs of every API whose status is neither
`parsed` nor `partial`, with the recorded reason.

#### Scenario: One row per status

- **GIVEN** the fixture `api-definitions`, which holds one definition for each of the eight statuses
- **WHEN** coverage runs on it
- **THEN** the status table has eight rows, each with a count of at least one, summing to the API count
- **AND** the API with the alias bomb is listed under `limit-exceeded`

### Requirement: Relation table counts every declared relation type by class

The report SHALL give a table of declared relation types with their class and count.
Relation types of class `unknown` SHALL be listed by name with their count. Organisation
relations SHALL appear as recognized and MUST NOT appear as unknown.

#### Scenario: Custom relation type

- **GIVEN** the fixture `relation-edge-cases`, which holds a custom relation type and a `memberOf` relation
- **WHEN** coverage runs on it
- **THEN** the custom type is listed under class `unknown` with its count
- **AND** `memberOf` is not listed under `unknown`

### Requirement: Findings are reported by kind with their subjects

The report SHALL give, for each finding kind recorded in the snapshot, its count and its
subjects with detail: at least `dangling`, `unknown-relation`, `undecodable-entity`,
`self-relation`, `self-consumption`, `multi-provider-api`, `dependsOn-api`,
`dependsOn-non-dependency-target` and `relation-target-kind-mismatch`. A kind with no finding SHALL show zero. Each `dangling`
entry SHALL say that the target may have failed catalog processing.

#### Scenario: Dangling relation is found

- **GIVEN** the fixture `cycle`, whose `extra-svc` declares `dependsOn` to `component:default/extra-missing`, which does not exist
- **WHEN** coverage runs on it
- **THEN** `dangling` has a count of 1 and names `extra-svc`, the relation type `dependsOn` and the missing ref
- **AND** the entry carries the note about failed catalog processing

#### Scenario: Self-consumption is reported

- **GIVEN** the fixture `self-consumption`
- **WHEN** coverage runs on it
- **THEN** `self-consumption` lists the sole-provider cases of `svc` and `dep-svc` and the several-providers case of `p1` as separate entries

#### Scenario: Relation toward the wrong kind is reported

- **GIVEN** the fixture `relation-edge-cases`, where a component declares `consumesApi` toward a Component
- **WHEN** coverage runs on it
- **THEN** `relation-target-kind-mismatch` has a count of at least one and names the declaring component, the relation type and the kind found

### Requirement: Entities without owner or system are listed

The report SHALL list by entity ref the entities that declare no owner, and the components,
APIs and resources that declare no system, each with its count.

#### Scenario: Component outside any system

- **GIVEN** the fixture `relation-edge-cases`, which holds a component with an owner and no system
- **WHEN** coverage runs on it
- **THEN** that component is listed under entities without system and not under entities without owner

### Requirement: Type filter exclusions are stated

The report SHALL state the configured list of excluded component types and, for each, the
count and refs of the components it excludes. The list SHALL match exact type names only. A
configured type that matches no component SHALL be shown with a count of zero.

#### Scenario: Excluded library is found

- **GIVEN** the fixture `library-pass-through` and the default configuration
- **WHEN** coverage runs on it
- **THEN** the exclusion section names the type `library` and lists each library component by ref

#### Scenario: Near match is not excluded

- **GIVEN** the fixture `relation-edge-cases`, which holds a component of type `web-library`, and the default configuration
- **WHEN** coverage runs on it
- **THEN** that component is not listed as excluded and `web-library` appears in the component type table

### Requirement: Every measure is broken down by owner and by system

Each measure of the report SHALL be given overall, per owner and per system. Entities with no
owner and entities with no system SHALL form explicit groups of their own, so that the
per-owner counts and the per-system counts of a measure each add up to its overall count.

#### Scenario: Breakdown adds up

- **GIVEN** the fixture `bridge`, whose two clusters belong to the systems `left` and `right` and whose island entities declare no system
- **WHEN** coverage runs on it with `--format json`
- **THEN** for each measure the per-system counts sum to the overall count, and so do the per-owner counts

#### Scenario: Unowned entities have their own group

- **GIVEN** the fixture `relation-edge-cases`, which holds an entity with no owner
- **WHEN** coverage runs on it
- **THEN** the per-owner breakdown contains a group for entities with no owner that includes it

### Requirement: Coverage reports and never decides

The report SHALL contain no verdict, score, grade or recommendation on whether the catalog
supports the analysis. Everything read from the catalog SHALL be worded as declared, and
entity-supplied strings SHALL be escaped in Markdown output so that they render as text.

#### Scenario: Sparse catalog gets no verdict

- **GIVEN** the fixture `disconnected`, where `solo` and `extra-svc` have no dependency edge and three islands share no edge
- **WHEN** coverage runs on it in every format
- **THEN** the shares are printed as counts over their denominators and the output contains no pass, fail, go or no-go statement, no score and no grade

#### Scenario: Markup in a title stays text

- **GIVEN** the fixture `relation-edge-cases`, which holds an entity whose title contains Markdown link and table syntax
- **WHEN** `target coverage --format md` runs on it
- **THEN** the title appears escaped and creates no link and no extra table cell
