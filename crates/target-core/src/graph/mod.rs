//! The graph queries (spec `http-api`, "Neighborhood cap and truncation marker", "Dependency
//! path endpoint" and "Overview aggregated by system and domain"): what the Topology
//! Explorer draws. Each reads the projection D of an [`Analysis`] and computes no metric.
//!
//! # Neighbourhood
//!
//! [`neighborhood`] returns the nodes within `depth` edges of a centre, in one direction or
//! both, and the dependency edges of the asked classes between them: at most `limit`
//! elements, nodes plus edges. The expansion is breadth-first, level by level, the nodes of
//! a level in the order of their ids, the edges of a node with the arrow first and each in
//! the order of the ids of their other end. It stops at the first edge that does not fit.
//! Nothing is cut silently: every returned node says how many of its neighbours are not
//! returned, and the response says whether anything was left out and why.
//!
//! A node of an excluded type is returned and marked: dependency chains cross it.
//!
//! ## Cost
//!
//! The expansion reads the edges of the nodes it expands and stops at the limit; the count
//! of the hidden neighbours then reads the edges of each returned node once. The work is
//! at most twice the number of edge ends at the returned nodes, whatever the size of the
//! graph, and no structure of the size of the graph is built. The neighbourhood beyond the
//! limit is not visited: its size is not known and not stated.
//!
//! # Path
//!
//! [`path`] is the shortest dependency path of [`crate::metrics::path`], as a document. When
//! none is declared it says so and says nothing else: never the other direction.
//!
//! # Overview
//!
//! [`overview`] counts the unmasked nodes by system and by domain, and the dependency edges
//! between two different groups. Loops only, `O(n + m)`.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::analysis::Analysis;
use crate::dto::graph::{
    Aggregation, Direction, ElementCount, GraphEdge, GraphNode, GroupCount, GroupEdge,
    NOT_DECLARED, Neighborhood, NeighborhoodQuery, Overview, PathResult, PathStep, TruncatedBy,
};
use crate::metrics::path::{NO_DECLARED_PATH, PathAnswer, PathError, shortest_path};
use crate::model::{EdgeClass, Node, Snapshot};
use crate::normalize::normalized_ref;
use crate::projection::{DEPENDENCY_CLASSES, EdgeIx, NodeIx, NodeKind, PairIx, Projection};

#[cfg(test)]
mod tests;

/// The greatest depth of a neighbourhood (`docs/explanation/architecture.md` §7).
pub const MAX_DEPTH: u32 = 3;

/// The most elements, nodes plus edges, of a neighbourhood (`docs/explanation/architecture.md` §7).
pub const MAX_ELEMENTS: usize = 500;

/// A neighbourhood, as it is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeighborhoodRequest {
    /// The centre, by ref. Read in any case; the namespace `default` may be left out.
    pub center: String,
    /// How many edges away the neighbourhood goes: 1 to [`MAX_DEPTH`].
    pub depth: u32,
    /// Which way it is expanded.
    pub direction: Direction,
    /// The classes of the dependency edges followed. Empty: every dependency class.
    pub classes: BTreeSet<EdgeClass>,
    /// The most elements returned. Read as at least 1, the centre, and at most
    /// [`MAX_ELEMENTS`].
    pub limit: usize,
}

/// Why a graph query was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GraphError {
    /// The ref names no entity of the snapshot.
    #[error("not found: `{0}` is not an entity of the snapshot")]
    NotFound(String),
    /// The ref names an entity that is not a node of the dependency projection.
    #[error(
        "invalid: `{id}` is a {kind}, and a {kind} is not in the dependency projection: only \
         a Component, an API or a Resource is"
    )]
    OutsideProjection {
        /// The ref.
        id: String,
        /// The kind of the entity, as people write it.
        kind: String,
    },
    /// The ref names a node of an excluded type where one cannot be asked for.
    #[error(
        "invalid: `{0}` has an excluded type: a dependency path can cross it, not start or end at it"
    )]
    ExcludedType(String),
    /// The depth is not between 1 and [`MAX_DEPTH`].
    #[error("invalid: a depth of {0} was asked and it is between 1 and {MAX_DEPTH}")]
    Depth(u32),
    /// A class that is not a dependency class was asked.
    #[error("invalid: `{0}` is not a class of dependency edges")]
    Class(EdgeClass),
}

impl GraphError {
    /// Whether the ref names nothing the snapshot holds (`404` over HTTP). Every other
    /// refusal is an invalid request (`400`).
    #[must_use]
    pub const fn is_not_found(&self) -> bool {
        matches!(self, Self::NotFound(_))
    }
}

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

const fn kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Api => "api",
        NodeKind::Component => "component",
        NodeKind::Resource => "resource",
    }
}

