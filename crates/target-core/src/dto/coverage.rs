//! The coverage report (spec `catalog-coverage`, brief §8): what one snapshot declares, and
//! what it leaves undeclared. Facts only: the report holds no assessment of the catalog.
//!
//! Every list is ordered by entity ref unless its field says otherwise.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Envelope;

/// The coverage report of one snapshot, as `target coverage --format json` prints it.
pub type CoverageReport = Envelope<Coverage>;

/// The measures of the coverage report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Coverage {
    /// Entity counts by kind and by type.
    pub entities: Entities,
    /// Components and resources against the declared dependency edges.
    pub dependency_edges: DependencyEdges,
    /// APIs: declared providers, consumers and definitions.
    pub apis: Apis,
    /// The declared relation types.
    pub relations: Relations,
    /// The findings recorded in the snapshot, one item per kind.
    pub findings: Vec<FindingKind>,
    /// Entities that declare no owner or no system.
    pub attributes: Attributes,
    /// What the type filter excludes, one item per configured type, ordered by type.
    pub type_filter: Vec<ExcludedType>,
    /// Every measure, overall, per owner and per system.
    pub breakdown: Breakdown,
}

/// An entity named in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntityRef {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The declared title. Catalog text: untrusted.
    #[schema(required)]
    pub title: Option<String>,
}

/// A list of entities with its count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntityList {
    /// The number of entities.
    pub count: u64,
    /// The entities, by ref.
    pub entities: Vec<EntityRef>,
}

/// A share: a numerator over a denominator. Never a percentage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Share {
    /// The numerator.
    pub count: u64,
    /// The denominator.
    pub of: u64,
    /// False when the denominator is zero: the share is then not applicable, neither 0% nor
    /// 100%.
    pub applicable: bool,
    /// The entities the numerator counts, by ref.
    pub entities: Vec<EntityRef>,
}

/// Entity counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = CoverageEntities)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entities {
    /// The number of entities the catalog declared, of every kind.
    pub declared: u64,
    /// The number of entities the snapshot holds as nodes.
    pub in_snapshot: u64,
    /// One item per kind, by kind.
    pub kinds: Vec<KindCount>,
    /// One item per declared component type, by type; components without a type last.
    pub component_types: Vec<TypeCount>,
    /// The same for APIs.
    pub api_types: Vec<TypeCount>,
    /// The same for resources.
    pub resource_types: Vec<TypeCount>,
}

/// The entities of one kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KindCount {
    /// The kind, in lower case.
    pub kind: String,
    /// The number of entities of this kind the catalog declared.
    pub declared: u64,
    /// The number of them the snapshot holds as nodes.
    pub in_snapshot: u64,
    /// Whether the ingest read this kind in full. A kind that was not is counted only.
    pub ingested: bool,
}

/// The entities of one declared type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TypeCount {
    /// The declared type; `null` for the entities that declare none.
    #[serde(rename = "type")]
    #[schema(required)]
    pub entity_type: Option<String>,
    /// The number of entities.
    pub count: u64,
    /// Whether the type filter excludes this type. Always false for APIs and resources.
    pub excluded: bool,
}

/// Components and resources against the declared dependency edges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DependencyEdges {
    /// The edge classes that count as dependency edges here.
    pub classes: Vec<String>,
    /// The components the shares are taken over: every component whose type is not excluded.
    pub components_in_scope: u64,
    /// The components in scope that are the source of a dependency edge.
    pub with_outgoing: Share,
    /// The components in scope that are the target of a dependency edge.
    pub with_incoming: Share,
    /// The components in scope that are neither source nor target of a dependency edge.
    pub components_without_edge: EntityList,
    /// The resources that are neither source nor target of a dependency edge.
    pub resources_without_edge: EntityList,
    /// The resources that are the target of no dependency edge.
    pub resources_without_dependent: EntityList,
}

/// APIs: declared providers, consumers and definitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Apis {
    /// The number of APIs.
    pub count: u64,
    /// The APIs no entity is declared to provide.
    pub without_provider: EntityList,
    /// The APIs no entity is declared to consume or to depend on.
    pub without_consumer: EntityList,
    /// The APIs declared with several providers. What that means is ambiguous: the catalog
    /// does not say, and every declared provider is read as required.
    pub with_several_providers: MultiProviderApis,
    /// The definitions, by parse status and by format.
    pub definitions: Definitions,
}

/// The APIs declared with several providers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MultiProviderApis {
    /// The number of such APIs.
    pub count: u64,
    /// The APIs, by ref.
    pub apis: Vec<MultiProviderApi>,
}

/// One API declared with several providers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = CoverageMultiProviderApi)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MultiProviderApi {
    /// The API.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The declared title. Catalog text: untrusted.
    #[schema(required)]
    pub title: Option<String>,
    /// The declared providers, by ref.
    pub providers: Vec<String>,
}

