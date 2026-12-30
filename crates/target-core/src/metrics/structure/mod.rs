//! Dependency depth, cycles, islands, articulation points and bridges: the shape of the
//! declared graph as a whole.
//!
//! | Metric | Read on | Is |
//! |---|---|---|
//! | depth | D-simple | `above`, the longest chain of dependents that ends at the node, and `below`, the longest chain of dependencies that starts at it, in edges |
//! | cycles | D-simple | the strongly connected components of more than one node |
//! | islands | U | the connected components: the disconnected parts of the declared catalog |
//! | articulation points | U | the nodes whose removal splits their island |
//! | bridges | U | the edges whose removal splits their island |
//!
//! Depth and cycles say how declared dependencies chain. Islands, articulation points and
//! bridges say which nodes are joined, in U, where direction is dropped: they say nothing
//! about what a failure reaches.
//!
//! # Depth
//!
//! D is condensed first: each strongly connected component is one step, whether or not it
//! is reported as a cycle, so every node of a component has the same depth. A hop through a
//! masked node counts (`docs/explanation/decisions/0010-excluded-types-pass-through.md`).
//!
//! # Cycles
//!
//! A strongly connected component of more than one node is a cycle, except the one
//! `docs/explanation/decisions/0014-self-consumption-and-cycles.md` keeps out: exactly one Component and,
//! besides it, only APIs that this Component provides. Those are listed apart, in
//! [`Structure::self_consumptions`]. A masked node can be a member of either.
//!
//! # `separated`
//!
//! U holds the masked nodes, and they count in every size here. For an articulation point
//! or a bridge, the pieces are what its **own** island breaks into once it is removed (the
//! removed node is in no piece; a removed bridge leaves its two ends), and `separated` is
//! the number of nodes outside the largest piece
//! (`docs/explanation/decisions/0015-coupling-labels.md`). Other islands never count.
//!
//! # Cost
//!
//! With `n` nodes and `m` edges, everything here is `O(n + m)` time and memory, the
//! `O(n log n)` of the final orderings aside: one Tarjan pass over D-simple for the
//! components, two passes over the condensation for the depths, one traversal of U for the
//! islands and one depth-first pass over U for the articulation points and the bridges,
//! which also sizes the pieces from the sizes of the subtrees. Every pass is a loop over an
//! explicit stack, never a recursion: a chain of any depth is walked in constant stack.

use crate::projection::{LinkIx, NodeIx, NodeKind, Projection};

#[cfg(test)]
mod tests;

/// The two depths of a node, in edges of the condensation of D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Depth {
    /// The length of the longest chain of dependents that ends at the node.
    pub above: usize,
    /// The length of the longest chain of dependencies that starts at the node.
    pub below: usize,
}

/// A reported cycle: a strongly connected component of D of more than one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    /// The members, masked ones included, in order.
    pub members: Vec<NodeIx>,
    /// Whether a member is an API with several declared providers.
    pub through_multi_provider_api: bool,
}

/// An island: a connected component of U, a disconnected part of the declared catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Island {
    /// The members, masked ones included, in order. Never empty.
    pub members: Vec<NodeIx>,
}

/// A node of U whose removal splits its island.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticulationPoint {
    /// The node. It can be a masked node.
    pub node: NodeIx,
    /// The sizes of the pieces its island breaks into without it, ascending. At least two.
    pub pieces: Vec<usize>,
    /// The number of nodes outside the largest piece.
    pub separated: usize,
}

/// An edge of U whose removal splits its island.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bridge {
    /// The edge of U. [`Projection::link_edge_ids`] gives every D edge between its two
    /// nodes, in both directions and all classes.
    pub link: LinkIx,
    /// The sizes of the two pieces its island breaks into without it, ascending.
    pub pieces: [usize; 2],
    /// The number of nodes outside the largest piece: the size of the smaller one.
    pub separated: usize,
}