/// The kind of an entity as people write it: `Group`, `API`.
fn kind_text(kind: &str) -> String {
    if kind == "api" {
        return "API".to_owned();
    }
    let mut letters = kind.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The record of a node. The nodes of a snapshot are in the order of their ids.
fn node_record<'a>(snapshot: &'a Snapshot, id: &str) -> Option<&'a Node> {
    let nodes = &snapshot.content.nodes;
    nodes
        .binary_search_by(|node| node.id.as_str().cmp(id))
        .ok()
        .and_then(|position| nodes.get(position))
}

/// A ref as a person writes it, made a node id: in lower case, the namespace `default` made
/// explicit.
#[must_use]
pub fn node_id(written: &str) -> String {
    normalized_ref(written).unwrap_or_else(|| written.trim().to_lowercase())
}

/// The node of D a ref names.
fn resolve(
    snapshot: &Snapshot,
    projection: &Projection,
    written: &str,
) -> Result<NodeIx, GraphError> {
    let id = node_id(written);
    projection.index_of(&id).ok_or_else(|| {
        node_record(snapshot, &id).map_or_else(
            || GraphError::NotFound(id.clone()),
            |node| GraphError::OutsideProjection {
                id: id.clone(),
                kind: kind_text(&node.kind),
            },
        )
    })
}

/// The name of a node the content does not describe: what follows the namespace in its id.
fn name_of(id: &str) -> &str {
    id.rsplit_once('/').map_or(id, |(_, name)| name)
}

/// What a neighbourhood cost: the number of edge ends read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Work(pub usize);

/// The traversal of one neighbourhood.
struct Expansion<'a> {
    projection: &'a Projection,
    direction: Direction,
    classes: &'a BTreeSet<EdgeClass>,
}

impl Expansion<'_> {
    /// The edges of `node` in the asked direction, with the node at their other end: those
    /// that leave it first, then those that enter it.
    fn adjacent(&self, node: NodeIx) -> impl Iterator<Item = (NodeIx, PairIx)> + '_ {
        let projection = self.projection;
        let with_the_arrow: &[PairIx] = match self.direction {
            Direction::Dependents => &[],
            Direction::Dependencies | Direction::Both => projection.outgoing(node),
        };
        let against_the_arrow: &[PairIx] = match self.direction {
            Direction::Dependencies => &[],
            Direction::Dependents | Direction::Both => projection.incoming(node),
        };
        with_the_arrow
            .iter()
            .map(|&pair| (projection.pair(pair).target, pair))
            .chain(
                against_the_arrow
                    .iter()
                    .map(|&pair| (projection.pair(pair).source, pair)),
            )
    }

    /// The D edges of a pair that have an asked class.
    fn asked(&self, pair: PairIx) -> impl Iterator<Item = EdgeIx> + '_ {
        self.projection
            .pair(pair)
            .edges
            .iter()
            .copied()
            .filter(|&edge| self.classes.contains(&self.projection.edge(edge).class))
    }
}

