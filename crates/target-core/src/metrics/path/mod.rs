//! Reachability and the shortest dependency path: whether one node requires another along
//! declared dependencies, and through which nodes and edges.
//!
//! # Definition
//!
//! A path from `from` to `to` follows the edges of D-simple with the arrow: `from` requires
//! every node of it, `to` last. It is never read against the arrow and never on U: when no
//! such chain is declared the answer is [`PathAnswer::NoDeclaredPath`], whatever joins the
//! two nodes otherwise.
//!
//! The path returned is a shortest one, in edges. Among shortest paths of the same length
//! it is the smallest when the node ids are compared in path order: the first node where
//! two paths differ decides. Nothing here says anything of the other chains: declared
//! dependencies are all required, and a second chain is one more requirement.
//!
//! A masked node (`docs/explanation/decisions/0010-excluded-types-pass-through.md`) is crossed, counts as a
//! hop, and is shown in the path with [`PathNode::excluded_type`] set. It is not an end of a
//! path: asking for one is a [`PathError::ExcludedType`].
//!
//! # Cost
//!
//! `O(n + m)` time and `O(n)` memory: one breadth-first traversal against the arrow from
//! `to`, stopped when it meets `from`, then one walk down the distances. Loops only.

use thiserror::Error;

use crate::projection::{NodeIx, PairIx, Projection};

#[cfg(test)]
mod tests;

/// What an answer without a path says, in every output.
pub const NO_DECLARED_PATH: &str = "no declared dependency path";

/// Why a path cannot be asked for.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PathError {
    /// The id is not a node of the dependency projection: the snapshot does not hold it, or
    /// it holds it with a kind that D does not (a Group, a System, a Domain).
    #[error("{id} is not in the dependency projection")]
    NotInProjection {
        /// The id asked for.
        id: String,
    },
    /// The node has an excluded type: paths cross it, and none starts or ends at it.
    #[error("{id} has an excluded type: a dependency path can cross it, not start or end at it")]
    ExcludedType {
        /// The id asked for.
        id: String,
    },
}

/// A node of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathNode {
    /// The node.
    pub node: NodeIx,
    /// Whether the node is masked: it has an excluded type and the path only crosses it.
    pub excluded_type: bool,
}

/// One shortest dependency path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyPath {
    /// The nodes, from the one that requires to the one required. Never empty; one node
    /// when the two ends are the same node.
    pub nodes: Vec<PathNode>,
    /// The edges of D-simple between each node and the next: one less than the nodes.
    pub hops: Vec<PairIx>,
}

impl DependencyPath {
    /// The length of the path, in edges of D-simple.
    #[must_use]
    pub fn len(&self) -> usize {
        self.hops.len()
    }

    /// Whether the path has no edge: its two ends are the same node.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hops.is_empty()
    }

    /// The ids of the nodes, in path order.
    pub fn node_ids<'a>(&'a self, projection: &'a Projection) -> impl Iterator<Item = &'a str> {
        self.nodes
            .iter()
            .map(|step| projection.node(step.node).id.as_str())
    }

    /// The ids of the D edges, in path order. A hop that merges several classes gives each
    /// of its edges, in the order of their ids.
    pub fn edge_ids<'a>(&'a self, projection: &'a Projection) -> impl Iterator<Item = &'a str> {
        self.hops.iter().flat_map(|&hop| projection.edge_ids(hop))
    }
}

/// Whether `from` reaches `to`, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathAnswer {
    /// `from` requires `to` along this path.
    Path(DependencyPath),
    /// No chain of declared dependencies leads from `from` to `to`
    /// ([`NO_DECLARED_PATH`]). Not an error: both nodes are in the projection.
    NoDeclaredPath,
}

impl PathAnswer {
    /// Whether `from` reaches `to`.
    #[must_use]
    pub const fn is_reachable(&self) -> bool {
        matches!(self, Self::Path(_))
    }

    /// The path, when there is one.
    #[must_use]
    pub const fn path(&self) -> Option<&DependencyPath> {
        match self {
            Self::Path(path) => Some(path),
            Self::NoDeclaredPath => None,
        }
    }
}

const UNSEEN: usize = usize::MAX;

/// The shortest dependency path from the node `from` to the node `to` of `projection`.
///
/// # Errors
///
/// [`PathError::NotInProjection`] when an id is not a node of the projection, and
/// [`PathError::ExcludedType`] when it is a masked node; `from` is checked first.
pub fn shortest_path(
    projection: &Projection,
    from: &str,
    to: &str,
) -> Result<PathAnswer, PathError> {
    let from = endpoint(projection, from)?;
    let to = endpoint(projection, to)?;

    // The distance of every node to `to`, against the arrow, until `from` is met: every
    // node nearer to `to` than `from` has its distance by then.
    let mut distance = vec![UNSEEN; projection.node_count()];
    distance[to.0] = 0;
    let mut reached = vec![to];
    let mut next = 0;
    while distance[from.0] == UNSEEN {
        let Some(&node) = reached.get(next) else {
            return Ok(PathAnswer::NoDeclaredPath);
        };
        next += 1;
        for dependent in projection.dependents(node) {
            if distance[dependent.0] == UNSEEN {
                distance[dependent.0] = distance[node.0] + 1;
                reached.push(dependent);
            }
        }
    }

    // Down the distances. The edges that leave a node are in the order of their targets,
    // which is the order of the ids: the first that gets nearer is the smallest next node.
    let mut nodes = vec![step(projection, from)];
    let mut hops = Vec::with_capacity(distance[from.0]);
    let mut current = from;
    while current != to {
        let nearer = distance[current.0] - 1;
        let Some(&hop) = projection
            .outgoing(current)
            .iter()
            .find(|&&pair| distance[projection.pair(pair).target.0] == nearer)
        else {
            // Unreachable: a node at a distance has an edge to a node one nearer.
            return Ok(PathAnswer::NoDeclaredPath);
        };
        current = projection.pair(hop).target;
        hops.push(hop);
        nodes.push(step(projection, current));
    }
    Ok(PathAnswer::Path(DependencyPath { nodes, hops }))
}

fn endpoint(projection: &Projection, id: &str) -> Result<NodeIx, PathError> {
    let ix = projection
        .index_of(id)
        .ok_or_else(|| PathError::NotInProjection { id: id.to_owned() })?;
    if projection.is_masked(ix) {
        return Err(PathError::ExcludedType { id: id.to_owned() });
    }
    Ok(ix)
}

fn step(projection: &Projection, node: NodeIx) -> PathNode {
    PathNode {
        node,
        excluded_type: projection.is_masked(node),
    }
}
