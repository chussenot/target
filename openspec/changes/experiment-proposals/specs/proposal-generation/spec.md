## Purpose

Turn one labelled target into a draft experiment proposal, or into a typed refusal with its reason, from the dossier of that target, the Kubernetes annotations of the catalog entity kept with the snapshot and the analysis configuration, deterministically and without changing any existing document.

Conventions used by the scenarios: fixture entities are named by `metadata.name` in namespace `default`. `workload-hints`, `proposal-rows` and `workload-hints-changed` are the catalog fixtures defined in the design of this change; `bridge`, `cycle`, `shared-database`, `fan-out`, `linear-chain` and `star` are those of `graph-analytics`, which carry no Kubernetes annotation. Labels and their evidence come from `graph-analytics`, the dossier from `target-dossier`, the document and its validity from `experiment-proposal-contract`. "Annotation" always means a Kubernetes annotation of Backstage: `backstage.io/kubernetes-label-selector`, `-id`, `-namespace`, `-cluster`.

## ADDED Requirements

### Requirement: Draft on request for one target
`target proposal draft <entity-ref> [--label <id>]` SHALL print one draft, or one refusal, for one target of the selected snapshot, as YAML by default and as JSON with `--format json`. A draft is a valid proposal that is stored nowhere: the command writes no file. No command, route or option SHALL produce drafts for several targets at once. A ref absent from the snapshot fails as not found, and a ref that is not a target fails as invalid, as for the dossier.

#### Scenario: Draft of a labelled component
- **WHEN** `target proposal draft component:default/hub-selector --label potential-spof` runs on `workload-hints`
- **THEN** standard output holds one YAML proposal that `target proposal validate` reports valid and `incomplete`, the exit status is `0`, and no file was written

#### Scenario: Unknown ref
- **WHEN** `target proposal draft component:default/nope` runs on `workload-hints`
- **THEN** the command fails as not found with exit status `1` and prints no draft and no refusal

#### Scenario: No bulk form
- **WHEN** the help of `target proposal draft` and the routes of the service are listed
- **THEN** none takes more than one ref, a label alone or a filter

### Requirement: Labels that give a draft
A draft SHALL be given for a Component that carries `potential-spof`, `fan-in-hub` or `transit-point`, with the `replica-tolerance` hypothesis on that component. For any other label on an entity the answer MUST be a refusal: `cycle-member` with reason `cycle-member`; `fan-out-hub` and `cluster-coupling` with reason `label-not-supported`. A target that carries no label is refused with `no-label`, and a label the target does not carry with `label-not-carried`.

#### Scenario: Potential SPOF and fan-in hub
- **WHEN** drafts are asked for `hub-selector` on `workload-hints` with `--label potential-spof` and with `--label fan-in-hub`
- **THEN** each answer is a draft whose `origin.labelId` is the label asked, and the two drafts have different ids

#### Scenario: Transit point
- **WHEN** a draft is asked for `l1` on `bridge` with `--label transit-point`
- **THEN** the answer is a draft whose origin carries the betweenness of `l1` as decimal text

#### Scenario: Cycle member
- **WHEN** a draft is asked for `x` on `cycle` with `--label cycle-member`
- **THEN** the answer is a refusal with reason `cycle-member`, whose text says that whether a member can start alone is not a question a pod deletion answers

#### Scenario: Labels that are not about being required
- **WHEN** a draft is asked for `g` on `fan-out` with `--label fan-out-hub`, and for `l1` on `bridge` with `--label cluster-coupling`
- **THEN** each answer is a refusal with reason `label-not-supported` that names the label

#### Scenario: No label, and a label not carried
- **GIVEN** `linear-chain`, where `a` carries no label, and `star`, where `h` carries `fan-in-hub` and not `potential-spof`
- **WHEN** a draft is asked for `a`, and for `h` with `--label potential-spof`
- **THEN** the first answer is a refusal with reason `no-label` and the second with reason `label-not-carried`

