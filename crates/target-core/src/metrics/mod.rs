//! The metric catalogue (`docs/explanation/architecture.md` §6, spec `graph-analytics`), computed from a
//! [`Projection`] and from nothing else of the graph.
//!
//! | Module | Metrics | Projection read |
//! |---|---|---|
//! | [`reach`] | fan-in and fan-out, blast radius, exposure, cross-boundary sharing | D-simple |
//! | [`closure`] | the sizes of the blast radius and of the exposure of every node at once, and what the analysis keeps of each blast radius | D-simple |
//! | [`structure`] | dependency depth, cycles | D-simple |
//! | [`betweenness`] | node and edge betweenness, their ranks | D-simple |
//! | [`path`] | reachability, the shortest dependency path | D-simple |
//! | [`structure`] | islands, articulation points, bridges and `separated` | U |
//!
//! A masked node (`docs/explanation/decisions/0010-excluded-types-pass-through.md`) is crossed by every
//! traversal and is in no reported set and no count. A blast radius is an upper bound over
//! declared dependencies (`docs/explanation/decisions/0011-upper-bound-wording.md`): every declared dependency
//! is read as required, and what nobody declared is not in it.
//!
//! Every list is in the order of the node ids and every map is a `BTreeMap`: the same
//! projection gives the same result, whatever the order of the content.

use crate::model::Content;
use crate::projection::{NodeIx, Projection};

pub mod betweenness;
pub mod closure;
pub mod path;
pub mod reach;
pub mod structure;

/// The declared owner, system and domain of every node of a projection: what the counts by
/// system, domain and owner and the cross-boundary sharing read beside the graph.
///
/// They are attributes of the nodes, read from the node records. The ownership and
/// containment edges are not read and create no path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attributes {
    owner: Vec<Option<String>>,
    system: Vec<Option<String>>,
    domain: Vec<Option<String>>,
}

impl Attributes {
    /// Reads the attributes of the nodes of `projection` from `content`, the content the
    /// projection was built from. A node the content does not hold declares nothing.
    #[must_use]
    pub fn read(projection: &Projection, content: &Content) -> Self {
        let count = projection.node_count();
        let mut attributes = Self {
            owner: vec![None; count],
            system: vec![None; count],
            domain: vec![None; count],
        };
        for node in &content.nodes {
            if let Some(ix) = projection.index_of(&node.id) {
                attributes.owner[ix.0].clone_from(&node.owner);
                attributes.system[ix.0].clone_from(&node.system);
                attributes.domain[ix.0].clone_from(&node.domain);
            }
        }
        attributes
    }

    /// The declared owner of the node at `ix`, as a node id.
    #[must_use]
    pub fn owner(&self, ix: NodeIx) -> Option<&str> {
        self.owner.get(ix.0).and_then(Option::as_deref)
    }

    /// The declared system of the node at `ix`, as a node id.
    #[must_use]
    pub fn system(&self, ix: NodeIx) -> Option<&str> {
        self.system.get(ix.0).and_then(Option::as_deref)
    }

    /// The domain declared by the system of the node at `ix`, as a node id.
    #[must_use]
    pub fn domain(&self, ix: NodeIx) -> Option<&str> {
        self.domain.get(ix.0).and_then(Option::as_deref)
    }
}
