//! Node and edge betweenness: how many declared dependency chains transit through a node or
//! an edge (`docs/explanation/decisions/0009-deterministic-betweenness.md`).
//!
//! # Definition
//!
//! Directed shortest-path betweenness on D-simple, endpoints excluded. For every ordered
//! pair `(s, t)` of different **unmasked** nodes with a chain from `s` to `t`, each shortest
//! chain carries the share `1 / (number of shortest chains from s to t)`. A node receives
//! the shares of the chains it is inside of, an edge those of the chains that follow it.
//!
//! A masked node (`docs/explanation/decisions/0010-excluded-types-pass-through.md`) is never the `s` or the
//! `t` of a counted chain, and is not in `n`. Chains cross it, and each hop through it counts
//! in the length. It has no value of its own; an edge with a masked end has a value, and
//! neither a rank nor a place in the edge rank population.
//!
//! An edge value belongs to the `(source, target)` pair of D-simple: the class edges the
//! pair merges share it.
//!
//! # Normalization, rounding and rank
//!
//! With `n` the number of unmasked nodes, a node value is divided by `(n-1)(n-2)` and an
//! edge value by `n(n-1)`; nothing is divided when `n ≤ 2`. Both the value before
//! normalization and the normalized value are rounded to 12 significant digits, and a rank
//! is read on the rounded normalized value: 1 plus the number of members of the population
//! with a strictly greater value. Symmetric nodes therefore tie.
//!
//! # The same bits whatever the number of threads
//!
//! Brandes' algorithm, one traversal per source, node and edge values in the same pass. The
//! sources, in the order of the nodes, are cut into [`CHUNKS`] contiguous chunks whose
//! bounds depend on the number of sources only. Each chunk adds the contributions of its
//! sources, in order, into a sum of its own; the sums of the chunks are then added in the
//! order of the chunks. A thread computes whole chunks, so the number of threads changes
//! which thread computes a chunk and never the order of one addition:
//! [`Betweenness::compute`] and [`Betweenness::compute_in`] give the same bits on any pool.
//!
//! # Cost
//!
//! `O(n × (n + m))` time. Memory: the state of one traversal per running chunk, and on a
//! pool the [`CHUNKS`] partial sums, `CHUNKS × (n + m) × 8` bytes. The number of shortest
//! chains between two nodes is held as an `f64`: beyond about `1.8e308` chains between one
//! pair it is no longer finite, and neither are the values.

use rayon::ThreadPool;
use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::projection::{NodeIx, PairIx, Projection};

#[cfg(test)]
mod tests;

/// The number of source chunks. Fixed: it is part of the order of the additions, so
/// changing it can change the last bit of a value.
pub const CHUNKS: usize = 64;

/// The number of significant digits a value is rounded to.
pub const SIGNIFICANT_DIGITS: usize = 12;

/// The betweenness of an unmasked node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeScore {
    /// The value before normalization, rounded: what the transit floor is compared with.
    pub before_normalization: f64,
    /// The normalized value, rounded: what ranks and ties read.
    pub value: f64,
    /// 1 plus the number of unmasked nodes with a strictly greater `value`.
    pub rank: usize,
}

/// The betweenness of an edge of D-simple, shared by the class edges it merges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairScore {
    /// The value before normalization, rounded: what the transit floor is compared with.
    pub before_normalization: f64,
    /// The normalized value, rounded: what ranks and ties read.
    pub value: f64,
    /// 1 plus the number of edges of the population with a strictly greater `value`.
    /// `None` for an edge with a masked end, which is not in the population.
    pub rank: Option<usize>,
}

/// The betweenness of every unmasked node and of every edge of D-simple of one projection.
#[derive(Debug, Clone, PartialEq)]
pub struct Betweenness {
    population: usize,
    edge_population: usize,
    nodes: Vec<Option<NodeScore>>,
    pairs: Vec<PairScore>,
}

impl Betweenness {
    /// Computes the betweenness of `projection` on the calling thread.
    #[must_use]
    pub fn compute(projection: &Projection) -> Self {
        let graph = Graph::of(projection);
        let mut total = Sums::zero(&graph);
        for chunk in 0..CHUNKS {
            total.add(&graph.chunk(chunk));
        }
        Self::from_sums(projection, &total)
    }

    /// Computes the betweenness of `projection` on the threads of `pool`. The result has
    /// the bits of [`Betweenness::compute`], whatever the number of threads of the pool.
    #[must_use]
    pub fn compute_in(projection: &Projection, pool: &ThreadPool) -> Self {
        let graph = Graph::of(projection);
        // An indexed parallel iterator collects in the order of its indices: `partials`
        // holds the chunks in order, whichever thread finished first.
        let partials: Vec<Sums> = pool.install(|| {
            (0..CHUNKS)
                .into_par_iter()
                .map(|chunk| graph.chunk(chunk))
                .collect()
        });
        let mut total = Sums::zero(&graph);
        for partial in &partials {
            total.add(partial);
        }
        Self::from_sums(projection, &total)
    }