### Requirement: Default label
Without `--label`, the draft SHALL be for the first label the target carries among those that can give a draft for its kind: `potential-spof`, `fan-in-hub`, `transit-point`, in this order, for a Component or a Resource; `shared-api` for an API. The answer MUST name the label chosen and the other labels of the target that would also give a draft. When the target carries labels and none of these, the refusal is the one of its first label in the order of `graph-analytics`.

#### Scenario: Two labels on one hub
- **GIVEN** `workload-hints`, where `hub-selector` carries `potential-spof` and `fan-in-hub`
- **WHEN** a draft is asked for `hub-selector` without `--label`, in JSON
- **THEN** the draft is for `potential-spof`, and the answer lists `fan-in-hub` as another label that gives a draft

#### Scenario: Only an unsupported label
- **GIVEN** `fan-out`, where `g` carries `fan-out-hub` and no other label
- **WHEN** a draft is asked for `g` without `--label`
- **THEN** the answer is a refusal with reason `label-not-supported`

### Requirement: Single-provider API draft on the provider
Under `shared-api`, an API with exactly one declared provider SHALL give a draft that keeps the API as the target of its origin, describes the provider's workload from the provider's annotations, observes the provider in its probes, and cites the `api-provision` edge by its id. With several providers the answer MUST be `multi-provider-api`, naming them; with none, `api-without-provider`. Under `potential-spof`, `fan-in-hub` or `transit-point` an API MUST be refused with `label-not-supported`.

#### Scenario: Shared API with one provider
- **GIVEN** `proposal-rows`, where `orders` is the only provider of `orders-api`, consumed by `web` and `mobile`
- **WHEN** a draft is asked for `api:default/orders-api`
- **THEN** `origin.targetRef` is `api:default/orders-api`, `origin.labelId` is `shared-api`, the evidence holds the id of the edge `orders-api → orders` of class `api-provision`, and the probe observes `component:default/orders`
- **AND** the selector and the namespace are `declared` from the annotations of `orders`

#### Scenario: Two providers
- **GIVEN** `proposal-rows`, where `pay-a` and `pay-b` both provide `pay-api`
- **WHEN** a draft is asked for `api:default/pay-api`
- **THEN** the answer is a refusal with reason `multi-provider-api` that lists `pay-a` and `pay-b` and says the catalog does not say whether either one suffices

#### Scenario: No provider
- **WHEN** a draft is asked for `api:default/orphan-api` on `proposal-rows`
- **THEN** the answer is a refusal with reason `api-without-provider`

#### Scenario: API that also carries a label about being required
- **GIVEN** `proposal-rows` with the potential-SPOF floor set to 2, where `orders-api`, consumed by `web` and `mobile` of two systems, carries `potential-spof` and `shared-api`
- **WHEN** a draft is asked for `api:default/orders-api` without `--label`, then with `--label potential-spof`
- **THEN** the first answer is a draft for `shared-api` on `orders`, and the second is a refusal with reason `label-not-supported` that names `potential-spof`

### Requirement: Resource draft only with declared workload hints
A Resource SHALL give a draft only when its selector is `declared` by an annotation, and then under `potential-spof`, `fan-in-hub` or `transit-point` alone: under `shared-resource` it MUST be refused with `label-not-supported`. Without a declared selector the answer under any of the four MUST be the refusal `resource-without-hints`, which says that deleting a pod says nothing of a resource not declared to run as pods. The entity name is never used to guess a selector for a Resource.

#### Scenario: Resource that declares a selector
- **GIVEN** `proposal-rows` with the potential-SPOF floor set to 2, where `cache`, which declares a label selector and a namespace and is required by `web` and `mobile` of two systems, carries `potential-spof` and `shared-resource`
- **WHEN** a draft is asked for `resource:default/cache` without `--label`
- **THEN** the answer is a draft for `potential-spof` whose selector and namespace are `declared`, and it lists no other label that gives a draft

