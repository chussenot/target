//! The analysis of one snapshot under one configuration: the projections, every metric of
//! the catalogue and the labels with their evidence, computed once and then read
//! (`docs/explanation/architecture.md` §6, spec `graph-analytics`).
//!
//! [`Analysis::compute`] is a function of the content and of the configuration, and of
//! nothing else: it reads no clock and no environment, and gives the same result on any
//! number of threads. What reads an analysis (the targets document, the dossier, the HTTP
//! service) computes nothing of the graph again, except the sets [`Analysis`] does not
//! hold.
//!
//! # What is held, and what is not
//!
//! For every unmasked node: its fan-in and fan-out with their neighbours, the **counts** of
//! its blast radius and of its exposure, its depth, its betweenness, the numbers of distinct
//! systems, domains and owners among its dependents, its ranks and its labels. The members
//! of a blast radius or of an exposure are not held: over every node they are `O(n²)` ids on
//! a connected catalog. A reader that needs the members of one node asks
//! [`Reach`], one traversal.
//!
//! # Cost
//!
//! With `n` nodes and `m` edges of D-simple: `O(n × (n + m))` time for the betweenness, the
//! part that dominates. The sizes of the blast radii and of the exposures of all the nodes
//! are computed together over the condensation, as rows of bits
//! ([`closure`](crate::metrics::closure)): `O((n + m) × n / 64)` word operations, and at
//! worst `n² / 8` bytes of working memory. On a pool, the betweenness and the neighbours of
//! the nodes are shared between the threads and collected in the order of the nodes.

use std::collections::{BTreeMap, BTreeSet};

use rayon::ThreadPool;
use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::config::AnalysisConfig;
use crate::dto::targets::{FacetValue, Facets, Label, LabelId};
use crate::metrics::Attributes;
use crate::metrics::betweenness::{Betweenness, NodeScore};
use crate::metrics::reach::{Fan, Reach};
use crate::metrics::structure::{Depth, Structure};
use crate::model::Content;
use crate::projection::{EdgeIx, NodeIx, PairIx, Projection, ProjectionError};

mod labels;

#[cfg(test)]
mod tests;

/// The numbers of distinct declared systems, domains and owners among a set of dependents.
/// A dependent that declares none adds no distinct value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpreadSize {
    /// The distinct declared systems.
    pub systems: usize,
    /// The distinct declared domains.
    pub domains: usize,
    /// The distinct declared owners.
    pub owners: usize,
}

/// What the analysis holds of one unmasked node.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeAnalysis {
    /// The fan-in, with its neighbours.
    pub fan_in: Fan,
    /// The fan-out, with its neighbours.
    pub fan_out: Fan,
    /// The rank of the `direct` fan-in among the unmasked nodes.
    pub fan_in_rank: usize,
    /// The rank of the `direct` fan-out among the unmasked nodes.
    pub fan_out_rank: usize,
    /// The count of the blast radius: an upper bound over declared dependencies.
    pub blast_radius: usize,
    /// The multi-provider APIs inside the blast radius, in order.
    pub through_multi_provider_api: Vec<NodeIx>,
    /// The count of the exposure.
    pub exposure: usize,
    /// The dependency depth.
    pub depth: Depth,
    /// The betweenness and its rank.
    pub betweenness: NodeScore,
    /// The distinct systems, domains and owners among the direct dependents: the `direct`
    /// fan-in.
    pub direct: SpreadSize,
    /// The distinct systems, domains and owners among the transitive dependents: the blast
    /// radius.
    pub transitive: SpreadSize,
    /// The labels, in the order of their identifiers.
    pub labels: Vec<Label>,
}

/// The sizes of the two rank populations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankPopulations {
    /// The unmasked nodes of D: `n`.
    pub nodes: usize,
    /// The `(source, target)` pairs of D whose two ends are unmasked.
    pub edges: usize,
}

/// How many targets and dependency edges carry a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LabelTally {
    /// The unmasked nodes that carry it.
    pub nodes: usize,
    /// The `(source, target)` pairs of D that carry it.
    pub pairs: usize,
}

/// The analysis of one content under one configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    config: AnalysisConfig,
    projection: Projection,
    attributes: Attributes,
    structure: Structure,
    betweenness: Betweenness,
    betweenness_computed: bool,
    /// By node index; `None` for a masked node.
    nodes: Vec<Option<NodeAnalysis>>,
    /// By index of the edges of D-simple.
    pair_labels: Vec<Vec<Label>>,
    /// The values of the filters of the targets, with their counts.
    facets: Facets,
}

