//! Fan-in and fan-out, blast radius, exposure and cross-boundary sharing: what requires a
//! node and what a node requires, directly and through every declared chain.
//!
//! | Metric | Is |
//! |---|---|
//! | fan-in | the distinct nodes that require the node: `direct`, and `via_excluded` |
//! | fan-out | the distinct nodes the node requires, in the same two parts |
//! | blast radius | every unmasked node that can reach the node, the node itself left out |
//! | exposure | every unmasked node the node can reach, the node itself left out |
//! | sharing | the distinct systems, domains and owners among the direct and among the transitive dependents |
//!
//! All of them read D-simple, where the classes between two nodes are one edge: a neighbour
//! joined by several classes counts once. Failure travels against the arrow, so the blast
//! radius follows the edges backwards and the exposure forwards.
//!
//! # The mask
//!
//! A masked node is crossed and never reported: it is in no set and no count, and no metric
//! is computed for it (every method answers `None`). `via_excluded` holds the unmasked nodes
//! joined to the node by a chain whose inner nodes are all masked, at least one of them, and
//! that are not direct neighbours: a node joined both directly and through a masked node is
//! `direct` only.
//!
//! # Cost
//!
//! With `n` nodes and `m` edges of D-simple, one blast radius or one exposure is one
//! breadth-first traversal: `O(n + m)` time. The traversal is a loop over an explicit queue,
//! never a recursion, so a chain of any depth is walked in constant stack. [`Reach`] owns
//! the queue and the visit marks and reuses them from one call to the next: beside the set
//! it returns, a call allocates nothing that grows with the graph, and the working memory is
//! `O(n)` for any number of calls. A fan-in or a fan-out costs the direct neighbours plus
//! the masked nodes behind them.
//!
//! Nothing here holds the sets of every node at once: the blast radii of all nodes are
//! `O(n²)` ids on a connected catalog. A caller that needs every node asks node after node,
//! `O(n (n + m))` time in all and `O(n)` memory beside what it chooses to keep.

use std::collections::{BTreeMap, BTreeSet};

use super::Attributes;
use crate::projection::{NodeIx, NodeKind, Projection};

#[cfg(test)]
mod tests;

/// The fan-in or the fan-out of a node.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Fan {
    /// The unmasked direct neighbours, in order.
    pub direct: Vec<NodeIx>,
    /// The unmasked nodes reached only through a chain of masked nodes, in order. None of
    /// them is in `direct`.
    pub via_excluded: Vec<NodeIx>,
}

/// The nodes of a set counted by kind, system, domain and owner.
///
/// A node that declares no system, no domain or no owner is in no group of that map, so a
/// map can sum to less than the size of the set. The keys of the last three are node ids.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Breakdown {
    /// The count of each kind.
    pub by_kind: BTreeMap<NodeKind, usize>,
    /// The count of each declared system.
    pub by_system: BTreeMap<String, usize>,
    /// The count of each declared domain.
    pub by_domain: BTreeMap<String, usize>,
    /// The count of each declared owner.
    pub by_owner: BTreeMap<String, usize>,
}

/// The exposure of a node: every unmasked node it can reach in D.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Exposure {
    /// The nodes, in order, the node itself left out. Each is there once, whatever the
    /// number of chains that reach it.
    pub nodes: Vec<NodeIx>,
    /// The nodes counted by kind, system, domain and owner.
    pub breakdown: Breakdown,
}

/// The blast radius of a node: every unmasked node that can reach it in D. An upper bound
/// over declared dependencies.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BlastRadius {
    /// The nodes, in order, the node itself left out. Each is there once, whatever the
    /// number of chains that reach the node from it.
    pub nodes: Vec<NodeIx>,
    /// The nodes counted by kind, system, domain and owner.
    pub breakdown: Breakdown,
    /// The APIs with several declared providers among `nodes`, in order. Each of their
    /// provision edges is read as required, which the declarations do not say.
    pub through_multi_provider_api: Vec<NodeIx>,
}

/// The distinct values of one attribute among a set of dependents.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Distinct {
    /// The distinct declared values, as node ids, in order.
    pub ids: Vec<String>,
    /// The number of dependents that declare none. They are grouped apart and add no
    /// distinct value.
    pub undeclared: usize,
}

/// The distinct systems, domains and owners among a set of dependents.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Spread {
    /// The distinct declared systems.
    pub systems: Distinct,
    /// The distinct declared domains.
    pub domains: Distinct,
    /// The distinct declared owners.
    pub owners: Distinct,
}