#### Scenario: Shared resource gives no draft
- **GIVEN** `proposal-rows`, where `cache` carries `shared-resource` alone under the default configuration
- **WHEN** a draft is asked for `resource:default/cache` under the default configuration, and with `--label shared-resource` with the potential-SPOF floor set to 2
- **THEN** each answer is a refusal with reason `label-not-supported` that names `shared-resource`

#### Scenario: Resource without annotation
- **WHEN** a draft is asked for `resource:default/ledger` on `proposal-rows`, and for `resource:default/db` on `shared-database`
- **THEN** each answer is a refusal with reason `resource-without-hints`

### Requirement: Edge refusal
`target proposal draft` SHALL also accept the id of a dependency edge and MUST always answer it with the refusal `edge-target`, whose text says that a declared edge needs a network fault, which is not built. An edge id absent from the snapshot fails as not found.

#### Scenario: Labelled edge of the bridge
- **WHEN** a draft is asked for the edge `l1 → r1` of `bridge`, which carries `transit-point` and `cluster-coupling`
- **THEN** the answer is a refusal with reason `edge-target` that names the edge id, and the exit status is `0`

#### Scenario: Unknown edge
- **WHEN** a draft is asked for an edge id that `bridge` does not hold
- **THEN** the command fails as not found

### Requirement: Refusal is a typed answer
A refusal SHALL hold a stable reason id, the reason in words, and what it concerns: the target or the edge, the label, and the ids the reason cites. The reason ids are `multi-provider-api`, `api-without-provider`, `resource-without-hints`, `edge-target`, `cycle-member`, `label-not-supported`, `label-not-carried` and `no-label`. A refusal is the answer of the command: it goes to standard output with exit status `0`, in the format asked, and the same input gives the same bytes.

#### Scenario: Refusal in JSON
- **WHEN** `target proposal draft resource:default/ledger --format json` runs on `proposal-rows`
- **THEN** the document says the outcome is a refusal, with reason `resource-without-hints`, the ref of `ledger` and the label, and holds no proposal

#### Scenario: Two runs
- **WHEN** the refusals for `pay-api`, `ledger`, the edge `l1 → r1` and `x` are each produced twice, in YAML and in JSON
- **THEN** the two outputs of each are byte-identical

### Requirement: Workload hints by a fixed rule table
The selector and the namespace of a draft SHALL be read from the annotations of the entity kept with the snapshot, by these rules: a non-empty label-selector annotation gives the selector as written (`backstage-kubernetes/label-selector`); else a non-empty id annotation gives `backstage.io/kubernetes-id=<value>` (`backstage-kubernetes/id`); a non-empty namespace annotation, the namespace (`backstage-kubernetes/namespace`). Each is `declared`, its annotation key and text copied into its entry.

#### Scenario: Selector and namespace declared
- **WHEN** a draft is asked for `hub-selector` on `workload-hints`
- **THEN** `workload.selector` is `app=hub-selector` and `workload.namespace` is `shop`, both `declared`, with the rule ids `backstage-kubernetes/label-selector` and `backstage-kubernetes/namespace` and the two annotation texts

#### Scenario: Selector from the id annotation
- **WHEN** a draft is asked for `hub-id`, which declares only `backstage.io/kubernetes-id: hub-id-workload`
- **THEN** `workload.selector` is `backstage.io/kubernetes-id=hub-id-workload`, `declared` by `backstage-kubernetes/id`, and the namespace is `missing`

#### Scenario: Both selector annotations
- **WHEN** a draft is asked for `hub-both`, which declares a label selector and an id
- **THEN** the selector is the label selector, and its entry says the id annotation was ignored

#### Scenario: Selector the export cannot express
- **WHEN** drafts are asked for `hub-set`, whose selector is `app in (hub-set, hub-set-canary)`, and for `hub-multi`, whose selector is `app=hub-multi,tier=web`
- **THEN** each selector is `declared` as written, and the entry says that the Litmus export takes one equality requirement only

