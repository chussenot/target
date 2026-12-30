//! The blast radius and the exposure of **every** node at once: their sizes, and what the
//! analysis keeps of each blast radius beside its size. The members are not kept: one
//! node's are one traversal of [`Reach`](super::reach::Reach), which stays the definition
//! these results are tested against.
//!
//! # How
//!
//! The nodes of one strongly connected component of D-simple reach the same nodes and are
//! reached by the same nodes. So the work is done per component, over the condensation,
//! which has no cycle: the set of a component is its members and the union of the sets of
//! its neighbours, and a component is computed after all of them
//! ([`structure`](super::structure) gives the components in that order). A set is a row of
//! bits, one per node, and a union is an `or` of two rows.
//!
//! Two passes: against the arrows for the blast radii, along them for the exposures. A node
//! is in its own row and is left out of its own results, as it is left out of its blast
//! radius. A masked node is crossed and never counted: it has a bit, and no result.
//!
//! What is read of a blast radius beside its size:
//!
//! - the APIs with several declared providers in it, read from the row;
//! - the distinct values of each attribute the caller gives (the system, the domain and the
//!   owner of the labels) among its nodes. The values that reach a component from outside
//!   it travel as more bits at the end of the row. The values of the members are counted
//!   apart, since a node's own value counts only when another node of the blast radius has
//!   it too.
//!
//! # Cost
//!
//! With `n` nodes, `m` edges of D-simple and `c` components: `O((c + m) × n / 64)` word
//! operations for the two passes, in place of one pair of traversals per node,
//! `O(n × (n + m))`. On a catalog with a large cycle or long chains that is the difference
//! between seconds and milliseconds at ten thousand nodes
//! (`docs/explanation/studies/performance-baseline.md`).
//!
//! Memory: a row is `n / 8` bytes, and a row is dropped when the last component that reads
//! it has done so. At worst every row is alive at once: `c × n / 8` bytes, 12.5 MB at ten
//! thousand nodes and about 310 MB at fifty thousand.
//!
//! Nothing here is shared between threads: the result is a function of the projection.

use super::structure::{Components, strongly_connected};
use crate::projection::{NodeIx, Projection};

#[cfg(test)]
mod tests;

/// One attribute of the nodes, as numbers: what its distinct values among a blast radius
/// are counted from.
#[derive(Debug, Clone, Copy)]
pub struct Attribute<'a> {
    /// The value of each node, by node index: a number below `values`, or `None` for a node
    /// that declares none.
    pub of: &'a [Option<usize>],
    /// The number of distinct values.
    pub values: usize,
}

/// What is kept of the blast radius of one node.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dependents {
    /// The size of the blast radius: the unmasked nodes that can reach the node, the node
    /// itself left out. An upper bound over declared dependencies.
    pub blast_radius: usize,
    /// The APIs with several declared providers in the blast radius, in order.
    pub through_multi_provider_api: Vec<NodeIx>,
    /// For each attribute given, in the order given: its distinct values among the nodes of
    /// the blast radius, in order.
    pub distinct: Vec<Vec<usize>>,
}

/// The sizes of every blast radius and of every exposure of one projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closures {
    dependents: Vec<Option<Dependents>>,
    exposure: Vec<Option<usize>>,
}

