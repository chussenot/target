# target-dossier Specification

## Purpose

Produce, for one target of one snapshot, a dossier that says why it stands out, what its loss could affect, which surfaces to probe, what to ask and what the catalog cannot tell, as a JSON document and as Markdown and table renderings of that JSON.

Conventions used by the scenarios: fixture entities are named by `metadata.name` in namespace `default`, and the fixture shapes and the island that every fixture carries are those defined in `graph-analytics`. Labels are named by their identifier; rendered text uses the display text. Metrics, labels and their evidence come from `graph-analytics`; parsed operations and parse statuses come from the snapshot.

## Requirements

### Requirement: One dossier document per target
`target dossier <entity-ref>` SHALL produce one JSON document with these sections, always present and in this order: target, snapshot, analysis configuration, why, impact, exposure, surfaces to probe, investigation questions, unknowns, confidence. A section with nothing to report MUST be present and empty, not omitted. A dossier exists for every unmasked Component, API and Resource of the dependency projection, labelled or not.

#### Scenario: All sections on a labelled target
- **WHEN** `target dossier resource:default/db --format json` runs on `shared-database`
- **THEN** the document holds the ten sections in the stated order

#### Scenario: Unlabelled target still has a dossier
- **GIVEN** `disconnected`, where `solo` has no dependency edge
- **WHEN** `target dossier component:default/solo --format json` runs
- **THEN** the document holds the ten sections, with why, impact, exposure, surfaces and questions empty

### Requirement: Target and snapshot identification
The target section SHALL give the entity ref, kind, type, owner, system, domain, lifecycle and a link to the Backstage entity page built from the configured app base URL as `<base>/catalog/<namespace>/<kind>/<name>`. The snapshot section SHALL give the snapshot id, its ingestion time and the tool version. The analysis configuration SHALL give the excluded types, the excluded count and every threshold. A missing attribute MUST be stated as not declared.

#### Scenario: Identification of the shared database
- **GIVEN** `shared-database` and the base URL `https://backstage.example.com`
- **WHEN** the dossier of `db` is produced
- **THEN** the target section holds ref `resource:default/db`, kind Resource, its declared type, owner, system, domain and lifecycle, and the link `https://backstage.example.com/catalog/default/resource/db`
- **AND** the snapshot section holds the id printed by the ingestion of the fixture

#### Scenario: No base URL configured
- **WHEN** the dossier of `h` is produced on `star` with no app base URL configured
- **THEN** the link is absent and the target section states that no base URL is configured

#### Scenario: Entity without owner
- **GIVEN** `star`, whose island component `extra-p1` declares no owner and no system
- **WHEN** the dossier of `extra-p1` is produced
- **THEN** the owner and the system are each stated as not declared, and none is inferred from its neighbors

### Requirement: Why section
The why section SHALL list every label the target carries with the evidence defined by `graph-analytics`: rule, thresholds, value, rank and population where the rule uses a rank, and supporting node and edge ids. It MUST NOT contain a composite score or any label the analysis did not assign.

#### Scenario: Shared database
- **WHEN** the dossier of `db` is produced on `shared-database` with default thresholds
- **THEN** the why section lists `shared-resource` with 3 systems, 3 owners and the ids `o1`, `o2`, `p1`, `s1`, and `potential-spof` with value 5 and floor 5
- **AND** it does not list `fan-in-hub`

#### Scenario: Cycle member
- **WHEN** the dossier of `x` is produced on `cycle`
- **THEN** the why section lists `cycle-member` with the member ids `x`, `y`, `z`

### Requirement: Impact section
The impact section SHALL give the direct dependents, the transitive dependents (the blast radius), and the affected systems, domains and owning teams, each as a count with its ids, and SHALL carry the words "upper bound over declared dependencies". When the blast radius contains an API with several providers the section MUST say so and name the API. Masked nodes MUST NOT be counted.