/// The shape of one projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure {
    depths: Vec<Depth>,
    masked: Vec<bool>,
    cycles: Vec<Cycle>,
    self_consumptions: Vec<Vec<NodeIx>>,
    islands: Vec<Island>,
    island_of: Vec<usize>,
    articulation_points: Vec<ArticulationPoint>,
    bridges: Vec<Bridge>,
}

impl Structure {
    /// Computes the shape of `projection`.
    #[must_use]
    pub fn compute(projection: &Projection) -> Self {
        let components = strongly_connected(projection);
        let depths = depths(projection, &components);
        let (cycles, self_consumptions) = cycles(projection, &components);
        let (islands, island_of) = islands(projection);
        let (articulation_points, bridges) = cuts(projection, &islands, &island_of);
        Self {
            depths,
            masked: projection.nodes().iter().map(|node| node.masked).collect(),
            cycles,
            self_consumptions,
            islands,
            island_of,
            articulation_points,
            bridges,
        }
    }

    /// The depth of the node at `ix`. `None` for a masked node, which is never a target,
    /// and for an index that is not one of the projection.
    #[must_use]
    pub fn depth(&self, ix: NodeIx) -> Option<Depth> {
        match self.masked.get(ix.0) {
            Some(false) => self.depths.get(ix.0).copied(),
            _ => None,
        }
    }

    /// The reported cycles, in the order of their smallest member.
    #[must_use]
    pub fn cycles(&self) -> &[Cycle] {
        &self.cycles
    }

    /// The strongly connected components of more than one node that are not reported as
    /// cycles: one Component and APIs it provides (ADR 0014). Each as its members in order,
    /// in the order of their smallest member.
    #[must_use]
    pub fn self_consumptions(&self) -> &[Vec<NodeIx>] {
        &self.self_consumptions
    }

    /// The islands, by size descending and then by smallest member.
    #[must_use]
    pub fn islands(&self) -> &[Island] {
        &self.islands
    }

    /// The position in [`Structure::islands`] of the island of the node at `ix`.
    #[must_use]
    pub fn island_of(&self, ix: NodeIx) -> Option<usize> {
        self.island_of.get(ix.0).copied()
    }

    /// Every articulation point of U, in the order of the nodes.
    #[must_use]
    pub fn articulation_points(&self) -> &[ArticulationPoint] {
        &self.articulation_points
    }

    /// Every bridge of U, in the order of the edges of U.
    #[must_use]
    pub fn bridges(&self) -> &[Bridge] {
        &self.bridges
    }
}

const UNSEEN: usize = usize::MAX;

/// The strongly connected components of D-simple.
pub(in crate::metrics) struct Components {
    /// The component of each node.
    pub(in crate::metrics) of: Vec<usize>,
    /// The members of each component, in order. A component comes after every component it
    /// can reach: the list is a reverse topological order of the condensation.
    pub(in crate::metrics) members: Vec<Vec<NodeIx>>,
}

/// Tarjan's algorithm, with the recursion written as a stack of (node, next edge) frames.
pub(in crate::metrics) fn strongly_connected(projection: &Projection) -> Components {
    let count = projection.node_count();
    let mut order = vec![UNSEEN; count];
    let mut low = vec![0; count];
    let mut on_path = vec![false; count];
    let mut path: Vec<NodeIx> = Vec::new();
    let mut frames: Vec<(NodeIx, usize)> = Vec::new();
    let mut of = vec![UNSEEN; count];
    let mut members: Vec<Vec<NodeIx>> = Vec::new();
    let mut next_order = 0;

    for root in projection.node_indices() {
        if order[root.0] != UNSEEN {
            continue;
        }
        frames.push((root, 0));
        while let Some(&(node, position)) = frames.last() {
            if position == 0 {
                order[node.0] = next_order;
                low[node.0] = next_order;
                next_order += 1;
                path.push(node);
                on_path[node.0] = true;
            }
            if let Some(&pair) = projection.outgoing(node).get(position) {
                if let Some(frame) = frames.last_mut() {
                    frame.1 += 1;
                }
                let next = projection.pair(pair).target;
                if order[next.0] == UNSEEN {
                    frames.push((next, 0));
                } else if on_path[next.0] {
                    low[node.0] = low[node.0].min(order[next.0]);
                }
                continue;
            }
            // Every edge of `node` is followed: it leaves the stack of frames.
            frames.pop();
            if let Some(&(parent, _)) = frames.last() {
                low[parent.0] = low[parent.0].min(low[node.0]);
            }
            if low[node.0] == order[node.0] {
                let mut component = Vec::new();
                while let Some(member) = path.pop() {
                    on_path[member.0] = false;
                    of[member.0] = members.len();
                    component.push(member);
                    if member == node {
                        break;
                    }
                }
                component.sort_unstable();
                members.push(component);
            }
        }
    }
    Components { of, members }
}