### Requirement: Inferred and missing facts
With no selector annotation, a Component draft SHALL hold no selector, and its entry is `inferred` with the suggestion `backstage.io/kubernetes-id=<entity name>`. An empty annotation counts as absent. A text that is not a label selector is `missing` with the reason. The namespace is never guessed. The environment, the workload kind, the service account and every probe URL are always `missing`; a cluster annotation is copied as evidence into the environment's entry and never makes it `declared`.

#### Scenario: Entity name is a suggestion
- **WHEN** a draft is asked for `hub-name`, which carries no annotation
- **THEN** `workload.selector` is absent, its entry is `inferred` by `backstage-kubernetes/entity-name` with the suggestion `backstage.io/kubernetes-id=hub-name`, and the namespace is `missing`, not `default`

#### Scenario: Empty annotations
- **WHEN** a draft is asked for `hub-empty`, whose label-selector and namespace annotations are empty strings
- **THEN** the selector is `inferred` from the entity name and the namespace is `missing`

#### Scenario: Text that is not a selector
- **WHEN** a draft is asked for `hub-invalid`, whose label-selector annotation is `app=hub invalid!`
- **THEN** the selector is `missing`, and its entry holds the annotation text and says it is not a valid label selector

#### Scenario: Cluster annotation
- **WHEN** a draft is asked for `hub-cluster`, which declares `backstage.io/kubernetes-cluster: prd-eu`
- **THEN** `workload.environment` is absent and `missing`, and its entry holds the annotation as evidence under the rule `backstage-kubernetes/cluster-not-environment`

#### Scenario: Facts no catalog holds
- **WHEN** any draft is produced on any fixture
- **THEN** the environment, the workload kind, the service account and every probe URL are `missing`, and `safety.allowedEnvironments` is empty

### Requirement: Origin copied from the dossier
The origin of a draft SHALL hold the snapshot id, the tool version, the analysis configuration with every threshold and the excluded types, the target ref, the label id, the evidence of that label, and a pointer to the dossier made of the target ref and the snapshot id. The evidence is copied as integers and text; a betweenness is the decimal text the dossier prints. Every value MUST be one the dossier of that target states, and generation SHALL NOT traverse the graph or recompute a metric.

#### Scenario: Origin of a potential SPOF draft
- **WHEN** a draft is asked for `hub-selector` on `workload-hints` with `--label potential-spof`
- **THEN** the origin holds the snapshot id of the fixture, the default thresholds, the excluded type `library`, and for evidence the blast radius count, the floor, the systems and the owners that the dossier of `hub-selector` prints for that label

#### Scenario: Betweenness as text
- **WHEN** a draft is asked for `l1` on `bridge` with `--label transit-point`
- **THEN** the two betweenness values of the evidence are strings equal, character for character, to those of the JSON dossier of `l1`, and the canonical JSON of the draft holds no number with a fraction

#### Scenario: Thresholds are part of the origin
- **WHEN** drafts are asked for `hub-selector` with the default thresholds and with the potential-SPOF floor set to 4
- **THEN** the two drafts have the same `id`, different origins and different digests

### Requirement: Hypothesis and defaults of a draft
The hypothesis of a draft SHALL be built from fixed templates filled with the label's evidence and the dossier's unknown `runtime-redundancy`, never from free text. It SHALL write the documented defaults: one pod, 30 seconds, an interval of 10 seconds; one probe on the entity observed, expecting status 200, each check one attempt, so that a check that got no answer is not hidden by the next; `approvalRequired` true. The unknown `dependency-criticality` and the dependents MUST NOT give a probe.

#### Scenario: Statement of a potential SPOF draft
- **WHEN** a draft is asked for `hub-selector` on `workload-hints`
- **THEN** the statement says that `hub-selector` keeps answering while one of its pods is deleted, cites the unknown `runtime-redundancy`, and names the label by its display text "Potential SPOF"

#### Scenario: Defaults
- **WHEN** any draft is produced
- **THEN** the hypothesis kind is `replica-tolerance`, the fault is `pod-delete` on one pod for 30 seconds every 10 seconds, there is exactly one probe, it observes the entity whose workload is described, each of its checks is one attempt, and no probe observes a dependent