#### Scenario: Shared database
- **WHEN** the dossier of `db` is produced on `shared-database`
- **THEN** the impact section gives 4 direct dependents (`o1`, `o2`, `p1`, `s1`), 5 transitive dependents adding `w`, 4 systems (`orders`, `payments`, `shipping`, `storefront`), 1 domain (`retail`) and 4 owners
- **AND** it is worded as an upper bound over declared dependencies

#### Scenario: Through a library
- **WHEN** the dossier of `db` is produced on `library-pass-through`, where `svc → lib → db` and `mixed-api → lib`
- **THEN** the impact section gives 0 direct dependents, 2 dependents reached through an excluded type (`mixed-api`, `svc`) and 2 transitive dependents, and names `lib` as the excluded type crossed
- **AND** it states that the result passes through the multi-provider API `mixed-api`

#### Scenario: Multi-provider API in the blast radius
- **WHEN** the dossier of `p2` is produced on `self-consumption`, where `pair-api` is provided by `p1` and `p2`
- **THEN** the impact section lists `pair-api` and `p1` and states that the result passes through the multi-provider API `pair-api`, whose meaning is ambiguous

### Requirement: Exposure section
The exposure section SHALL give what the target itself requires: its direct dependencies and its transitive dependencies, each as a count with ids, and among them the Resources that carry `shared-resource`, marked as such. Masked nodes on the way MUST be shown as excluded types and not counted.

#### Scenario: Consumer of the shared database
- **WHEN** the dossier of `w` is produced on `shared-database`
- **THEN** the exposure section gives 4 direct dependencies (`o1`, `o2`, `p1`, `s1`), 5 transitive dependencies adding `db`, and marks `db` as a shared resource

#### Scenario: End of a chain
- **WHEN** the dossier of `d` is produced on `linear-chain`, where `a → b → c → d`
- **THEN** the exposure section gives 0 direct and 0 transitive dependencies

### Requirement: Provided API surfaces
For a component target the surfaces SHALL list each API it provides, and for an API target the API itself, with: API type, consumers, parse status of the definition with its reason, and the operations stored in the snapshot (method and path for OpenAPI, action and channel for AsyncAPI, service and method for gRPC, root and field for GraphQL). Operations MUST be listed in a fixed order and MUST NOT be ranked, scored or attributed to individual consumers.

#### Scenario: Provider with outside consumers
- **GIVEN** `self-consumption`, where `svc` is the only provider of `own-api`, consumed by `c1` and `c2`
- **WHEN** the dossier of `svc` is produced
- **THEN** the surfaces list `own-api` with its type, the consumers `c1` and `c2`, its parse status and its operations
- **AND** `svc` is not listed as a consumer of `own-api`

#### Scenario: One definition per format and status
- **WHEN** dossiers are produced for the providers of `api-definitions`
- **THEN** each API shows the operations of its format with the fields of that format, and each API whose definition is missing, too large or unparseable shows its status, its reason and no operation

#### Scenario: Operations inherit the position of their API
- **WHEN** any dossier with operations is produced
- **THEN** no operation carries a rank, a score, a metric or a consumer list of its own, and every operation of one API shows the same consumers: those of the API

### Requirement: Resource surfaces
The surfaces SHALL list, for a Resource target, the resource itself, and for any other target, each Resource it directly requires, with the resource type and the other entities that directly require the same resource, by id, with their systems and owners.

#### Scenario: Resource seen from one of its users
- **WHEN** the dossier of `o1` is produced on `shared-database`
- **THEN** the surfaces list `db` with its type and the other entities that share it: `o2`, `p1`, `s1`

#### Scenario: Resource as the target
- **WHEN** the dossier of `db` is produced on `shared-database`
- **THEN** the surfaces list `db` with its type and the entities that require it: `o1`, `o2`, `p1`, `s1`