/// The longest chains of the condensation, in both directions.
fn depths(projection: &Projection, components: &Components) -> Vec<Depth> {
    let mut above = vec![0_usize; components.members.len()];
    let mut below = vec![0_usize; components.members.len()];
    // A component comes after all it can reach: its `below` is final when it is read.
    for (component, members) in components.members.iter().enumerate() {
        for &node in members {
            for required in projection.requirements(node) {
                let other = components.of[required.0];
                if other != component {
                    below[component] = below[component].max(below[other] + 1);
                }
            }
        }
    }
    // And before all that can reach it: backwards, its `above` is final when it is pushed.
    for (component, members) in components.members.iter().enumerate().rev() {
        for &node in members {
            for required in projection.requirements(node) {
                let other = components.of[required.0];
                if other != component {
                    above[other] = above[other].max(above[component] + 1);
                }
            }
        }
    }
    components
        .of
        .iter()
        .map(|&component| Depth {
            above: above[component],
            below: below[component],
        })
        .collect()
}

/// The components of more than one node: the reported cycles, and those ADR 0014 keeps out.
fn cycles(projection: &Projection, components: &Components) -> (Vec<Cycle>, Vec<Vec<NodeIx>>) {
    let mut larger: Vec<&Vec<NodeIx>> = components
        .members
        .iter()
        .filter(|members| members.len() > 1)
        .collect();
    larger.sort_unstable();
    let mut reported = Vec::new();
    let mut kept_out = Vec::new();
    for members in larger {
        if is_self_consumption(projection, members) {
            kept_out.push(members.clone());
        } else {
            reported.push(Cycle {
                members: members.clone(),
                through_multi_provider_api: members
                    .iter()
                    .any(|&member| projection.is_multi_provider_api(member)),
            });
        }
    }
    (reported, kept_out)
}

/// Whether `members` are exactly one Component and, besides it, only APIs it provides.
fn is_self_consumption(projection: &Projection, members: &[NodeIx]) -> bool {
    let mut components = members
        .iter()
        .filter(|&&member| projection.node(member).kind == NodeKind::Component);
    let (Some(&component), None) = (components.next(), components.next()) else {
        return false;
    };
    let provider = &projection.node(component).id;
    members.iter().all(|&member| {
        member == component
            || (projection.node(member).kind == NodeKind::Api
                && projection.declared_providers(member).contains(provider))
    })
}

/// The connected components of U, by size descending then smallest member, and the
/// position of the island of each node.
fn islands(projection: &Projection) -> (Vec<Island>, Vec<usize>) {
    let count = projection.node_count();
    let mut seen = vec![false; count];
    let mut islands = Vec::new();
    for start in projection.node_indices() {
        if seen[start.0] {
            continue;
        }
        seen[start.0] = true;
        let mut members = vec![start];
        let mut head = 0;
        while let Some(&node) = members.get(head) {
            head += 1;
            for &next in projection.neighbours(node) {
                if !seen[next.0] {
                    seen[next.0] = true;
                    members.push(next);
                }
            }
        }
        members.sort_unstable();
        islands.push(Island { members });
    }
    // Found in the order of their smallest member: a stable sort by size keeps it for ties.
    islands.sort_by_key(|island| std::cmp::Reverse(island.members.len()));
    let mut island_of = vec![0; count];
    for (position, island) in islands.iter().enumerate() {
        for member in &island.members {
            island_of[member.0] = position;
        }
    }
    (islands, island_of)
}

