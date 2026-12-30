//! The what-if document (spec `graph-analytics`, "What-if removal", "What-if edge removal by
//! edge id" and "What-if betweenness recomputed on request"; `docs/explanation/architecture.md` §6):
//! what the declared dependency graph says once some nodes and edges are taken out of an
//! in-memory copy of its projection.
//!
//! The removal is a mask over the projection. The snapshot is read and never changed, and
//! nothing of a what-if is stored.
//!
//! Wording (`docs/explanation/decisions/0011-upper-bound-wording.md`): declared dependencies are conjunctive,
//! every one is read as required. The document therefore says which nodes **lose a declared
//! dependency**, as an upper bound over declared dependencies, and says nothing of what a
//! node that is not listed can do.
//!
//! # Size
//!
//! One document describes one removal: its lists hold each node, pair or group at most
//! once, so it grows with the snapshot and not with its square. Groups are named by the ids
//! of the targets document ([`Group::id_of`](super::targets::Group::id_of)) with their
//! sizes; a group that changes carries a [`Sample`] of its members and one of those that
//! have an excluded type. A size counts every member, nodes of an excluded type included.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Envelope;
use super::targets::{LabelId, Sample};

/// The what-if of one snapshot, as `target whatif --format json` prints it.
pub type WhatIfReport = Envelope<WhatIf>;

/// What was asked: the removal, as it was read.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WhatIfQuery {
    /// The nodes to remove, by ref, in lower case, sorted.
    pub remove: Vec<String>,
    /// The dependency edges to remove, by edge id (`source class target`), sorted.
    pub remove_edges: Vec<String>,
    /// Whether node and edge betweenness are recomputed on the reduced graph.
    pub recompute_betweenness: bool,
}

/// One what-if.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WhatIf {
    /// What was asked.
    pub query: WhatIfQuery,
    /// What the mask removes from the projection.
    pub removed: Removed,
    /// The nodes that lose a declared dependency.
    pub impact: Impact,
    /// The change in the islands of the declared graph, direction dropped.
    pub islands: GroupChanges,
    /// The change in the reported cycles.
    pub cycles: GroupChanges,
    /// The remaining targets whose blast radius count changes, by decrease descending, then
    /// ref.
    pub blast_radius: BlastRadiusChanges,
    /// The labels the remaining targets and dependency edges gain and lose.
    pub labels: LabelChanges,
    /// The betweenness, when it was asked.
    pub betweenness: BetweennessChanges,
}

/// What the mask removes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Removed {
    /// The removed nodes, by ref.
    pub nodes: Vec<RemovedNode>,
    /// The removed dependency edges, by id.
    pub edges: Vec<RemovedEdge>,
    /// The number of dependency edges that go with the removed nodes: every edge of D with
    /// a removed node as an end.
    pub edges_of_removed_nodes: u64,
}

/// One removed node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemovedNode {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The kind, in lower case.
    pub kind: String,
    /// Whether the node has an excluded type: in the projection as pass-through, never a
    /// target and in no count.
    pub excluded_type: bool,
}

/// One removed dependency edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemovedEdge {
    /// The edge id.
    pub id: String,
    /// The node that requires the other, by ref.
    pub source: String,
    /// The class of the edge.
    pub class: String,
    /// The node that is required, by ref.
    pub target: String,
    /// Whether another declared edge, of another class, still joins the same source to the
    /// same target in the reduced graph.
    pub pair_still_joined: bool,
}

/// The nodes that lose a declared dependency. Nodes of an excluded type are in no list and
/// in no count but `through_excluded_type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = WhatIfImpact)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Impact {
    /// What the lists are: an upper bound over declared dependencies.
    pub qualifier: String,
    /// The number of nodes that lose a declared dependency, directly or transitively.
    pub count: u64,
    /// The nodes that lose a declared dependency directly: they require a removed node, or
    /// are the source of a removed edge. By ref.
    pub direct: Vec<String>,
    /// The nodes that lose a declared dependency transitively: they are not in `direct`
    /// and reach, through declared dependencies, a node that loses one directly. By ref.
    pub transitive: Vec<String>,
    /// `direct` and `transitive` together, counted by kind.
    pub by_kind: BTreeMap<String, u64>,
    /// Counted by declared system. A node that declares none is in `undeclared_system`.
    pub by_system: BTreeMap<String, u64>,
    /// Counted by the domain the system declares.
    pub by_domain: BTreeMap<String, u64>,
    /// Counted by declared owner. A node that declares none is in `undeclared_owner`.
    pub by_owner: BTreeMap<String, u64>,
    /// The nodes of `direct` and `transitive` that declare no system.
    pub undeclared_system: u64,
    /// The nodes of `direct` and `transitive` that declare no owner.
    pub undeclared_owner: u64,
    /// The nodes of an excluded type that lose a declared dependency, directly or
    /// transitively: dependency chains cross them. By ref.
    pub through_excluded_type: Vec<String>,
    /// The multi-provider APIs among `direct` and `transitive`, by ref: each of their
    /// provision edges is read as required.
    pub through_multi_provider_api: Vec<String>,
}