### Requirement: Dependency edge surfaces
The surfaces SHALL list the dependency edges that touch the target on both sides, those it is the source of and those it is the target of, one entry per `(source, target)` pair with its direction, class edge ids, edge betweenness and the labels the edge carries, ordered by betweenness descending then edge id, up to a configurable limit (default 10) with the total stated. An entry is worded as a declared edge that carries dependency chains, never as impact.

#### Scenario: Bridge end on the target side
- **GIVEN** `bridge`, where `r1` is the target of `l1 → r1` and the source of `r1 → r2` and `r1 → r6`
- **WHEN** the dossier of `r1` is produced
- **THEN** the surfaces list, in this order, `l1 → r1` (36 before normalization), `r1 → r2` (28) and `r1 → r6` (7), each with its id and class `technical`, and total 3
- **AND** the entry `l1 → r1` carries `transit-point` and `cluster-coupling`

#### Scenario: Bridge end on the source side
- **GIVEN** `bridge`, where `l1` is the source of `l1 → r1` and the target of `l2 → l1` and `l6 → l1`
- **WHEN** the dossier of `l1` is produced
- **THEN** the surfaces list, in this order, `l1 → r1` with its labels, `l2 → l1` (28) and `l6 → l1` (7), and total 3

#### Scenario: Equal edges in id order
- **GIVEN** `shared-database`, where `db` is the source of no edge and the four edges ending at it have equal edge betweenness
- **WHEN** the dossier of `db` is produced
- **THEN** the surfaces list the edges from `o1`, `o2`, `p1`, `s1` in that order, each of class `infrastructure`

### Requirement: Investigation question templates
The dossier SHALL fill a fixed set of templates from its own evidence, each emitted only when its evidence exists, phrased as a question, naming no tool, and carrying its template id and the ids it used: (1) API consumers: fail, degrade or serve stale data, starting with consumers outside the API's system; (2) shared resource: slow rather than down, by teams and systems; (3) cycle: can any member start alone; (4) mitigation: which consumers fail open, serve cached data or treat it as optional.

#### Scenario: API consumers question
- **GIVEN** `self-consumption`, where `own-api` and `svc` are in system `alpha`, `c1` is in `alpha` and `c2` is in `beta`
- **WHEN** the dossier of `svc` is produced
- **THEN** it holds the question "If `api:default/own-api` is unavailable, do its 2 consumers fail, degrade or serve stale data? Start with consumers outside `alpha`: `component:default/c2`."

#### Scenario: Shared resource question
- **WHEN** the dossier of `db` is produced on `shared-database`
- **THEN** it holds the question "`resource:default/db` is required by components of 3 teams across 3 systems. What happens to each when it is slow rather than down?"
- **AND** it holds the mitigation question naming `db` and its 4 direct dependents

#### Scenario: Cycle question
- **WHEN** the dossier of `x` is produced on `cycle`
- **THEN** it holds the question "`component:default/x`, `component:default/y` and `component:default/z` require each other. Can any of them start alone?"

#### Scenario: No evidence, no question
- **WHEN** the dossier of `a` is produced on `linear-chain`, where nothing requires `a`
- **THEN** it holds none of the four questions, and no question anywhere names a tool or an experiment to run

### Requirement: Unknowns section
The unknowns SHALL always state: runtime redundancy of the target; whether each declared dependency is hard or soft; which operations each consumer uses; and undeclared or implicit infrastructure dependencies. They SHALL add, when it applies and with the ids concerned: missing or unparseable API definitions; sparse relations around the target; an API with several providers on the target or in its blast radius, stated as ambiguous and not interpreted.

#### Scenario: Fixed unknowns on every dossier
- **WHEN** any dossier is produced on any fixture
- **THEN** the unknowns hold the four fixed entries, and the redundancy entry says the catalog cannot show whether the target is replicated in production

#### Scenario: Unparseable definition
- **WHEN** the dossier of a provider whose API definition is unparseable is produced on `api-definitions`
- **THEN** the unknowns name that API and its parse status