    /// The betweenness of `projection` left uncomputed: the populations, and a value of
    /// zero with rank 1 for every node and edge. A what-if that was not asked to recompute
    /// the betweenness uses it, and then reads no value, no rank and no `transit-point`
    /// label from it.
    #[must_use]
    pub fn not_computed(projection: &Projection) -> Self {
        Self::from_sums(projection, &Sums::zero(&Graph::of(projection)))
    }

    /// `n`: the number of unmasked nodes, the population of the normalization and of the
    /// node ranks.
    #[must_use]
    pub const fn population(&self) -> usize {
        self.population
    }

    /// The size of the edge rank population: the edges of D-simple whose two ends are
    /// unmasked.
    #[must_use]
    pub const fn edge_population(&self) -> usize {
        self.edge_population
    }

    /// The betweenness of the node at `ix`. `None` for a masked node, which has none, and
    /// for an index that is not one of the projection.
    #[must_use]
    pub fn node(&self, ix: NodeIx) -> Option<NodeScore> {
        self.nodes.get(ix.0).copied().flatten()
    }

    /// The betweenness of the edge of D-simple at `ix`. `None` for an index that is not one
    /// of the projection.
    #[must_use]
    pub fn pair(&self, ix: PairIx) -> Option<PairScore> {
        self.pairs.get(ix.0).copied()
    }

    fn from_sums(projection: &Projection, total: &Sums) -> Self {
        let population = projection.unmasked_count();
        let (node_divisor, edge_divisor) = divisors(population);

        let node_values: Vec<Option<(f64, f64)>> = projection
            .node_indices()
            .map(|ix| {
                (!projection.is_masked(ix)).then(|| {
                    let sum = total.nodes[ix.0];
                    (round(sum), round(sum / node_divisor))
                })
            })
            .collect();
        let node_ranks = ranks(
            node_values
                .iter()
                .map(|value| value.map(|(_, value)| value)),
        );
        let nodes = node_values
            .iter()
            .zip(&node_ranks)
            .map(|(values, rank)| match (values, rank) {
                (&Some((before_normalization, value)), &Some(rank)) => Some(NodeScore {
                    before_normalization,
                    value,
                    rank,
                }),
                _ => None,
            })
            .collect();

        let pair_values: Vec<(f64, f64, bool)> = projection
            .pairs()
            .iter()
            .zip(&total.pairs)
            .map(|(pair, &sum)| {
                let ranked =
                    !projection.is_masked(pair.source) && !projection.is_masked(pair.target);
                (round(sum), round(sum / edge_divisor), ranked)
            })
            .collect();
        let pair_ranks = ranks(
            pair_values
                .iter()
                .map(|&(_, value, ranked)| ranked.then_some(value)),
        );
        let pairs = pair_values
            .iter()
            .zip(&pair_ranks)
            .map(|(&(before_normalization, value, _), &rank)| PairScore {
                before_normalization,
                value,
                rank,
            })
            .collect();

        Self {
            population,
            edge_population: pair_ranks.iter().flatten().count(),
            nodes,
            pairs,
        }
    }
}

/// What a node value and an edge value are divided by: `(n-1)(n-2)` and `n(n-1)`, and 1 for
/// both when `n ≤ 2`.
fn divisors(population: usize) -> (f64, f64) {
    if population <= 2 {
        return (1.0, 1.0);
    }
    let n = count(population);
    ((n - 1.0) * (n - 2.0), n * (n - 1.0))
}

/// A count as a float. Exact below 2^53, far above any number of nodes.
#[allow(clippy::cast_precision_loss)]
fn count(count: usize) -> f64 {
    count as f64
}

/// `value` rounded to [`SIGNIFICANT_DIGITS`] significant digits, half to even on the
/// decimal expansion of the float: the nearest float to the rounded decimal.
fn round(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let decimal = format!("{value:.digits$e}", digits = SIGNIFICANT_DIGITS - 1);
    // What `{:e}` writes, `f64` reads back; the value itself is the answer otherwise.
    decimal.parse().unwrap_or(value)
}

/// The rank of every member of a population, `None` for what is not a member: 1 plus the
/// number of members with a strictly greater value.
fn ranks(values: impl Iterator<Item = Option<f64>>) -> Vec<Option<usize>> {
    let values: Vec<Option<f64>> = values.collect();
    let mut descending: Vec<f64> = values.iter().flatten().copied().collect();
    descending.sort_unstable_by(|a, b| b.total_cmp(a));
    values
        .iter()
        .map(|value| {
            value.map(|value| {
                1 + descending.partition_point(|&other| other.total_cmp(&value).is_gt())
            })
        })
        .collect()
}

/// The sums of one chunk, or of all of them: one per node and one per edge of D-simple,
/// before normalization. The sum of a masked node is computed and never read.
struct Sums {
    nodes: Vec<f64>,
    pairs: Vec<f64>,
}

impl Sums {
    fn zero(graph: &Graph) -> Self {
        Self {
            nodes: vec![0.0; graph.masked.len()],
            pairs: vec![0.0; graph.incoming.len()],
        }
    }