/// The values of one facet, sorted, each with the number of targets that have it.
fn tallied<K: Ord>(values: impl Iterator<Item = K>, name: impl Fn(K) -> String) -> Vec<FacetValue> {
    let mut counts: BTreeMap<K, u64> = BTreeMap::new();
    for value in values {
        *counts.entry(value).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(value, count)| FacetValue {
            value: name(value),
            count,
        })
        .collect()
}

/// The facets of the targets: one pass over the unmasked nodes for each facet.
fn facets(
    projection: &Projection,
    attributes: &Attributes,
    nodes: &[Option<NodeAnalysis>],
) -> Facets {
    let targets = || {
        nodes
            .iter()
            .enumerate()
            .filter_map(|(position, node)| node.as_ref().map(|node| (NodeIx(position), node)))
    };
    let declared = |read: fn(&Attributes, NodeIx) -> Option<&str>| {
        tallied(
            targets().filter_map(|(ix, _)| read(attributes, ix)),
            str::to_owned,
        )
    };
    Facets {
        kind: tallied(
            targets().map(|(ix, _)| projection.node(ix).kind.id()),
            |kind| kind.to_owned(),
        ),
        system: declared(Attributes::system),
        domain: declared(Attributes::domain),
        owner: declared(Attributes::owner),
        label: tallied(
            targets().flat_map(|(_, node)| node.labels.iter().map(|label| label.id)),
            |label| label.id().to_owned(),
        ),
    }
}

impl Analysis {
    /// Analyses `content` under `config` on the calling thread.
    ///
    /// # Errors
    ///
    /// Fails when the content has no projection: two nodes or two edges share an id.
    pub fn compute(content: &Content, config: &AnalysisConfig) -> Result<Self, ProjectionError> {
        Self::run(content, config, None)
    }

    /// Analyses `content` under `config` on the threads of `pool`. The result is the one of
    /// [`Analysis::compute`], bit for bit, whatever the number of threads of the pool.
    ///
    /// # Errors
    ///
    /// Fails when the content has no projection: two nodes or two edges share an id.
    pub fn compute_in(
        content: &Content,
        config: &AnalysisConfig,
        pool: &ThreadPool,
    ) -> Result<Self, ProjectionError> {
        Self::run(content, config, Some(pool))
    }

    fn run(
        content: &Content,
        config: &AnalysisConfig,
        pool: Option<&ThreadPool>,
    ) -> Result<Self, ProjectionError> {
        let projection = Projection::build(content, config)?;
        Ok(Self::of(projection, content, config, pool, true))
    }

    /// The analysis of this content without the nodes `removed_nodes` and the D edges
    /// `removed_edges` of its projection: what a what-if compares with `self`. `content` is
    /// the content `self` was computed from; it is read for the declared attributes and is
    /// not changed, and neither is `self`. The removal is a mask over the projection
    /// ([`Projection::without`]): the indices of the result are its own.
    ///
    /// The betweenness is the costly part. Unless `recompute_betweenness` is set it is left
    /// at zero: the result then says so by [`Analysis::betweenness_computed`], and its
    /// betweenness values, ranks and `transit-point` labels must not be read.
    #[must_use]
    pub fn without(
        &self,
        content: &Content,
        removed_nodes: &BTreeSet<NodeIx>,
        removed_edges: &BTreeSet<EdgeIx>,
        recompute_betweenness: bool,
        pool: Option<&ThreadPool>,
    ) -> Self {
        let projection = self.projection.without(removed_nodes, removed_edges);
        Self::of(
            projection,
            content,
            &self.config,
            pool,
            recompute_betweenness,
        )
    }

    fn of(
        projection: Projection,
        content: &Content,
        config: &AnalysisConfig,
        pool: Option<&ThreadPool>,
        with_betweenness: bool,
    ) -> Self {
        let attributes = Attributes::read(&projection, content);
        let structure = Structure::compute(&projection);
        let labeller = labels::Labeller::new(&projection, &attributes, &config.thresholds);
        // The betweenness, and every blast radius and every exposure at once over the
        // condensation: two functions of the projection, side by side on a pool.
        let betweenness = || match pool {
            _ if !with_betweenness => Betweenness::not_computed(&projection),
            Some(pool) => Betweenness::compute_in(&projection, pool),
            None => Betweenness::compute(&projection),
        };
        let (betweenness, closures) = match pool {
            Some(pool) => pool.join(betweenness, || labeller.closures()),
            None => (betweenness(), labeller.closures()),
        };
        // Then the neighbours of each node. Each node is computed from the projection alone,
        // and an indexed collect keeps the order of the nodes: which thread computed a node
        // changes nothing.
        let reached: Vec<Option<labels::Reached>> = match pool {
            Some(pool) => pool.install(|| {
                (0..projection.node_count())
                    .into_par_iter()
                    .map_init(
                        || Reach::new(&projection, &attributes),
                        |reach, position| labeller.reached(reach, &closures, NodeIx(position)),
                    )
                    .collect()
            }),
            None => {
                let mut reach = Reach::new(&projection, &attributes);
                projection
                    .node_indices()
                    .map(|ix| labeller.reached(&mut reach, &closures, ix))
                    .collect()
            }
        };
        let (nodes, pair_labels) = labeller.finish(reached, &structure, &betweenness);
        let facets = facets(&projection, &attributes, &nodes);

        Self {
            config: config.clone(),
            projection,
            attributes,
            structure,
            betweenness,
            betweenness_computed: with_betweenness,
            nodes,
            pair_labels,
            facets,
        }
    }