#### Scenario: Sparse relations
- **GIVEN** `disconnected`, where `solo` has no dependency edge
- **WHEN** the dossier of `solo` is produced
- **THEN** the unknowns state that no relation is declared around the target, so an empty impact may reflect an incomplete descriptor

#### Scenario: Multi-provider API
- **WHEN** the dossier of `pair-api` is produced on `self-consumption`
- **THEN** the unknowns state that `pair-api` has the providers `p1` and `p2` and that the catalog does not say whether either one suffices

### Requirement: Rule-based confidence
The confidence SHALL be a level derived from four checks, each shown with its input: owner declared; system declared; every definition of the target's own or provided APIs parsed (passes when there is none); share of direct neighbors that declare at least one dependency edge themselves at or above a configurable threshold (default 0.5; fails with no neighbor). All pass gives `high`, one failure `medium`, more `low`. It MUST be worded as catalog completeness, never as a probability or percentage.

#### Scenario: Complete descriptor
- **GIVEN** `shared-database`, where `db` declares an owner and a system and each of its four neighbors declares its edge to `db`
- **WHEN** the dossier of `db` is produced
- **THEN** the confidence is `high` and shows the four inputs: owner declared, system declared, no API definition to parse, neighbor share 4 of 4

#### Scenario: Isolated entity
- **GIVEN** `disconnected`, where `solo` declares an owner and a system and has no neighbor
- **WHEN** the dossier of `solo` is produced
- **THEN** the confidence is `medium`, with the neighbor check failed and shown as 0 of 0

#### Scenario: Wording
- **WHEN** any dossier is produced in `json` and in `md`
- **THEN** the confidence is described as catalog completeness, and no percentage or probability is attached to the level

### Requirement: A provided API is looked through
For a Component target, an API it provides is its own surface, not a neighbor. In the neighbor check of the confidence and in the mitigation question, such an API SHALL NOT count as a direct neighbor or as a dependent: the unmasked entities that directly require the API take its place, the target itself left out. The mitigation question MUST then say that dependents are named directly or as consumers of an API the target provides. The impact section is not changed.

#### Scenario: Provider of a consumed API
- **GIVEN** `self-consumption`, where `svc` is the only provider of `own-api`, consumed by `c1` and `c2`, and `own-api → svc` is the only dependency edge that touches `svc`
- **WHEN** the dossier of `svc` is produced
- **THEN** the neighbor check passes with 2 of 2, its neighbors being `c1` and `c2` and not `own-api`, and the confidence is `high`
- **AND** it holds the question "`component:default/svc` has 2 declared dependents, directly or as consumers of an API it provides: `component:default/c1` and `component:default/c2`. Which of them fail open, serve cached data or treat `component:default/svc` as optional?"
- **AND** the impact section still gives 1 direct dependent, `own-api`

#### Scenario: Provider that alone consumes its API
- **GIVEN** `self-consumption`, where `pair-api` is provided by `p1` and `p2` and consumed by `p1` only
- **WHEN** the dossiers of `p1` and of `p2` are produced
- **THEN** `p1` has no neighbor, its neighbor check fails as 0 of 0 and it holds no mitigation question
- **AND** `p2` has the one neighbor `p1`, and its mitigation question names `p1` and not `pair-api`

#### Scenario: An API target keeps its neighbors
- **WHEN** the dossier of `own-api` is produced on `self-consumption`
- **THEN** its neighbors are `c1`, `c2` and `svc`, and its mitigation question names its 2 declared direct dependents `c1` and `c2`

### Requirement: Traceability of every number
Every number in a dossier SHALL be accompanied in the same JSON document by the node ids or edge ids it counts, or, for a metric value, by the id of the node or edge it belongs to. Every such id MUST exist in the snapshot named by the dossier, and every count MUST equal the length of its id list.

#### Scenario: Counts match their lists
- **WHEN** the dossier of `db` is produced on `shared-database`
- **THEN** the count 5 of transitive dependents sits beside exactly five node ids, the count 4 of systems beside four system refs, and every id resolves in the snapshot