### Requirement: Probe path candidates from the dossier surfaces
The entry of a probe URL SHALL list path candidates: the `GET` operations whose path holds no `{`, of the OpenAPI definitions of the APIs the observed entity is declared to provide as their only provider, read from the surfaces of the dossier and from nothing else. With no candidate the entry MUST say so. A draft SHALL never assemble an address, a host or a port, and SHALL say that no header can be sent, so an endpoint that needs a token cannot be probed.

#### Scenario: Candidates of a provider
- **GIVEN** `workload-hints`, where `hub-selector` is the only provider of `hub-api`, whose OpenAPI definition holds `GET /health`, `GET /orders`, `GET /orders/{id}` and `POST /orders`
- **WHEN** a draft is asked for `hub-selector`
- **THEN** the candidates are `/health` and `/orders`, the URL is absent and `missing`, and no text of the draft holds a host name

#### Scenario: No provided API
- **WHEN** a draft is asked for `hub-name`, which provides no API
- **THEN** the entry of the probe URL says that no path candidate is declared

#### Scenario: Token cannot be sent
- **WHEN** any draft is produced
- **THEN** the entry of the probe URL says that a probe sends no header and that an endpoint that needs a token cannot be probed

### Requirement: Deterministic drafts
The same snapshot file, tool version and analysis configuration SHALL give a byte-identical draft, in YAML and in JSON. A draft MUST hold no wall-clock time and no random value, and MUST be built from the whole lists of the dossier, never from lists cut by a limit. Each fixture target that gives a draft has a golden draft, and the produced draft MUST equal it byte for byte.

#### Scenario: Two runs
- **WHEN** `target proposal draft component:default/hub-selector --label potential-spof` runs twice on `workload-hints`, in each format
- **THEN** the two outputs of each format are byte-identical

#### Scenario: Golden drafts
- **WHEN** the drafts of `hub-selector`, `hub-id`, `hub-both`, `hub-name`, `hub-empty`, `hub-set`, `hub-multi`, `hub-invalid`, `hub-cluster`, `orders-api` and `l1` are produced with the default configuration, and the draft of `cache` on `proposal-rows` with the potential-SPOF floor set to 2
- **THEN** each equals its golden file

#### Scenario: Whole lists
- **WHEN** a draft is asked through the service with the dossier list limit at its lowest value
- **THEN** the draft equals the one the command prints

### Requirement: Generation changes no existing document
Asking for a draft or a refusal SHALL change no snapshot file and no output of `targets`, `dossier`, `coverage`, `whatif` or `diff`: for one snapshot, each is byte-identical before and after, in every format. The existing fixtures and their golden dossiers MUST keep their bytes, and the dossier gains no section, field or text about proposals.

#### Scenario: Dossier bytes around a draft
- **WHEN** the JSON and Markdown dossiers of `hub-selector` are produced, then a draft, then the dossiers again
- **THEN** each dossier is byte-identical to its first output, and the snapshot file is unchanged

#### Scenario: Existing golden files
- **WHEN** the verification suite runs after this change
- **THEN** every golden dossier and every `expected.json` of the fixtures that existed before it is unchanged and still passes

### Requirement: Wording of generated text
Every text a draft or a refusal holds SHALL write "Potential SPOF" and never a bare "SPOF", "declared" for what is read from the catalog, and "upper bound over declared dependencies" beside a blast radius. It MUST NOT contain "redundant", "alternative path" or "fallback", nor say that an experiment proves anything; "redundancy" appears only inside `runtime-redundancy`, the identifier of the dossier's unknown, cited as the dossier prints it.

#### Scenario: Forbidden words on every golden draft
- **WHEN** the golden drafts and the refusals of every fixture are searched
- **THEN** "redundant", "alternative path", "fallback", "proves" and "proof" do not occur, "SPOF" is always preceded by "Potential", and "redundancy" occurs only inside the identifier `runtime-redundancy`
