//! The dossier of one target (spec `target-dossier`; brief §7.3): why it stands out, what
//! its loss could affect, which surfaces to probe, what to ask and what the catalog cannot
//! tell.
//!
//! One JSON document with ten sections, always present and in this order: `target`,
//! `snapshot`, `analysis`, `why`, `impact`, `exposure`, `surfaces`, `questions`,
//! `unknowns`, `confidence`. A section with nothing to report is present and empty. The
//! Markdown and the table are renderings of this document and of nothing else.
//!
//! # Traceability
//!
//! Every count sits beside the ids it counts ([`Ids`], [`Entities`], [`Operations`]). In
//! the output of the command the lists are whole and a count equals their number. Over HTTP
//! each such list holds its first `listLimit` items and the count stays that of the whole
//! list (`crate::dossier::bounded`): a count is exact wherever it is read.
//! The one exception is the [`Evidence`](super::targets::Evidence) of a label, which is the
//! bounded evidence of the targets document, repeated as the analysis holds it: its samples
//! are completed by the [`Supporting`] lists beside it. A metric value sits on the node or
//! the edge it belongs to.
//!
//! # Wording
//!
//! The impact is an "upper bound over declared dependencies"
//! (`docs/explanation/decisions/0011-upper-bound-wording.md`): every declared dependency is read as required,
//! and what nobody declared is in no count. What is read from the catalog is "declared".
//! An operation has the position of its API: it carries no rank, no score and no consumer
//! of its own (`docs/explanation/decisions/0013-do-not-store-definitions.md`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::targets::{Label, LabelId};
use super::{SnapshotInfo, ThresholdsInfo};
use crate::model::{DefinitionFormat, Operation, ParseStatus};

/// A count beside the ids it counts, which are sorted. `count` is the size of the whole
/// list; over HTTP `ids` holds its first `listLimit` ids.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ids {
    /// The number of ids.
    pub count: u64,
    /// The ids, sorted: every one in the output of the command, the first `listLimit`
    /// over HTTP.
    pub ids: Vec<String>,
}

impl Ids {
    /// The count of a sorted list and the list.
    #[must_use]
    pub fn of(ids: Vec<String>) -> Self {
        Self {
            count: u64::try_from(ids.len()).unwrap_or(u64::MAX),
            ids,
        }
    }
}

/// One entity of a list, with what it declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entity {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The kind, in lower case.
    pub kind: String,
    /// The declared system, by ref.
    #[schema(required)]
    pub system: Option<String>,
    /// The domain the system declares, by ref.
    #[schema(required)]
    pub domain: Option<String>,
    /// The declared owner, by ref.
    #[schema(required)]
    pub owner: Option<String>,
}

/// A count beside the entities it counts, which are sorted by ref. `count` is the size of
/// the whole list; over HTTP `entities` holds its first `listLimit` entities.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = DossierEntities)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entities {
    /// The number of entities.
    pub count: u64,
    /// The entities, sorted by ref: every one in the output of the command, the first
    /// `listLimit` over HTTP.
    pub entities: Vec<Entity>,
}

impl Entities {
    /// The count of a sorted list and the list.
    #[must_use]
    pub fn of(entities: Vec<Entity>) -> Self {
        Self {
            count: u64::try_from(entities.len()).unwrap_or(u64::MAX),
            entities,
        }
    }
}

/// The dossier of one target, as `target dossier --format json` prints it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Dossier {
    /// Which entity the dossier is about.
    pub target: TargetSection,
    /// The snapshot the dossier was read from: its id, its ingestion time and the version
    /// of the tool that made it.
    pub snapshot: SnapshotInfo,
    /// The configuration the dossier was computed with.
    pub analysis: AnalysisSection,
    /// The labels the target carries, with their evidence. Empty for an unlabelled target.
    pub why: Vec<Why>,
    /// What requires the target: an upper bound over declared dependencies.
    pub impact: Impact,
    /// What the target itself requires.
    pub exposure: Exposure,
    /// What to probe: provided APIs, resources and dependency edges.
    pub surfaces: Surfaces,
    /// The investigation questions the evidence fills. Empty when there is none.
    pub questions: Vec<Question>,
    /// What the catalog cannot tell.
    pub unknowns: Vec<Unknown>,
    /// How complete the catalog is around the target.
    pub confidence: Confidence,
}