    /// The values the filters of the targets can take, each with the number of targets
    /// that have it: computed once, here, and read by every page of the targets.
    #[must_use]
    pub const fn facets(&self) -> &Facets {
        &self.facets
    }

    /// Whether the betweenness of this analysis was computed. It always is, except in the
    /// reduced analysis of a what-if that was not asked to recompute it.
    #[must_use]
    pub const fn betweenness_computed(&self) -> bool {
        self.betweenness_computed
    }

    /// The configuration the analysis was computed under.
    #[must_use]
    pub const fn config(&self) -> &AnalysisConfig {
        &self.config
    }

    /// The projections D, D-simple and U.
    #[must_use]
    pub const fn projection(&self) -> &Projection {
        &self.projection
    }

    /// The declared owner, system and domain of every node.
    #[must_use]
    pub const fn attributes(&self) -> &Attributes {
        &self.attributes
    }

    /// Depth, cycles, islands, articulation points and bridges.
    #[must_use]
    pub const fn structure(&self) -> &Structure {
        &self.structure
    }

    /// Node and edge betweenness.
    #[must_use]
    pub const fn betweenness(&self) -> &Betweenness {
        &self.betweenness
    }

    /// The traversals of the projection, for the members of one blast radius or of one
    /// exposure, which the analysis does not hold.
    #[must_use]
    pub fn reach(&self) -> Reach<'_> {
        Reach::new(&self.projection, &self.attributes)
    }

    /// What the analysis holds of the node at `ix`. `None` for a masked node, which is
    /// never a target, and for an index that is not one of the projection.
    #[must_use]
    pub fn node(&self, ix: NodeIx) -> Option<&NodeAnalysis> {
        self.nodes.get(ix.0).and_then(Option::as_ref)
    }

    /// What the analysis holds of the node with this id.
    #[must_use]
    pub fn node_by_id(&self, id: &str) -> Option<&NodeAnalysis> {
        self.projection.index_of(id).and_then(|ix| self.node(ix))
    }

    /// The targets: every unmasked node, in the order of the node ids.
    pub fn targets(&self) -> impl Iterator<Item = (NodeIx, &NodeAnalysis)> + '_ {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(position, node)| node.as_ref().map(|node| (NodeIx(position), node)))
    }

    /// The labels of the edge of D-simple at `ix`, in the order of their identifiers. Empty
    /// for an edge with a masked end, which is never labelled.
    #[must_use]
    pub fn pair_labels(&self, ix: PairIx) -> &[Label] {
        self.pair_labels.get(ix.0).map_or(&[], Vec::as_slice)
    }

    /// The edges of D-simple that carry a label, in the order of the edges.
    pub fn labelled_pairs(&self) -> impl Iterator<Item = (PairIx, &[Label])> + '_ {
        self.pair_labels
            .iter()
            .enumerate()
            .filter(|(_, labels)| !labels.is_empty())
            .map(|(position, labels)| (PairIx(position), labels.as_slice()))
    }

    /// The sizes of the two rank populations.
    #[must_use]
    pub const fn populations(&self) -> RankPopulations {
        RankPopulations {
            nodes: self.betweenness.population(),
            edges: self.betweenness.edge_population(),
        }
    }

    /// How many targets and dependency edges carry `label`.
    #[must_use]
    pub fn tally(&self, label: LabelId) -> LabelTally {
        let carries = |labels: &[Label]| labels.iter().any(|found| found.id == label);
        LabelTally {
            nodes: self
                .targets()
                .filter(|(_, node)| carries(&node.labels))
                .count(),
            pairs: self
                .pair_labels
                .iter()
                .filter(|labels| carries(labels))
                .count(),
        }
    }
}