impl Closures {
    /// Computes both for every unmasked node of `projection`, with the distinct values of
    /// `attributes` among each blast radius.
    #[must_use]
    pub fn compute(projection: &Projection, attributes: &[Attribute<'_>]) -> Self {
        let components = strongly_connected(projection);
        let dependents = pass(projection, &components, Direction::Dependents, attributes);
        let exposure = pass(projection, &components, Direction::Requirements, &[])
            .into_iter()
            .map(|reached| reached.map(|reached| reached.blast_radius))
            .collect();
        Self {
            dependents,
            exposure,
        }
    }

    /// What is kept of the blast radius of the node at `ix`. `None` for a masked node and
    /// for an index that is not one of the projection.
    #[must_use]
    pub fn dependents(&self, ix: NodeIx) -> Option<&Dependents> {
        self.dependents.get(ix.0).and_then(Option::as_ref)
    }

    /// The size of the exposure of the node at `ix`: the unmasked nodes it can reach, the
    /// node itself left out. `None` for a masked node and for an index that is not one of
    /// the projection.
    #[must_use]
    pub fn exposure(&self, ix: NodeIx) -> Option<usize> {
        self.exposure.get(ix.0).copied().flatten()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// Against the arrows: towards what requires the node.
    Dependents,
    /// Along the arrows: towards what the node requires.
    Requirements,
}

const WORD: usize = u64::BITS as usize;

fn words(bits: usize) -> usize {
    bits.div_ceil(WORD)
}

fn set(row: &mut [u64], bit: usize) {
    if let Some(word) = row.get_mut(bit / WORD) {
        *word |= 1 << (bit % WORD);
    }
}

fn has(row: &[u64], bit: usize) -> bool {
    row.get(bit / WORD)
        .is_some_and(|word| word & (1 << (bit % WORD)) != 0)
}

/// The bits set in `row`, in order.
fn bits(row: &[u64]) -> impl Iterator<Item = usize> + '_ {
    row.iter().enumerate().flat_map(|(position, &word)| {
        let mut rest = word;
        std::iter::from_fn(move || {
            (rest != 0).then(|| {
                let bit = rest.trailing_zeros() as usize;
                rest &= rest - 1;
                position * WORD + bit
            })
        })
    })
}

/// The neighbours of `node` in `direction`.
fn neighbours(
    projection: &Projection,
    node: NodeIx,
    direction: Direction,
) -> impl Iterator<Item = NodeIx> + '_ {
    let (pairs, towards_source) = match direction {
        Direction::Dependents => (projection.incoming(node), true),
        Direction::Requirements => (projection.outgoing(node), false),
    };
    pairs.iter().map(move |&pair| {
        let pair = projection.pair(pair);
        if towards_source {
            pair.source
        } else {
            pair.target
        }
    })
}

