//! The graph queries of the HTTP service (spec `http-api`, "Neighborhood cap and truncation
//! marker", "Dependency path endpoint" and "Overview aggregated by system and domain"): a
//! bounded neighbourhood of one node, the shortest dependency path between two, and the
//! dependency projection aggregated by system and by domain.
//!
//! All three read D, the dependency projection. An edge goes from the node that requires to
//! the node that is required. Ownership and containment are attributes of a node here, never
//! an edge.

use serde::{Deserialize, Serialize};

use super::targets::LabelId;
use crate::model::EdgeClass;

/// What the group of the nodes that declare no system, or whose system declares no domain,
/// is called.
pub const NOT_DECLARED: &str = "not declared";

/// Which way a neighbourhood is expanded from a node.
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
pub enum Direction {
    /// Toward what requires the node: against the arrows.
    Dependents,
    /// Toward what the node requires: with the arrows.
    Dependencies,
    /// Both ways.
    Both,
}

impl Direction {
    /// Every direction.
    pub const ALL: [Self; 3] = [Self::Dependents, Self::Dependencies, Self::Both];

    /// The identifier, as a request and a response write it.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Dependents => "dependents",
            Self::Dependencies => "dependencies",
            Self::Both => "both",
        }
    }

    /// The direction of this identifier.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|direction| direction.id() == id)
    }
}

/// What was asked of a neighbourhood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NeighborhoodQuery {
    /// The node the neighbourhood is taken around, by ref.
    #[serde(rename = "ref")]
    pub center: String,
    /// How many edges away from the centre the neighbourhood goes.
    pub depth: u32,
    /// Which way it is expanded.
    pub direction: Direction,
    /// The classes of the dependency edges followed and returned, in order.
    pub classes: Vec<EdgeClass>,
    /// The most elements, nodes plus edges, a response holds.
    pub limit: u64,
}

/// Why a neighbourhood leaves something out.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum TruncatedBy {
    /// A node at the asked depth has neighbours further away.
    Depth,
    /// The limit on the elements stopped the expansion, or left an edge out.
    Limit,
}

/// A number of nodes and of edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElementCount {
    /// The nodes.
    pub nodes: u64,
    /// The edges.
    pub edges: u64,
}

/// The neighbourhood of one node of D: the nodes within `depth` edges of it in the asked
/// direction, and the dependency edges of the asked classes between them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Neighborhood {
    /// What was asked.
    pub query: NeighborhoodQuery,
    /// Whether the response leaves out a neighbour of a node it returns, or an edge between
    /// two nodes it returns. When true the response is partial and must be shown as such.
    pub truncated: bool,
    /// Why, in order. Empty when `truncated` is false.
    pub truncated_by: Vec<TruncatedBy>,
    /// The numbers of nodes and of edges returned: the lengths of `nodes` and `edges`.
    /// Together they are at most `query.limit`.
    pub returned: ElementCount,
    /// The number of dependency edges of the asked classes between two returned nodes that
    /// the limit left out.
    pub hidden_edges: u64,
    /// The nodes, by ref. The centre is one of them.
    pub nodes: Vec<GraphNode>,
    /// The dependency edges, by id.
    pub edges: Vec<GraphEdge>,
}

/// One node of a neighbourhood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GraphNode {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The kind, in lower case.
    pub kind: String,
    /// The declared type. Catalog text: untrusted.
    #[serde(rename = "type")]
    #[schema(required)]
    pub entity_type: Option<String>,
    /// The name, in its original case.
    pub name: String,
    /// The declared title. Catalog text: untrusted.
    #[schema(required)]
    pub title: Option<String>,
    /// The declared owner, by ref. An attribute: never an edge.
    #[schema(required)]
    pub owner: Option<String>,
    /// The declared system, by ref. An attribute: never an edge.
    #[schema(required)]
    pub system: Option<String>,
    /// The domain the system declares, by ref.
    #[schema(required)]
    pub domain: Option<String>,
    /// Whether the node has an excluded type: it is crossed by dependency chains, and it is
    /// never a target and carries no label.
    pub excluded_type: bool,
    /// Whether the operator marked the entity as a platform entity.
    pub platform: bool,
    /// The identifiers of the labels the node carries, in order.
    pub labels: Vec<LabelId>,
    /// The number of edges between the centre and the node, in the asked direction.
    pub distance: u32,
    /// The number of distinct nodes joined to this one by a dependency edge of the asked
    /// classes, in the asked direction, that the response does not return.
    pub hidden_neighbors: u64,
}

/// One dependency edge of a neighbourhood: `source` requires `target`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GraphEdge {
    /// The edge id: `source class target`.
    pub id: String,
    /// The node that requires the other, by ref.
    pub source: String,
    /// The node that is required, by ref.
    pub target: String,
    /// The class of the edge.
    pub class: EdgeClass,
}

/// Whether one node requires another along declared dependencies, and through what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathResult {
    /// The node the path starts from: the one that requires.
    pub from: String,
    /// The node the path ends at: the one required.
    pub to: String,
    /// Whether `from` requires `to` along a chain of declared dependencies.
    pub found: bool,
    /// When no such chain is declared: "no declared dependency path". Nothing is said of
    /// the other direction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub statement: Option<String>,
    /// The number of dependency edges of the path. Absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub length: Option<u64>,
    /// The nodes of a shortest path, from `from` to `to`. Absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub nodes: Option<Vec<PathStep>>,
    /// The ids of the dependency edges of the path, in path order; where two nodes are
    /// joined by several classes, each of their edges. Absent when there is no path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub edge_ids: Option<Vec<String>>,
}

/// One node of a path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathStep {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// Whether the node has an excluded type: the path crosses it.
    pub excluded_type: bool,
}

/// The dependency projection aggregated twice: by system and by domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Overview {
    /// The nodes by declared system, and the dependency edges between systems.
    pub by_system: Aggregation,
    /// The nodes by the domain their system declares, and the dependency edges between
    /// domains.
    pub by_domain: Aggregation,
    /// The number of nodes of an excluded type: in no group.
    pub excluded_nodes: u64,
    /// The number of dependency edges with an end of an excluded type: in no count.
    pub excluded_edges: u64,
}

/// One aggregation of the dependency projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Aggregation {
    /// The groups, by ref; the group of the nodes that declare none comes last, when it has
    /// a node.
    pub groups: Vec<GroupCount>,
    /// For each ordered pair of different groups joined by a dependency edge, the number of
    /// such edges, by source then target.
    pub edges: Vec<GroupEdge>,
}

/// The nodes of one group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupCount {
    /// The system or the domain, by ref; `null` for the group of the nodes that declare
    /// none.
    #[serde(rename = "ref")]
    #[schema(required)]
    pub group_ref: Option<String>,
    /// The ref again, or "not declared".
    pub label: String,
    /// The number of nodes of the group, nodes of an excluded type left out.
    pub nodes: u64,
}

/// The dependency edges from the nodes of one group to the nodes of another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupEdge {
    /// The group whose nodes require, by ref; `null` for the group that declares none.
    #[schema(required)]
    pub source: Option<String>,
    /// The group whose nodes are required, by ref; `null` for the group that declares none.
    #[schema(required)]
    pub target: Option<String>,
    /// The number of dependency edges, each class edge counted once.
    pub edges: u64,
}