/// The neighbourhood of a node of `snapshot`, read from `analysis`, the analysis of that
/// snapshot, and what it cost.
///
/// # Errors
///
/// [`GraphError::Depth`] and [`GraphError::Class`] for a request that cannot be read;
/// [`GraphError::NotFound`] when the snapshot holds no such entity and
/// [`GraphError::OutsideProjection`] when it holds one that is not a node of D.
pub fn neighborhood(
    snapshot: &Snapshot,
    analysis: &Analysis,
    request: &NeighborhoodRequest,
) -> Result<(Neighborhood, Work), GraphError> {
    if !(1..=MAX_DEPTH).contains(&request.depth) {
        return Err(GraphError::Depth(request.depth));
    }
    if let Some(&class) = request
        .classes
        .iter()
        .find(|class| !DEPENDENCY_CLASSES.contains(class))
    {
        return Err(GraphError::Class(class));
    }
    let projection = analysis.projection();
    let center = resolve(snapshot, projection, &request.center)?;
    let classes: BTreeSet<EdgeClass> = if request.classes.is_empty() {
        DEPENDENCY_CLASSES.into_iter().collect()
    } else {
        request.classes.clone()
    };
    let limit = request.limit.clamp(1, MAX_ELEMENTS);
    let expansion = Expansion {
        projection,
        direction: request.direction,
        classes: &classes,
    };
    let mut work = 0_usize;

    // Breadth-first, level by level, until the first edge that does not fit.
    let mut distance: BTreeMap<NodeIx, u32> = BTreeMap::from([(center, 0)]);
    let mut edges: BTreeSet<EdgeIx> = BTreeSet::new();
    let mut level = vec![center];
    let mut stopped_by_limit = false;
    'levels: for reached in 1..=request.depth {
        let mut next = BTreeSet::new();
        for &node in &level {
            for (neighbour, pair) in expansion.adjacent(node) {
                work += 1;
                let new_edges: Vec<EdgeIx> = expansion
                    .asked(pair)
                    .filter(|edge| !edges.contains(edge))
                    .collect();
                // No edge of an asked class, or every one of them already followed from the
                // other end.
                if new_edges.is_empty() {
                    continue;
                }
                let known = distance.contains_key(&neighbour);
                let cost = new_edges.len() + usize::from(!known);
                if distance.len() + edges.len() + cost > limit {
                    stopped_by_limit = true;
                    break 'levels;
                }
                if !known {
                    distance.insert(neighbour, reached);
                    next.insert(neighbour);
                }
                edges.extend(new_edges);
            }
        }
        if next.is_empty() {
            break;
        }
        level = next.into_iter().collect();
    }

    // What each returned node has that is not returned, and the edges between two returned
    // nodes the expansion did not follow: those of the last level.
    let mut hidden: BTreeMap<NodeIx, u64> = BTreeMap::new();
    let mut between: BTreeSet<EdgeIx> = BTreeSet::new();
    for &node in distance.keys() {
        let mut not_returned = BTreeSet::new();
        for (neighbour, pair) in expansion.adjacent(node) {
            work += 1;
            if distance.contains_key(&neighbour) {
                between.extend(expansion.asked(pair).filter(|edge| !edges.contains(edge)));
            } else if expansion.asked(pair).next().is_some() {
                not_returned.insert(neighbour);
            }
        }
        hidden.insert(node, count(not_returned.len()));
    }
    let mut hidden_edges = 0;
    for edge in between {
        if distance.len() + edges.len() < limit {
            edges.insert(edge);
        } else {
            hidden_edges += 1;
        }
    }

    let mut truncated_by = Vec::new();
    if distance
        .iter()
        .any(|(node, &at)| at == request.depth && hidden.get(node).is_some_and(|&left| left > 0))
    {
        truncated_by.push(TruncatedBy::Depth);
    }
    if stopped_by_limit || hidden_edges > 0 {
        truncated_by.push(TruncatedBy::Limit);
    }
    let truncated = hidden_edges > 0 || hidden.values().any(|&left| left > 0);

    let nodes: Vec<GraphNode> = distance
        .iter()
        .map(|(&ix, &at)| {
            graph_node(
                snapshot,
                analysis,
                ix,
                at,
                hidden.get(&ix).copied().unwrap_or(0),
            )
        })
        .collect();
    let edges: Vec<GraphEdge> = edges
        .iter()
        .map(|&ix| {
            let edge = projection.edge(ix);
            GraphEdge {
                id: edge.id.clone(),
                source: projection.node(edge.source).id.clone(),
                target: projection.node(edge.target).id.clone(),
                class: edge.class,
            }
        })
        .collect();
    Ok((
        Neighborhood {
            query: NeighborhoodQuery {
                center: projection.node(center).id.clone(),
                depth: request.depth,
                direction: request.direction,
                classes: classes.into_iter().collect(),
                limit: count(limit),
            },
            truncated,
            truncated_by: if truncated { truncated_by } else { Vec::new() },
            returned: ElementCount {
                nodes: count(nodes.len()),
                edges: count(edges.len()),
            },
            hidden_edges,
            nodes,
            edges,
        },
        Work(work),
    ))
}

fn graph_node(
    snapshot: &Snapshot,
    analysis: &Analysis,
    ix: NodeIx,
    distance: u32,
    hidden_neighbors: u64,
) -> GraphNode {
    let projection = analysis.projection();
    let projected = projection.node(ix);
    let declared = node_record(snapshot, &projected.id);
    GraphNode {
        entity_ref: projected.id.clone(),
        kind: kind_name(projected.kind).to_owned(),
        entity_type: declared.and_then(|node| node.entity_type.clone()),
        name: declared.map_or_else(
            || name_of(&projected.id).to_owned(),
            |node| node.name.clone(),
        ),
        title: declared.and_then(|node| node.title.clone()),
        owner: analysis.attributes().owner(ix).map(str::to_owned),
        system: analysis.attributes().system(ix).map(str::to_owned),
        domain: analysis.attributes().domain(ix).map(str::to_owned),
        excluded_type: projected.masked,
        platform: analysis.config().platform_entities.contains(&projected.id),
        labels: analysis
            .node(ix)
            .map(|node| node.labels.iter().map(|label| label.id).collect())
            .unwrap_or_default(),
        distance,
        hidden_neighbors,
    }
}