/// A group named by its id, with its size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupSize {
    /// The id of the group: its kind, a colon, and its smallest member ref.
    pub id: String,
    /// The number of members, nodes of an excluded type included.
    pub size: u64,
    /// How many of those members have an excluded type: in the projection as pass-through,
    /// members of the group, never targets.
    pub excluded_type_members: u64,
}

/// The change in the groups of one kind: islands, or cycles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupChanges {
    /// The number of groups before the removal.
    pub before: u64,
    /// The number of groups in the reduced graph.
    pub after: u64,
    /// The groups the removal changes, by id. A group that keeps all its members is not
    /// listed.
    pub changed: Vec<GroupChange>,
}

/// One group the removal changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupChange {
    /// The group before the removal.
    pub before: GroupSize,
    /// The first members of the group before the removal, with their total, nodes of an
    /// excluded type included.
    pub members: Sample,
    /// The members of the group before the removal that have an excluded type, by ref: their
    /// number and the first ones. Each is also in `members`.
    pub excluded_type_members: Sample,
    /// The number of its members that are removed.
    pub removed_members: u64,
    /// The groups of the reduced graph that hold its remaining members, by size descending
    /// and then id. Empty when the group is gone: no remaining member is in a group of the
    /// kind.
    pub after: Vec<GroupSize>,
    /// Whether the group is gone.
    pub gone: bool,
}

/// The blast radius counts the removal changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlastRadiusChanges {
    /// What each count is: an upper bound over declared dependencies.
    pub qualifier: String,
    /// The remaining targets whose count changes, by decrease descending, then ref.
    pub changed: Vec<CountChange>,
}

/// One count, before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountChange {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The count before the removal.
    pub before: u64,
    /// The count in the reduced graph.
    pub after: u64,
}

/// The labels gained and lost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelChanges {
    /// The labels that were compared, in the order of the identifiers. `transit-point`
    /// reads the betweenness: it is compared only when the betweenness is recomputed.
    pub compared: Vec<LabelId>,
    /// The remaining targets whose labels change, by ref.
    pub targets: Vec<TargetLabelChange>,
    /// The remaining dependency edges whose labels change, one per `(source, target)` pair,
    /// by source and then target.
    pub edges: Vec<EdgeLabelChange>,
}

/// The labels one target gains and loses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetLabelChange {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The labels it carries in the reduced graph and not before.
    pub gained: Vec<LabelId>,
    /// The labels it carried before and not in the reduced graph.
    pub lost: Vec<LabelId>,
}

/// The labels one dependency edge gains and loses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeLabelChange {
    /// The node that requires the other, by ref.
    pub source: String,
    /// The node that is required, by ref.
    pub target: String,
    /// The labels the pair carries in the reduced graph and not before.
    pub gained: Vec<LabelId>,
    /// The labels the pair carried before and not in the reduced graph.
    pub lost: Vec<LabelId>,
}

/// The betweenness of a what-if. Without `recomputed`, the document holds no betweenness
/// value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BetweennessChanges {
    /// Whether the betweenness was recomputed on the reduced graph.
    pub recomputed: bool,
    /// What that means, in words.
    pub note: String,
    /// The targets whose rounded betweenness changes, removed ones included, by ref. Empty
    /// when not recomputed.
    pub nodes: Vec<NodeScoreChange>,
    /// The `(source, target)` pairs whose rounded edge betweenness changes, removed ones
    /// included, by source and then target. Empty when not recomputed.
    pub edges: Vec<EdgeScoreChange>,
}

/// The betweenness of one node, before and after.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NodeScoreChange {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The normalized value before the removal, rounded to 12 significant digits.
    pub before: f64,
    /// The normalized value in the reduced graph. Absent for a removed node.
    #[schema(required)]
    pub after: Option<f64>,
}

/// The edge betweenness of one `(source, target)` pair, before and after.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeScoreChange {
    /// The node that requires the other, by ref.
    pub source: String,
    /// The node that is required, by ref.
    pub target: String,
    /// The ids of the class edges of the pair before the removal.
    pub edge_ids: Vec<String>,
    /// The normalized value before the removal, rounded to 12 significant digits.
    pub before: f64,
    /// The normalized value in the reduced graph. Absent when no edge joins the pair any
    /// more.
    #[schema(required)]
    pub after: Option<f64>,
}