/// One node of the depth-first pass over U.
struct Frame {
    node: NodeIx,
    /// The edge the pass came by: the one edge it does not follow back.
    by: Option<LinkIx>,
    /// The next neighbour to look at.
    position: usize,
}

/// The articulation points and the bridges of U, with their pieces.
///
/// One depth-first pass (Hopcroft and Tarjan). `low` of a node is the earliest node its
/// subtree touches by one edge outside the tree. A child `c` of `p` whose subtree touches
/// nothing earlier than `p` falls off when `p` is removed: the subtree is one piece. When it
/// touches nothing earlier than itself, the tree edge is a bridge. What is left of the
/// island beside the pieces that fall off, if anything, is the last piece.
fn cuts(
    projection: &Projection,
    islands: &[Island],
    island_of: &[usize],
) -> (Vec<ArticulationPoint>, Vec<Bridge>) {
    let count = projection.node_count();
    let mut order = vec![UNSEEN; count];
    let mut low = vec![0; count];
    let mut size = vec![1_usize; count];
    // The sizes of the subtrees that fall off each node.
    let mut falling: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut is_root = vec![false; count];
    let mut bridges = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut next_order = 0;

    for root in projection.node_indices() {
        if order[root.0] != UNSEEN {
            continue;
        }
        is_root[root.0] = true;
        frames.push(Frame {
            node: root,
            by: None,
            position: 0,
        });
        while let Some(frame) = frames.last_mut() {
            let node = frame.node;
            if frame.position == 0 {
                order[node.0] = next_order;
                low[node.0] = next_order;
                next_order += 1;
            }
            let neighbours = projection.neighbours(node);
            let incident = projection.incident(node);
            if let (Some(&next), Some(&link)) =
                (neighbours.get(frame.position), incident.get(frame.position))
            {
                frame.position += 1;
                if Some(link) == frame.by {
                    continue;
                }
                if order[next.0] == UNSEEN {
                    frames.push(Frame {
                        node: next,
                        by: Some(link),
                        position: 0,
                    });
                } else {
                    low[node.0] = low[node.0].min(order[next.0]);
                }
                continue;
            }
            // Every edge of `node` is followed: it leaves the stack, and its parent learns
            // what its subtree touches and holds.
            let by = frame.by;
            frames.pop();
            let (Some(parent), Some(link)) = (frames.last().map(|frame| frame.node), by) else {
                continue;
            };
            low[parent.0] = low[parent.0].min(low[node.0]);
            size[parent.0] += size[node.0];
            if low[node.0] >= order[parent.0] {
                falling[parent.0].push(size[node.0]);
            }
            if low[node.0] > order[parent.0] {
                let whole = islands[island_of[node.0]].members.len();
                let mut pieces = [size[node.0], whole - size[node.0]];
                pieces.sort_unstable();
                bridges.push(Bridge {
                    link,
                    pieces,
                    separated: pieces[0],
                });
            }
        }
    }
    bridges.sort_unstable_by_key(|bridge| bridge.link);

    let mut points = Vec::new();
    for node in projection.node_indices() {
        let mut pieces = std::mem::take(&mut falling[node.0]);
        let fallen: usize = pieces.iter().sum();
        let rest = islands[island_of[node.0]].members.len() - 1 - fallen;
        // The root of a tree has nothing above it: every subtree of it falls off, and it
        // is an articulation point when there are two. Elsewhere the rest of the island is
        // a piece of its own.
        debug_assert!(!is_root[node.0] || rest == 0);
        if rest > 0 {
            pieces.push(rest);
        }
        if pieces.len() < 2 {
            continue;
        }
        pieces.sort_unstable();
        let largest = pieces.last().copied().unwrap_or(0);
        points.push(ArticulationPoint {
            node,
            separated: fallen + rest - largest,
            pieces,
        });
    }
    (points, bridges)
}