/// API definitions by parse status and by format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Definitions {
    /// One item per parse status, in the order of the model, each of the eight statuses
    /// present whatever its count. The counts sum to the number of APIs.
    pub by_status: Vec<NamedCount>,
    /// One item per detected format that occurs, by name.
    pub by_format: Vec<NamedCount>,
    /// The APIs whose status is neither `parsed` nor `partial`.
    pub not_usable: UnusableDefinitions,
}

/// A count under a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NamedCount {
    /// The name.
    pub name: String,
    /// The count.
    pub count: u64,
}

/// The APIs whose definition gave no operation list to rely on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnusableDefinitions {
    /// The number of such APIs.
    pub count: u64,
    /// The APIs, by ref.
    pub apis: Vec<UnusableDefinition>,
}

/// One API whose status is neither `parsed` nor `partial`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnusableDefinition {
    /// The API.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The declared title. Catalog text: untrusted.
    #[schema(required)]
    pub title: Option<String>,
    /// The parse status.
    pub status: String,
    /// The detected format.
    pub format: String,
    /// The recorded reason.
    pub reason: String,
}

/// The declared relation types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Relations {
    /// One item per declared relation type and class of stored edge, by type then class.
    /// The types of class `unknown` are the items whose class says so.
    pub stored: Vec<RelationCount>,
    /// The organisation relation types: recognized, never stored as edges, never counted
    /// and never of class `unknown`.
    pub organisation: Vec<String>,
}

/// The stored edges one declared relation type produced in one class.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelationCount {
    /// The relation type, as declared.
    #[serde(rename = "type")]
    pub relation_type: String,
    /// The class of the edges.
    pub class: String,
    /// The number of stored edges that carry this relation type. A pair declared on both
    /// sides is one edge and counts once under each of its two names.
    pub count: u64,
}

/// The findings of one kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FindingKind {
    /// The kind.
    pub kind: String,
    /// The number of findings. Zero for a kind the snapshot records none of.
    pub count: u64,
    /// What applies to every finding of the kind, when something does.
    #[schema(required)]
    pub note: Option<String>,
    /// The findings, by subject then detail.
    pub findings: Vec<FindingEntry>,
}

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FindingEntry {
    /// The entity the finding is about.
    pub subject: String,
    /// What was found.
    pub detail: String,
}

/// Entities that declare no owner or no system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Attributes {
    /// The components, APIs, resources, systems and domains that declare no owner.
    pub without_owner: EntityList,
    /// The components, APIs and resources that declare no system.
    pub without_system: EntityList,
}

/// What one configured type excludes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExcludedType {
    /// The configured type. Matched exactly.
    #[serde(rename = "type")]
    pub entity_type: String,
    /// The number of components it excludes. Zero when it matches none.
    pub count: u64,
    /// The excluded components, by ref.
    pub entities: Vec<EntityRef>,
}

/// Every measure, overall, per owner and per system.
///
/// A group holds the counts that are not zero. For every measure the counts of the owner
/// groups sum to `overall`, and so do the counts of the system groups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Breakdown {
    /// The measures, in the order of the report.
    pub measures: Vec<Measure>,
    /// One group per declared owner, by ref, then the entities that declare none, then the
    /// subjects that are not entities of the snapshot.
    pub by_owner: Vec<Group>,
    /// The same, per declared system.
    pub by_system: Vec<Group>,
}

/// One measure: a count of entities, of stored edges (attributed to their source) or of
/// findings (attributed to their subject).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Measure {
    /// The key of the measure in the counts of a group.
    pub id: String,
    /// What the measure counts, in words.
    pub label: String,
    /// The kind, type, status or relation type the measure is about, when it is about one.
    /// May be catalog text: untrusted.
    #[schema(required)]
    pub qualifier: Option<String>,
    /// The count over the whole snapshot.
    pub overall: u64,
    /// The id of the measure this one is a share of, when it is a share.
    #[schema(required)]
    pub share_of: Option<String>,
}

/// Which entities a group holds.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Membership {
    /// The entities that declare the owner or system named by `ref`.
    Declared,
    /// The entities that declare no owner, or no system.
    NoneDeclared,
    /// The subjects of findings that are not entities of the snapshot: their owner and
    /// system are not known.
    OutsideSnapshot,
}

/// The counts of one owner or one system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = CoverageGroup)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Group {
    /// Which entities the group holds.
    pub membership: Membership,
    /// The declared owner or system; `null` unless the membership is `declared`.
    #[serde(rename = "ref")]
    #[schema(required)]
    pub group_ref: Option<String>,
    /// The count of each measure that is not zero, by measure id.
    pub counts: BTreeMap<String, u64>,
}