/// The names of the ten sections of a dossier, in order, as the JSON document writes them.
pub const SECTIONS: [&str; 10] = [
    "target",
    "snapshot",
    "analysis",
    "why",
    "impact",
    "exposure",
    "surfaces",
    "questions",
    "unknowns",
    "confidence",
];

/// The target: one unmasked Component, API or Resource of the dependency projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetSection {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The kind, in lower case.
    pub kind: String,
    /// The declared type. Catalog text: untrusted.
    #[serde(rename = "type")]
    #[schema(required)]
    pub entity_type: Option<String>,
    /// The name, in its original case. Catalog text: untrusted.
    pub name: String,
    /// The namespace.
    pub namespace: String,
    /// The declared title. Catalog text: untrusted.
    #[schema(required)]
    pub title: Option<String>,
    /// The declared owner, by ref.
    #[schema(required)]
    pub owner: Option<String>,
    /// The declared system, by ref.
    #[schema(required)]
    pub system: Option<String>,
    /// The domain the system declares, by ref.
    #[schema(required)]
    pub domain: Option<String>,
    /// The declared lifecycle. Catalog text: untrusted.
    #[schema(required)]
    pub lifecycle: Option<String>,
    /// The attributes among `type`, `owner`, `system`, `domain` and `lifecycle` that the
    /// entity does not declare, in that order. None is inferred from its neighbours.
    pub not_declared: Vec<String>,
    /// Whether the operator marked the entity as a platform entity.
    pub platform: bool,
    /// The link to the Backstage entity page.
    pub entity_page: EntityPage,
}

/// The link to the Backstage entity page of the target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntityPage {
    /// `<base>/catalog/<namespace>/<kind>/<name>`. Absent when no base URL is configured.
    #[schema(required)]
    pub url: Option<String>,
    /// The configured app base URL. Absent when none is configured.
    #[schema(required)]
    pub base_url: Option<String>,
    /// What the link is, or why there is none.
    pub note: String,
}

/// The configuration a dossier was computed with: the tool, the type filter and every
/// threshold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalysisSection {
    /// The version of the tool that computed the dossier.
    pub tool_version: String,
    /// The excluded component types, sorted. Exact type names.
    pub excluded_types: Vec<String>,
    /// The number of components each excluded type excludes in this snapshot.
    pub excluded_counts: BTreeMap<String, u64>,
    /// The number of nodes of an excluded type: crossed by dependency chains, never a
    /// target and in no count.
    pub excluded_nodes: u64,
    /// The thresholds of the labels.
    pub thresholds: ThresholdsInfo,
    /// The configured platform entities, by ref.
    pub platform_entities: Vec<String>,
    /// The most dependency edges the surfaces list.
    pub edge_limit: u64,
    /// The least share of the direct neighbours that must declare a dependency edge
    /// themselves for the neighbour check of the confidence to pass, between 0 and 1.
    pub neighbor_share_threshold: f64,
}

/// One label the target carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Why {
    /// The label with its rule, its thresholds, its values, its rank and its population, as
    /// the analysis holds it. Its id lists are samples: the whole lists are in `supporting`.
    pub label: Label,
    /// The ids that support the label, every one of them.
    pub supporting: Supporting,
}