#### Scenario: Every fixture
- **WHEN** a dossier is produced for every target of every fixture
- **THEN** no count differs from the length of its id list and no id is absent from the snapshot

### Requirement: Markdown rendered from the JSON only
The Markdown dossier SHALL be a rendering of the JSON document and nothing else: rendering a stored JSON dossier with no snapshot available gives the same bytes as `--format md`. It MUST contain every section, and every number of the JSON with the ids or a count of the ids. Entity strings (names, titles, descriptions, operation paths) MUST be escaped so that they cannot produce Markdown structure, links or HTML.

#### Scenario: Same content in both formats
- **WHEN** the dossier of `db` is produced on `shared-database` in `json` and in `md`
- **THEN** rendering the JSON output alone reproduces the `md` output byte for byte, and the `md` output shows the ten sections

#### Scenario: Hostile entity text
- **GIVEN** `relation-edge-cases`, which holds a component whose title contains `<script>`, a Markdown link and a pipe character
- **WHEN** the dossier of that component is rendered in `md`
- **THEN** the title appears as literal text, with no HTML element, no link and no broken table

### Requirement: Dossier wording rules
Dossier text in both formats SHALL write "Potential SPOF" and never a bare "SPOF", "upper bound over declared dependencies" beside every impact number, and "declared" for anything read from the catalog. It MUST NOT contain "redundant", "alternative path" or "fallback", and "redundancy" only in the unknowns entry on runtime redundancy. A connectivity finding MUST NOT be worded as impact.

#### Scenario: Several paths
- **WHEN** the dossier of `t` is produced on `multi-path`, where `s → t`, `s → m → t` and `s → p → q → t`
- **THEN** no text calls any of the three chains an alternative, a fallback or redundant, and the impact lists `s`, `m`, `p`, `q` once each

#### Scenario: Forbidden words on every golden file
- **WHEN** the golden dossiers of every fixture are searched
- **THEN** none of the forbidden words appears outside the allowed unknowns entry, and "SPOF" is always preceded by "Potential"

### Requirement: Deterministic dossiers and golden files
The same snapshot, tool version and configuration SHALL give byte-identical dossiers in `json` and in `md`. Lists MUST be sorted by value then entity ref, or by id. The dossier MUST contain no time other than those of the snapshot. Each fixture has golden dossiers in both formats for its named shape targets, and the produced dossiers MUST equal them byte for byte.

#### Scenario: Two runs
- **WHEN** `target dossier resource:default/db` runs twice on `shared-database` in each format
- **THEN** the two outputs of each format are byte-identical

#### Scenario: Golden files
- **WHEN** the dossiers of the shape targets of every fixture are produced with the default configuration
- **THEN** each equals its golden file in `json` and in `md`

### Requirement: Dossier command inputs and errors
`target dossier <entity-ref>` SHALL accept `--format table|json|md`, `table` being a terminal rendering of the same JSON, and the snapshot selection owned by `snapshot-management`, and normalize the ref as the catalog model does. A ref absent from the snapshot MUST fail as not found. A ref in the snapshot that is not a target (an excluded type, a Group, a System) MUST fail as invalid with the reason. Both failures give a non-zero exit and no partial document.

#### Scenario: Unknown ref
- **WHEN** `target dossier component:default/nope` runs on `linear-chain`
- **THEN** the command fails as not found, names the ref and the snapshot id, and prints no dossier

#### Scenario: Excluded type
- **WHEN** `target dossier component:default/lib` runs on `library-pass-through` with the default excluded types
- **THEN** the command fails as invalid and states that `library` is an excluded type

#### Scenario: Table format
- **WHEN** `target dossier resource:default/db --format table` runs on `shared-database`
- **THEN** the output shows the ten sections with the same counts as the `json` output, and "Potential SPOF" as display text

#### Scenario: Ref in another case
- **WHEN** `target dossier Resource:default/DB` runs on `shared-database`
- **THEN** the dossier of `resource:default/db` is produced