    fn add(&mut self, other: &Self) {
        for (sum, value) in self.nodes.iter_mut().zip(&other.nodes) {
            *sum += value;
        }
        for (sum, value) in self.pairs.iter_mut().zip(&other.pairs) {
            *sum += value;
        }
    }
}

/// D-simple as flat adjacency lists, and the sources of the traversals.
struct Graph {
    masked: Vec<bool>,
    /// The unmasked nodes, in order: the sources.
    sources: Vec<usize>,
    /// The targets of the edges, grouped by source: those of `v` are at
    /// `outgoing[outgoing_start[v]..outgoing_start[v + 1]]`.
    outgoing: Vec<usize>,
    outgoing_start: Vec<usize>,
    /// The source and the index of the edges, grouped by target in the same way.
    incoming: Vec<(usize, usize)>,
    incoming_start: Vec<usize>,
}

const UNSEEN: usize = usize::MAX;

/// The state of one traversal, reused from one source to the next of a chunk.
struct Traversal {
    distance: Vec<usize>,
    /// The number of shortest chains from the source.
    chains: Vec<f64>,
    /// The shares of the chains that leave the source and go on beyond the node.
    beyond: Vec<f64>,
    /// The nodes reached, in the order they were: by distance, ascending.
    reached: Vec<usize>,
}

impl Graph {
    fn of(projection: &Projection) -> Self {
        let count = projection.node_count();
        let mut outgoing = Vec::with_capacity(projection.pairs().len());
        let mut outgoing_start = Vec::with_capacity(count + 1);
        let mut incoming = Vec::with_capacity(projection.pairs().len());
        let mut incoming_start = Vec::with_capacity(count + 1);
        for ix in projection.node_indices() {
            outgoing_start.push(outgoing.len());
            outgoing.extend(projection.requirements(ix).map(|target| target.0));
            incoming_start.push(incoming.len());
            incoming.extend(
                projection
                    .incoming(ix)
                    .iter()
                    .map(|&pair| (projection.pair(pair).source.0, pair.0)),
            );
        }
        outgoing_start.push(outgoing.len());
        incoming_start.push(incoming.len());
        Self {
            masked: projection.nodes().iter().map(|node| node.masked).collect(),
            sources: projection
                .node_indices()
                .filter(|&ix| !projection.is_masked(ix))
                .map(|ix| ix.0)
                .collect(),
            outgoing,
            outgoing_start,
            incoming,
            incoming_start,
        }
    }

    /// The sums of the chunk `chunk` of [`CHUNKS`]: the contributions of its sources, added
    /// in the order of the sources.
    fn chunk(&self, chunk: usize) -> Sums {
        let first = chunk * self.sources.len() / CHUNKS;
        let end = (chunk + 1) * self.sources.len() / CHUNKS;
        let mut sums = Sums::zero(self);
        if first == end {
            return sums;
        }
        let count = self.masked.len();
        let mut traversal = Traversal {
            distance: vec![UNSEEN; count],
            chains: vec![0.0; count],
            beyond: vec![0.0; count],
            reached: Vec::with_capacity(count),
        };
        for &source in &self.sources[first..end] {
            self.add_source(source, &mut traversal, &mut sums);
        }
        sums
    }

    /// Adds to `sums` the shares of every shortest chain from `source` to an unmasked node.
    fn add_source(&self, source: usize, traversal: &mut Traversal, sums: &mut Sums) {
        let Traversal {
            distance,
            chains,
            beyond,
            reached,
        } = traversal;

        // Breadth first: the distances and the numbers of shortest chains from the source.
        distance[source] = 0;
        chains[source] = 1.0;
        reached.push(source);
        let mut next = 0;
        while let Some(&from) = reached.get(next) {
            next += 1;
            let step = distance[from] + 1;
            for &to in &self.outgoing[self.outgoing_start[from]..self.outgoing_start[from + 1]] {
                if distance[to] == UNSEEN {
                    distance[to] = step;
                    reached.push(to);
                }
                if distance[to] == step {
                    chains[to] += chains[from];
                }
            }
        }

        // Farthest first: a chain that ends at an unmasked node `to` carries one share, and
        // every share that goes beyond `to` came through one of the edges that enter it on
        // a shortest chain, in proportion to the chains each of them carries.
        for &to in reached.iter().rev() {
            if to == source {
                continue;
            }
            let ends_here = if self.masked[to] { 0.0 } else { 1.0 };
            let per_chain = (ends_here + beyond[to]) / chains[to];
            let step = distance[to];
            for &(from, pair) in
                &self.incoming[self.incoming_start[to]..self.incoming_start[to + 1]]
            {
                if distance[from] != UNSEEN && distance[from] + 1 == step {
                    let share = chains[from] * per_chain;
                    sums.pairs[pair] += share;
                    beyond[from] += share;
                }
            }
            sums.nodes[to] += beyond[to];
        }

        for &node in reached.iter() {
            distance[node] = UNSEEN;
            chains[node] = 0.0;
            beyond[node] = 0.0;
        }
        reached.clear();
    }
}