/// One pass over the condensation: for every unmasked node, what is reached from it in
/// `direction`. The field names are the ones of the blast radius; along the arrows the
/// size is the one of the exposure.
fn pass(
    projection: &Projection,
    components: &Components,
    direction: Direction,
    attributes: &[Attribute<'_>],
) -> Vec<Option<Dependents>> {
    let node_count = projection.node_count();
    let node_words = words(node_count);
    // A row: one bit per node, then one bit per value of each attribute.
    let mut starts = Vec::with_capacity(attributes.len());
    let mut row_words = node_words;
    for attribute in attributes {
        starts.push(row_words);
        row_words += words(attribute.values);
    }

    let mut unmasked = vec![0_u64; node_words];
    // The unmasked APIs with several declared providers, in order: few, and read from each
    // row one by one.
    let mut multi_provider = Vec::new();
    for ix in projection.node_indices() {
        if !projection.is_masked(ix) {
            set(&mut unmasked, ix.0);
            if direction == Direction::Dependents && projection.is_multi_provider_api(ix) {
                multi_provider.push(ix);
            }
        }
    }

    let count = components.members.len();
    let component_of = |node: NodeIx| components.of.get(node.0).copied();
    // `met[other] == component + 1` when `component` has already met `other` among its
    // neighbours: each is read once.
    let mut met = vec![0_usize; count];
    // How many components read the row of each one, to drop it after the last.
    let mut readers = vec![0_usize; count];
    for (component, members) in components.members.iter().enumerate() {
        for &member in members {
            for neighbour in neighbours(projection, member, direction) {
                if let Some(other) = component_of(neighbour)
                    && other != component
                    && met[other] != component + 1
                {
                    met[other] = component + 1;
                    readers[other] += 1;
                }
            }
        }
    }
    met.fill(0);

    // A component comes after all it can reach: along the arrows the list is in order,
    // against them it is read backwards.
    let order: Box<dyn Iterator<Item = usize>> = match direction {
        Direction::Requirements => Box::new(0..count),
        Direction::Dependents => Box::new((0..count).rev()),
    };
    let mut rows: Vec<Vec<u64>> = vec![Vec::new(); count];
    let mut results: Vec<Option<Dependents>> = vec![None; node_count];
    for component in order {
        let Some(members) = components.members.get(component) else {
            continue;
        };
        // What reaches the component from outside it.
        let mut row = vec![0_u64; row_words];
        for &member in members {
            for neighbour in neighbours(projection, member, direction) {
                let Some(other) = component_of(neighbour) else {
                    continue;
                };
                if other == component || met[other] == component + 1 {
                    continue;
                }
                met[other] = component + 1;
                for (word, &reached) in row.iter_mut().zip(&rows[other]) {
                    *word |= reached;
                }
                readers[other] -= 1;
                if readers[other] == 0 {
                    rows[other] = Vec::new();
                }
            }
        }

        // The distinct values of each attribute: the ones from outside, and the ones of the
        // unmasked members, kept apart to leave a member's own value out when it alone has it.
        let counted: Vec<&NodeIx> = members
            .iter()
            .filter(|member| !projection.is_masked(**member))
            .collect();
        let mut among_members: Vec<Vec<usize>> = Vec::with_capacity(attributes.len());
        let mut all: Vec<Vec<usize>> = Vec::with_capacity(attributes.len());
        for (attribute, &start) in attributes.iter().zip(&starts) {
            let outside = row
                .get(start..start + words(attribute.values))
                .unwrap_or(&[]);
            let mut values: Vec<usize> = counted
                .iter()
                .filter_map(|member| attribute.of.get(member.0).copied().flatten())
                .collect();
            values.sort_unstable();
            let mut distinct: Vec<usize> = bits(outside).chain(values.iter().copied()).collect();
            distinct.sort_unstable();
            distinct.dedup();
            among_members.push(values);
            all.push(distinct);
        }

        for &member in members {
            set(&mut row, member.0);
        }
        let nodes = row.get(..node_words).unwrap_or(&[]);
        let reached: usize = nodes
            .iter()
            .zip(&unmasked)
            .map(|(word, mask)| (word & mask).count_ones() as usize)
            .sum();
        let through: Vec<NodeIx> = multi_provider
            .iter()
            .copied()
            .filter(|api| has(nodes, api.0))
            .collect();

        for &&member in &counted {
            let distinct = attributes
                .iter()
                .zip(&starts)
                .zip(among_members.iter().zip(&all))
                .map(|((attribute, &start), (values, all))| {
                    let own = attribute.of.get(member.0).copied().flatten();
                    let alone = own.filter(|&own| {
                        let from_outside =
                            row.get(start..).is_some_and(|outside| has(outside, own));
                        let holders = values.partition_point(|&value| value <= own)
                            - values.partition_point(|&value| value < own);
                        !from_outside && holders == 1
                    });
                    match alone {
                        Some(own) => all.iter().copied().filter(|&value| value != own).collect(),
                        None => all.clone(),
                    }
                })
                .collect();
            if let Some(result) = results.get_mut(member.0) {
                *result = Some(Dependents {
                    // The node is one of the unmasked nodes of its own row.
                    blast_radius: reached.saturating_sub(1),
                    through_multi_provider_api: through
                        .iter()
                        .copied()
                        .filter(|&api| api != member)
                        .collect(),
                    distinct,
                });
            }
        }

        // The values of the members travel on with the row.
        for (values, &start) in among_members.iter().zip(&starts) {
            if let Some(outside) = row.get_mut(start..) {
                for &value in values {
                    set(outside, value);
                }
            }
        }
        if readers[component] > 0 {
            rows[component] = row;
        }
    }
    results
}