/// The cross-boundary sharing of a node.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sharing {
    /// Among the direct dependents: the `direct` fan-in. A dependent reached only through a
    /// masked node is not one of them.
    pub direct: Spread,
    /// Among the transitive dependents: the blast radius.
    pub transitive: Spread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// Against the arrows: towards what requires the node.
    Dependents,
    /// Along the arrows: towards what the node requires.
    Requirements,
}

/// The traversals of one projection, with the buffers they reuse (see the module
/// documentation for the cost).
#[derive(Debug, Clone)]
pub struct Reach<'a> {
    projection: &'a Projection,
    attributes: &'a Attributes,
    /// `seen[i] == round` when node `i` was met by the traversal under way.
    seen: Vec<u32>,
    round: u32,
    queue: Vec<NodeIx>,
}

impl<'a> Reach<'a> {
    /// The traversals of `projection`, whose nodes have the attributes `attributes`.
    #[must_use]
    pub fn new(projection: &'a Projection, attributes: &'a Attributes) -> Self {
        Self {
            projection,
            attributes,
            seen: vec![0; projection.node_count()],
            round: 0,
            queue: Vec::new(),
        }
    }

    /// The fan-in of the node at `ix`: the distinct nodes that require it. `None` for a
    /// masked node and for an index that is not one of the projection.
    pub fn fan_in(&mut self, ix: NodeIx) -> Option<Fan> {
        self.fan(ix, Direction::Dependents)
    }

    /// The fan-out of the node at `ix`: the distinct nodes it requires. `None` for a masked
    /// node and for an index that is not one of the projection.
    pub fn fan_out(&mut self, ix: NodeIx) -> Option<Fan> {
        self.fan(ix, Direction::Requirements)
    }

    /// The blast radius of the node at `ix`: an upper bound over declared dependencies.
    /// `None` for a masked node and for an index that is not one of the projection.
    pub fn blast_radius(&mut self, ix: NodeIx) -> Option<BlastRadius> {
        let nodes = self.reached(ix, Direction::Dependents)?;
        let through_multi_provider_api = nodes
            .iter()
            .copied()
            .filter(|&node| self.projection.is_multi_provider_api(node))
            .collect();
        Some(BlastRadius {
            breakdown: self.breakdown(&nodes),
            nodes,
            through_multi_provider_api,
        })
    }

    /// The exposure of the node at `ix`. `None` for a masked node and for an index that is
    /// not one of the projection.
    pub fn exposure(&mut self, ix: NodeIx) -> Option<Exposure> {
        let nodes = self.reached(ix, Direction::Requirements)?;
        Some(Exposure {
            breakdown: self.breakdown(&nodes),
            nodes,
        })
    }

    /// The transitive dependents of the node at `ix`: the nodes of its blast radius, in
    /// order, without the counts a [`BlastRadius`] carries. `None` for a masked node and
    /// for an index that is not one of the projection.
    pub fn transitive_dependents(&mut self, ix: NodeIx) -> Option<Vec<NodeIx>> {
        self.reached(ix, Direction::Dependents)
    }

    /// The transitive requirements of the node at `ix`: the nodes of its exposure, in
    /// order, without the counts an [`Exposure`] carries. `None` for a masked node and for
    /// an index that is not one of the projection.
    pub fn transitive_requirements(&mut self, ix: NodeIx) -> Option<Vec<NodeIx>> {
        self.reached(ix, Direction::Requirements)
    }

    /// The cross-boundary sharing of the node at `ix`. `None` for a masked node and for an
    /// index that is not one of the projection.
    ///
    /// A caller that already holds the fan-in and the blast radius of the node gets the
    /// same from [`Reach::spread`] without another traversal.
    pub fn sharing(&mut self, ix: NodeIx) -> Option<Sharing> {
        let direct = self.fan_in(ix)?.direct;
        let transitive = self.reached(ix, Direction::Dependents)?;
        Some(Sharing {
            direct: self.spread(&direct),
            transitive: self.spread(&transitive),
        })
    }

    /// The distinct systems, domains and owners among `dependents`.
    #[must_use]
    pub fn spread(&self, dependents: &[NodeIx]) -> Spread {
        let distinct = |attribute: fn(&Attributes, NodeIx) -> Option<&str>| {
            let mut ids = BTreeSet::new();
            let mut undeclared = 0;
            for &node in dependents {
                match attribute(self.attributes, node) {
                    Some(id) => {
                        ids.insert(id);
                    }
                    None => undeclared += 1,
                }
            }
            Distinct {
                ids: ids.into_iter().map(str::to_owned).collect(),
                undeclared,
            }
        };
        Spread {
            systems: distinct(Attributes::system),
            domains: distinct(Attributes::domain),
            owners: distinct(Attributes::owner),
        }
    }