/// The ids that support one label. A list the rule of the label does not read is empty.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Supporting {
    /// The nodes the rule counts: the direct dependents of a `fan-in-hub` or of a
    /// `shared-resource`, the direct dependencies of a `fan-out-hub`, the consumers of a
    /// `shared-api`, the transitive dependents of a `potential-spof`, the members of the
    /// cycle of a `cycle-member`.
    pub nodes: Ids,
    /// The distinct declared systems among `nodes`, where the rule counts them.
    pub systems: Ids,
    /// The distinct declared owners among `nodes`, where the rule counts them.
    pub owners: Ids,
}

/// An API with several declared providers, each of which is read as required.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = DossierMultiProviderApi)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MultiProviderApi {
    /// The API, by ref.
    pub api: String,
    /// Its declared providers, by ref.
    pub providers: Ids,
}

/// What requires the target. Nodes of an excluded type are in no list and in no count but
/// `through_excluded_type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = DossierImpact)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Impact {
    /// What every count of this section is: an upper bound over declared dependencies.
    pub qualifier: String,
    /// The direct dependents: the nodes that require the target directly.
    pub direct: Ids,
    /// The dependents reached only through nodes of an excluded type. None is in `direct`.
    pub via_excluded_type: Ids,
    /// The transitive dependents, the blast radius: every node that can reach the target
    /// through declared dependencies, with what each declares.
    pub transitive: Entities,
    /// The distinct declared systems among the transitive dependents.
    pub systems: Ids,
    /// The distinct declared domains among the transitive dependents.
    pub domains: Ids,
    /// The distinct declared owners among the transitive dependents.
    pub owners: Ids,
    /// The transitive dependents counted by kind.
    pub by_kind: BTreeMap<String, u64>,
    /// Counted by declared system. A dependent that declares none is in
    /// `undeclared_system`.
    pub by_system: BTreeMap<String, u64>,
    /// Counted by the domain the system declares.
    pub by_domain: BTreeMap<String, u64>,
    /// Counted by declared owner. A dependent that declares none is in `undeclared_owner`.
    pub by_owner: BTreeMap<String, u64>,
    /// The number of transitive dependents that declare no system.
    pub undeclared_system: u64,
    /// The number of transitive dependents that declare no owner.
    pub undeclared_owner: u64,
    /// The nodes of an excluded type that can reach the target: dependency chains cross
    /// them, and they are in no count.
    pub through_excluded_type: Ids,
    /// The APIs with several declared providers among the transitive dependents. The
    /// catalog does not say whether one provider suffices: this part of the result is
    /// ambiguous.
    pub through_multi_provider_api: Vec<MultiProviderApi>,
}

/// What the target itself requires. Nodes of an excluded type are in no list and in no
/// count but `through_excluded_type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Exposure {
    /// The direct dependencies: the nodes the target requires directly.
    pub direct: Ids,
    /// The dependencies reached only through nodes of an excluded type. None is in
    /// `direct`.
    pub via_excluded_type: Ids,
    /// The transitive dependencies: every node the target can reach through declared
    /// dependencies, with what each declares.
    pub transitive: Entities,
    /// The Resources among the transitive dependencies that carry `shared-resource`.
    pub shared_resources: Ids,
    /// The nodes of an excluded type the target can reach: dependency chains cross them,
    /// and they are in no count.
    pub through_excluded_type: Ids,
}

/// The surfaces to probe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Surfaces {
    /// For a Component, each API it provides; for an API, the API itself. By ref.
    pub apis: Vec<ApiSurface>,
    /// For a Resource, the resource itself; for another target, each Resource it requires
    /// directly. By ref.
    pub resources: Vec<ResourceSurface>,
    /// The declared dependency edges that touch the target, on both sides.
    pub edges: EdgeSurfaces,
}

/// One API surface. Its operations have the position of the API: none carries a rank, a
/// score, a metric or a consumer of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiSurface {
    /// The API, by ref.
    pub api: String,
    /// Whether the API is the target itself. Otherwise the target provides it.
    pub is_target: bool,
    /// The declared type of the API. Catalog text: untrusted.
    #[serde(rename = "type")]
    #[schema(required)]
    pub api_type: Option<String>,
    /// The declared providers of the API, by ref.
    pub providers: Ids,
    /// The consumers of the API. A sole provider that also requires its API is not one of
    /// them. They are the consumers of every operation: the catalog does not say which
    /// operation a consumer uses.
    pub consumers: Entities,
    /// What the snapshot keeps of the definition.
    pub definition: DefinitionSurface,
    /// The operations stored in the snapshot, in the order of the snapshot. Never ranked.
    pub operations: Operations,
}