/// The shortest dependency path from one node of `snapshot` to another: `from` requires
/// `to` along it.
///
/// # Errors
///
/// [`GraphError::NotFound`] when the snapshot holds no such entity,
/// [`GraphError::OutsideProjection`] when it holds one that is not a node of D, and
/// [`GraphError::ExcludedType`] when it is a node of an excluded type; `from` is read first.
pub fn path(
    snapshot: &Snapshot,
    analysis: &Analysis,
    from: &str,
    to: &str,
) -> Result<PathResult, GraphError> {
    let projection = analysis.projection();
    let from = projection
        .node(resolve(snapshot, projection, from)?)
        .id
        .clone();
    let to = projection
        .node(resolve(snapshot, projection, to)?)
        .id
        .clone();
    let answer = shortest_path(projection, &from, &to).map_err(|error| match error {
        // Both ends were resolved above: only the mask is left to refuse.
        PathError::ExcludedType { id } | PathError::NotInProjection { id } => {
            GraphError::ExcludedType(id)
        }
    })?;
    Ok(match answer {
        PathAnswer::Path(found) => PathResult {
            from,
            to,
            found: true,
            statement: None,
            length: Some(count(found.len())),
            nodes: Some(
                found
                    .nodes
                    .iter()
                    .map(|step| PathStep {
                        entity_ref: projection.node(step.node).id.clone(),
                        excluded_type: step.excluded_type,
                    })
                    .collect(),
            ),
            edge_ids: Some(found.edge_ids(projection).map(str::to_owned).collect()),
        },
        PathAnswer::NoDeclaredPath => PathResult {
            from,
            to,
            found: false,
            statement: Some(NO_DECLARED_PATH.to_owned()),
            length: None,
            nodes: None,
            edge_ids: None,
        },
    })
}

/// A group of an aggregation: a system or a domain by ref, or `None` for the nodes that
/// declare none.
type GroupKey<'a> = Option<&'a str>;

/// One aggregation in the making: the nodes of each group and the edges between two.
#[derive(Default)]
struct Tally<'a> {
    nodes: BTreeMap<GroupKey<'a>, u64>,
    edges: BTreeMap<(GroupKey<'a>, GroupKey<'a>), u64>,
}

impl Tally<'_> {
    fn aggregation(self) -> Aggregation {
        // `None` sorts first in a map: the group that declares none is moved last.
        let last = |group: &GroupKey| group.is_none();
        let mut groups: Vec<(GroupKey, u64)> = self.nodes.into_iter().collect();
        groups.sort_by_key(|(group, _)| (last(group), *group));
        let mut edges: Vec<((GroupKey, GroupKey), u64)> = self.edges.into_iter().collect();
        edges.sort_by_key(|((source, target), _)| (last(source), *source, last(target), *target));
        Aggregation {
            groups: groups
                .into_iter()
                .map(|(group, nodes)| GroupCount {
                    group_ref: group.map(str::to_owned),
                    label: group.unwrap_or(NOT_DECLARED).to_owned(),
                    nodes,
                })
                .collect(),
            edges: edges
                .into_iter()
                .map(|((source, target), edges)| GroupEdge {
                    source: source.map(str::to_owned),
                    target: target.map(str::to_owned),
                    edges,
                })
                .collect(),
        }
    }
}

/// The dependency projection of `analysis`, aggregated by system and by domain. A node that
/// declares no system, or whose system declares no domain, is in a group of its own, named
/// [`NOT_DECLARED`]. Nodes of an excluded type and the edges at them are left out and
/// counted.
#[must_use]
pub fn overview(analysis: &Analysis) -> Overview {
    let projection = analysis.projection();
    let attributes = analysis.attributes();
    let (mut by_system, mut by_domain) = (Tally::default(), Tally::default());
    for ix in projection.node_indices() {
        if projection.is_masked(ix) {
            continue;
        }
        *by_system.nodes.entry(attributes.system(ix)).or_default() += 1;
        *by_domain.nodes.entry(attributes.domain(ix)).or_default() += 1;
    }
    let mut excluded_edges = 0;
    for edge in projection.edges() {
        if projection.is_masked(edge.source) || projection.is_masked(edge.target) {
            excluded_edges += 1;
            continue;
        }
        let systems = (
            attributes.system(edge.source),
            attributes.system(edge.target),
        );
        if systems.0 != systems.1 {
            *by_system.edges.entry(systems).or_default() += 1;
        }
        let domains = (
            attributes.domain(edge.source),
            attributes.domain(edge.target),
        );
        if domains.0 != domains.1 {
            *by_domain.edges.entry(domains).or_default() += 1;
        }
    }
    Overview {
        by_system: by_system.aggregation(),
        by_domain: by_domain.aggregation(),
        excluded_nodes: count(projection.masked_count()),
        excluded_edges,
    }
}