    /// The nodes of `nodes` counted by kind, system, domain and owner.
    #[must_use]
    pub fn breakdown(&self, nodes: &[NodeIx]) -> Breakdown {
        let mut breakdown = Breakdown::default();
        let count = |map: &mut BTreeMap<String, usize>, id: Option<&str>| {
            if let Some(id) = id {
                if let Some(total) = map.get_mut(id) {
                    *total += 1;
                } else {
                    map.insert(id.to_owned(), 1);
                }
            }
        };
        for &node in nodes {
            let Some(projected) = self.projection.nodes().get(node.0) else {
                continue;
            };
            *breakdown.by_kind.entry(projected.kind).or_default() += 1;
            count(&mut breakdown.by_system, self.attributes.system(node));
            count(&mut breakdown.by_domain, self.attributes.domain(node));
            count(&mut breakdown.by_owner, self.attributes.owner(node));
        }
        breakdown
    }

    /// Whether `ix` is an unmasked node of the projection: a node a metric is computed for.
    fn is_target(&self, ix: NodeIx) -> bool {
        self.projection
            .nodes()
            .get(ix.0)
            .is_some_and(|node| !node.masked)
    }

    /// Starts a traversal: no node is seen.
    fn start(&mut self) {
        if self.round == u32::MAX {
            self.seen.fill(0);
            self.round = 0;
        }
        self.round += 1;
        self.queue.clear();
    }

    /// Marks `ix` as seen. Says whether it was not yet.
    fn see(&mut self, ix: NodeIx) -> bool {
        let fresh = self.seen[ix.0] != self.round;
        self.seen[ix.0] = self.round;
        fresh
    }

    /// The node at the far end of the `position`-th edge of `ix` in `direction`.
    fn neighbour(&self, ix: NodeIx, direction: Direction, position: usize) -> Option<NodeIx> {
        match direction {
            Direction::Dependents => self
                .projection
                .incoming(ix)
                .get(position)
                .map(|&pair| self.projection.pair(pair).source),
            Direction::Requirements => self
                .projection
                .outgoing(ix)
                .get(position)
                .map(|&pair| self.projection.pair(pair).target),
        }
    }

    fn fan(&mut self, ix: NodeIx, direction: Direction) -> Option<Fan> {
        if !self.is_target(ix) {
            return None;
        }
        let projection = self.projection;
        self.start();
        self.see(ix);
        let mut fan = Fan::default();
        // The direct neighbours first: an unmasked one is `direct` and never `via_excluded`,
        // a masked one is where a chain of masked nodes begins.
        let mut position = 0;
        while let Some(next) = self.neighbour(ix, direction, position) {
            position += 1;
            self.see(next);
            if projection.is_masked(next) {
                self.queue.push(next);
            } else {
                fan.direct.push(next);
            }
        }
        // Then through masked nodes only: the first unmasked node of a chain ends it.
        let mut head = 0;
        while let Some(&node) = self.queue.get(head) {
            head += 1;
            let mut position = 0;
            while let Some(next) = self.neighbour(node, direction, position) {
                position += 1;
                if !self.see(next) {
                    continue;
                }
                if projection.is_masked(next) {
                    self.queue.push(next);
                } else {
                    fan.via_excluded.push(next);
                }
            }
        }
        fan.via_excluded.sort_unstable();
        Some(fan)
    }

    /// Every unmasked node joined to `ix` by a chain in `direction`, `ix` left out, in order.
    fn reached(&mut self, ix: NodeIx, direction: Direction) -> Option<Vec<NodeIx>> {
        if !self.is_target(ix) {
            return None;
        }
        let projection = self.projection;
        self.start();
        self.see(ix);
        self.queue.push(ix);
        let mut found = Vec::new();
        let mut head = 0;
        while let Some(&node) = self.queue.get(head) {
            head += 1;
            let mut position = 0;
            while let Some(next) = self.neighbour(node, direction, position) {
                position += 1;
                if self.see(next) {
                    self.queue.push(next);
                    if !projection.is_masked(next) {
                        found.push(next);
                    }
                }
            }
        }
        found.sort_unstable();
        Some(found)
    }
}