/// What the snapshot keeps of an API definition: the text itself is stored nowhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionSurface {
    /// The detected format.
    pub format: DefinitionFormat,
    /// The parse status.
    pub status: ParseStatus,
    /// The reason for the status. Never quotes the definition.
    pub reason: String,
    /// Whether the status says the operations are all there: `parsed` or `no-operations`.
    pub fully_parsed: bool,
}

/// A count beside the operations it counts. `count` is the size of the whole list; over
/// HTTP `operations` holds its first `listLimit` operations.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Operations {
    /// The number of operations.
    pub count: u64,
    /// The operations, in the fixed order of the snapshot: method and path for OpenAPI,
    /// action and channel for AsyncAPI, service and method for gRPC, root and field for
    /// GraphQL. Catalog text: untrusted.
    pub operations: Vec<Operation>,
}

/// One resource surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceSurface {
    /// The Resource, by ref.
    pub resource: String,
    /// Whether the Resource is the target itself. Otherwise the target requires it
    /// directly.
    pub is_target: bool,
    /// The declared type of the Resource. Catalog text: untrusted.
    #[serde(rename = "type")]
    #[schema(required)]
    pub resource_type: Option<String>,
    /// Whether the Resource carries `shared-resource`.
    pub shared: bool,
    /// The entities that require the Resource directly, the target left out, with their
    /// declared systems and owners.
    pub required_by: Entities,
}

/// The declared dependency edges that touch the target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeSurfaces {
    /// The number of `(source, target)` pairs that touch the target, on both sides.
    pub total: u64,
    /// The most pairs `listed` holds.
    pub limit: u64,
    /// The pairs, by edge betweenness descending and then edge id: the first `limit`.
    pub listed: Vec<EdgeSurface>,
}

/// Which side of a dependency edge the target is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeDirection {
    /// The target is the source: it requires the other end.
    Outgoing,
    /// The target is the target of the edge: the other end requires it.
    Incoming,
}

/// One `(source, target)` pair of declared dependency edges that touches the target: a
/// declared edge that carries dependency chains. It is not an impact figure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeSurface {
    /// The node that requires the other, by ref.
    pub source: String,
    /// The node that is required, by ref.
    pub target: String,
    /// Which side the dossier's target is on.
    pub direction: EdgeDirection,
    /// The classes of the declared edges of the pair, in the order of `edge_ids`.
    pub classes: Vec<String>,
    /// The ids of the declared edges of the pair, one per class.
    pub edge_ids: Vec<String>,
    /// Whether the other end has an excluded type: such a pair has no rank and no label.
    pub excluded_type_end: bool,
    /// The edge betweenness, shared by the class edges.
    pub betweenness: EdgeScore,
    /// The labels the pair carries, in the order of the identifiers.
    pub labels: Vec<Label>,
}

/// The edge betweenness of one pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeScore {
    /// The normalized value, rounded to 12 significant digits.
    pub value: f64,
    /// The value before normalization, rounded to 12 significant digits.
    pub before_normalization: f64,
    /// 1 plus the number of pairs of the population with a strictly greater value. Absent
    /// for a pair with an end of an excluded type.
    #[schema(required)]
    pub rank: Option<u64>,
}

/// The fixed templates of the investigation questions.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum QuestionTemplate {
    /// Do the consumers of an API fail, degrade or serve stale data.
    ApiConsumers,
    /// What happens to each team and system when a shared resource is slow.
    SharedResource,
    /// Can any member of a cycle start alone.
    Cycle,
    /// Which dependents fail open, serve cached data or treat it as optional: the direct
    /// dependents, an API the target provides replaced by the nodes that require that API.
    Mitigation,
}

/// One piece of the wording of a question or of an unknown: the tool's own words, or an id read from the
/// snapshot, which is untrusted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Part {
    /// The tool's own wording.
    Text(String),
    /// An id read from the snapshot, as it is shown: a ref, or the name of a system.
    Id(String),
}

/// One investigation question: a fixed template filled with ids and counts of the dossier.
/// It names no tool and no experiment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Question {
    /// The template.
    pub template: QuestionTemplate,
    /// The question, each id between backticks.
    pub text: String,
    /// The same wording in pieces, so that a renderer never reads an id as markup.
    pub parts: Vec<Part>,
    /// Every id the question was filled from, sorted: more than the wording shows when a
    /// list is long.
    pub ids: Vec<String>,
}

/// One thing the catalog cannot tell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Unknown {
    /// Which unknown: `runtime-redundancy`, `dependency-criticality`, `operation-usage`
    /// and `undeclared-dependencies` on every dossier; `api-definition`, `sparse-relations`
    /// and `multi-provider-api` when they apply.
    pub id: String,
    /// The statement, each id between backticks.
    pub text: String,
    /// The same wording in pieces, so that a renderer never reads an id as markup.
    pub parts: Vec<Part>,
    /// The ids concerned, sorted. Empty for an unknown about the target alone.
    pub ids: Vec<String>,
}

/// The three levels of the confidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ConfidenceLevel {
    /// The four checks pass.
    High,
    /// One check fails.
    Medium,
    /// More than one check fails.
    Low,
}

impl ConfidenceLevel {
    /// The level, as it is written.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }
}

/// How complete the catalog is around the target: a level derived from four pass/fail
/// checks, each shown with its input. It describes what the catalog declares and is no
/// measure of how likely anything is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Confidence {
    /// All four checks pass: `high`. One fails: `medium`. More: `low`.
    pub level: ConfidenceLevel,
    /// What the level describes, in words.
    pub meaning: String,
    /// The number of checks that fail, of four.
    pub failed_checks: u64,
    /// Whether the target declares an owner.
    pub owner_declared: AttributeCheck,
    /// Whether the target declares a system.
    pub system_declared: AttributeCheck,
    /// Whether every definition of the target's own or provided APIs was parsed in full.
    pub definitions_parsed: DefinitionsCheck,
    /// Whether enough direct neighbours declare a dependency edge themselves.
    pub neighbors_declaring: NeighborsCheck,
}

/// A check on one declared attribute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttributeCheck {
    /// Whether the attribute is declared.
    pub passed: bool,
    /// The input: the declared value, by ref.
    #[schema(required)]
    pub declared: Option<String>,
}

/// The check on the API definitions. It passes when there is none to parse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionsCheck {
    /// Whether every definition has the status `parsed` or `no-operations`.
    pub passed: bool,
    /// The input: the target's own or provided APIs, by ref.
    pub apis: Ids,
    /// The input: those whose definition is missing or was not parsed in full, by ref.
    pub not_parsed: Ids,
}

/// The check on the direct neighbours. It fails when there is no neighbour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NeighborsCheck {
    /// Whether there is a neighbour and the share of `declaring` among `neighbors` is at
    /// least `threshold`.
    pub passed: bool,
    /// The input: the direct neighbours of the target, on both sides, nodes of an excluded
    /// type left out. An API the target provides is not one of them: the nodes that
    /// directly require that API take its place.
    pub neighbors: Ids,
    /// The input: the neighbours that declare at least one dependency edge themselves.
    pub declaring: Ids,
    /// The least share that passes, between 0 and 1.
    pub threshold: f64,
}

impl Why {
    /// The identifier of the label.
    #[must_use]
    pub const fn id(&self) -> LabelId {
        self.label.id
    }
}
