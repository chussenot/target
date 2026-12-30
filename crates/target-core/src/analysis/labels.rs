//! The labels and their evidence (spec `graph-analytics`; `docs/explanation/architecture.md` §6).
//!
//! | Label | Carried by | Rule |
//! |---|---|---|
//! | `fan-in-hub`, `fan-out-hub` | node | rank of the `direct` count in the top `p` percent **and** count ≥ floor |
//! | `transit-point` | node | betweenness rank in the top `p` percent, value before normalization ≥ transit floor and above zero, fan-in ≥ 1 and fan-out ≥ 1, `direct` plus `viaExcluded` |
//! | `transit-point` | edge | edge betweenness rank in the top `p` percent of the edge rank population, same floor |
//! | `cluster-coupling` | node, edge | articulation point or bridge of U with `separated ≥ s` (`docs/explanation/decisions/0015-coupling-labels.md`); a bridge labels every `(source, target)` pair it joins |
//! | `cycle-member` | node | member of a reported cycle (`docs/explanation/decisions/0014-self-consumption-and-cycles.md`) |
//! | `shared-resource` | Resource | its direct dependents span ≥ 2 systems or ≥ 2 owners |
//! | `shared-api` | API | its consumers span ≥ 2 systems or ≥ 2 owners |
//! | `potential-spof` | node | blast radius count ≥ floor **and** the transitive dependents span ≥ 2 systems or ≥ 2 owners |
//!
//! A masked node carries no label, and neither does an edge with a masked end
//! (`docs/explanation/decisions/0010-excluded-types-pass-through.md`). The systems and owners a rule counts
//! are those the dependents declare: the node's own are not among them.

use super::{NodeAnalysis, SpreadSize};
use crate::config::Thresholds;
use crate::dto::targets::{Evidence, Group, GroupKind, Label, LabelId, Sample, UPPER_BOUND};
use crate::metrics::Attributes;
use crate::metrics::betweenness::Betweenness;
use crate::metrics::closure::{Attribute, Closures};
use crate::metrics::reach::{Fan, Reach};
use crate::metrics::structure::Structure;
use crate::projection::{NodeIx, NodeKind, PairIx, Projection};

/// The least number of distinct systems, or of distinct owners, that makes dependents
/// "span" a boundary.
const SPAN: usize = 2;

/// A count as an output writes it.
fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

/// A count against a floor.
fn reaches(len: usize, floor: u64) -> bool {
    count(len) >= floor
}

/// The values of one attribute, numbered in the order of the node ids they are.
struct Interned {
    /// The distinct values, sorted.
    names: Vec<String>,
    /// The value of each node, as an index into `names`.
    of: Vec<Option<usize>>,
}

impl Interned {
    fn read(projection: &Projection, attribute: impl Fn(NodeIx) -> Option<String>) -> Self {
        let values: Vec<Option<String>> = projection.node_indices().map(attribute).collect();
        let mut names: Vec<String> = values.iter().flatten().cloned().collect();
        names.sort_unstable();
        names.dedup();
        let of = values
            .iter()
            .map(|value| {
                value
                    .as_ref()
                    .and_then(|value| names.binary_search(value).ok())
            })
            .collect();
        Self { names, of }
    }

    /// The distinct values among `nodes`, in order.
    fn distinct(&self, nodes: &[NodeIx]) -> Vec<usize> {
        let mut found: Vec<usize> = nodes
            .iter()
            .filter_map(|node| self.of.get(node.0).copied().flatten())
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The names of `values`, which index the sorted names in order: the total and the
    /// first ones.
    fn names(&self, values: &[usize]) -> Sample {
        let names: Vec<&String> = values
            .iter()
            .filter_map(|&value| self.names.get(value))
            .collect();
        Sample::of(names.into_iter().cloned())
    }
}

/// The distinct systems, domains and owners among a set of dependents.
struct Spread {
    systems: Vec<usize>,
    domains: Vec<usize>,
    owners: Vec<usize>,
}

impl Spread {
    const fn size(&self) -> SpreadSize {
        SpreadSize {
            systems: self.systems.len(),
            domains: self.domains.len(),
            owners: self.owners.len(),
        }
    }

    /// Whether the dependents span at least two systems or at least two owners.
    const fn spans(&self) -> bool {
        self.systems.len() >= SPAN || self.owners.len() >= SPAN
    }
}

/// What the traversals of one node give: everything of a [`NodeAnalysis`] that needs no
/// rank, and the labels whose rule reads no rank.
pub(super) struct Reached {
    fan_in: Fan,
    fan_out: Fan,
    blast_radius: usize,
    through_multi_provider_api: Vec<NodeIx>,
    exposure: usize,
    direct: SpreadSize,
    transitive: SpreadSize,
    labels: Vec<Label>,
}

/// Writes the labels of one projection under one set of thresholds.
pub(super) struct Labeller<'a> {
    projection: &'a Projection,
    thresholds: &'a Thresholds,
    systems: Interned,
    domains: Interned,
    owners: Interned,
}

impl<'a> Labeller<'a> {
    pub(super) fn new(
        projection: &'a Projection,
        attributes: &'a Attributes,
        thresholds: &'a Thresholds,
    ) -> Self {
        let read = |attribute: fn(&Attributes, NodeIx) -> Option<&str>| {
            Interned::read(projection, |ix| {
                attribute(attributes, ix).map(str::to_owned)
            })
        };
        Self {
            projection,
            thresholds,
            systems: read(Attributes::system),
            domains: read(Attributes::domain),
            owners: read(Attributes::owner),
        }
    }

    fn id(&self, ix: NodeIx) -> String {
        self.projection.node(ix).id.clone()
    }

    /// The ids of `nodes`, which are in order: the total and the first ones.
    fn ids(&self, nodes: &[NodeIx]) -> Sample {
        Sample::of(nodes.iter().map(|&ix| self.id(ix)))
    }

    /// The id of the group of `kind` whose members, in order, are `members`.
    fn group(&self, kind: GroupKind, members: &[NodeIx]) -> Option<String> {
        let smallest = members.first()?;
        Some(Group::id_of(kind, &self.projection.node(*smallest).id))
    }

    /// The island of the node at `ix`: the id of its group and its size.
    fn island(&self, structure: &Structure, ix: NodeIx) -> Option<(String, u64)> {
        let island = structure.islands().get(structure.island_of(ix)?)?;
        Some((
            self.group(GroupKind::Island, &island.members)?,
            count(island.members.len()),
        ))
    }

    fn spread(&self, dependents: &[NodeIx]) -> Spread {
        Spread {
            systems: self.systems.distinct(dependents),
            domains: self.domains.distinct(dependents),
            owners: self.owners.distinct(dependents),
        }
    }

    fn sharing(&self, spread: &Spread, dependents: &[NodeIx]) -> Evidence {
        Evidence::Sharing {
            systems: self.systems.names(&spread.systems),
            owners: self.owners.names(&spread.owners),
            ids: self.ids(dependents),
        }
    }

    /// The size of every blast radius and of every exposure, and the distinct systems,
    /// domains and owners among each blast radius: computed once for all the nodes.
    pub(super) fn closures(&self) -> Closures {
        fn attribute(interned: &Interned) -> Attribute<'_> {
            Attribute {
                of: &interned.of,
                values: interned.names.len(),
            }
        }
        Closures::compute(
            self.projection,
            &[
                attribute(&self.systems),
                attribute(&self.domains),
                attribute(&self.owners),
            ],
        )
    }

    /// What is read of the node at `ix`: its neighbours, by a traversal, and its blast
    /// radius and exposure, from `closures`. `None` for a masked node.
    pub(super) fn reached(
        &self,
        reach: &mut Reach<'_>,
        closures: &Closures,
        ix: NodeIx,
    ) -> Option<Reached> {
        let fan_in = reach.fan_in(ix)?;
        let fan_out = reach.fan_out(ix)?;
        let dependents = closures.dependents(ix)?;
        let exposure = closures.exposure(ix)?;
        let blast_radius = dependents.blast_radius;
        let through_multi_provider_api = dependents.through_multi_provider_api.clone();
        let direct = self.spread(&fan_in.direct);
        // In the order `closures` was given the attributes.
        let among = |attribute: usize| dependents.distinct.get(attribute).cloned();
        let transitive = Spread {
            systems: among(0)?,
            domains: among(1)?,
            owners: among(2)?,
        };

        let mut labels = Vec::new();
        match self.projection.node(ix).kind {
            NodeKind::Resource => {
                if direct.spans() {
                    labels.push(Label::new(
                        LabelId::SharedResource,
                        self.sharing(&direct, &fan_in.direct),
                    ));
                }
            }
            NodeKind::Api => {
                let consumers = self.projection.consumers(ix);
                let among_consumers = self.spread(&consumers);
                if among_consumers.spans() {
                    labels.push(Label::new(
                        LabelId::SharedApi,
                        self.sharing(&among_consumers, &consumers),
                    ));
                }
            }
            NodeKind::Component => {}
        }
        if reaches(blast_radius, self.thresholds.potential_spof_floor) && transitive.spans() {
            labels.push(Label::new(
                LabelId::PotentialSpof,
                Evidence::BlastRadius {
                    value: count(blast_radius),
                    qualifier: UPPER_BOUND.to_owned(),
                    floor: self.thresholds.potential_spof_floor,
                    systems: self.systems.names(&transitive.systems),
                    owners: self.owners.names(&transitive.owners),
                    through_multi_provider_api: self.ids(&through_multi_provider_api),
                },
            ));
        }

        Some(Reached {
            fan_in,
            fan_out,
            blast_radius,
            through_multi_provider_api,
            exposure,
            direct: direct.size(),
            transitive: transitive.size(),
            labels,
        })
    }

    /// The evidence of a hub label, when the count has both the rank and the floor.
    fn hub(
        &self,
        metric: &str,
        neighbours: &[NodeIx],
        rank: usize,
        population: usize,
        floor: u64,
    ) -> Option<Evidence> {
        let top_rank = self.thresholds.top_rank(population);
        (rank <= top_rank && reaches(neighbours.len(), floor)).then(|| Evidence::Rank {
            metric: metric.to_owned(),
            value: count(neighbours.len()),
            floor,
            top_percent: self.thresholds.top_percent,
            top_rank: count(top_rank),
            rank: count(rank),
            population: count(population),
            ids: self.ids(neighbours),
        })
    }

    /// Whether a betweenness reaches the transit floor. A value of zero never does: nothing
    /// transits.
    fn transits(&self, before_normalization: f64) -> bool {
        // A floor beyond 2^53 is beyond any betweenness: the rounding of the cast is moot.
        #[allow(clippy::cast_precision_loss)]
        let floor = self.thresholds.transit_floor as f64;
        before_normalization > 0.0 && before_normalization >= floor
    }

    /// Adds the labels whose rule reads a rank or the shape of the graph, and gives what
    /// the analysis holds: the nodes, and the labels of the edges of D-simple.
    pub(super) fn finish(
        &self,
        reached: Vec<Option<Reached>>,
        structure: &Structure,
        betweenness: &Betweenness,
    ) -> (Vec<Option<NodeAnalysis>>, Vec<Vec<Label>>) {
        let projection = self.projection;
        let thresholds = self.thresholds;
        let population = betweenness.population();

        let fan_in_ranks = ranks(
            reached
                .iter()
                .map(|node| node.as_ref().map(|node| node.fan_in.direct.len())),
        );
        let fan_out_ranks = ranks(
            reached
                .iter()
                .map(|node| node.as_ref().map(|node| node.fan_out.direct.len())),
        );

        let mut nodes: Vec<Option<NodeAnalysis>> = reached
            .into_iter()
            .enumerate()
            .map(|(position, node)| {
                let ix = NodeIx(position);
                let node = node?;
                let fan_in_rank = fan_in_ranks.get(position).copied().flatten()?;
                let fan_out_rank = fan_out_ranks.get(position).copied().flatten()?;
                let score = betweenness.node(ix)?;
                let depth = structure.depth(ix)?;

                let mut labels = node.labels;
                if let Some(evidence) = self.hub(
                    "direct fan-in",
                    &node.fan_in.direct,
                    fan_in_rank,
                    population,
                    thresholds.fan_in_floor,
                ) {
                    labels.push(Label::new(LabelId::FanInHub, evidence));
                }
                if let Some(evidence) = self.hub(
                    "direct fan-out",
                    &node.fan_out.direct,
                    fan_out_rank,
                    population,
                    thresholds.fan_out_floor,
                ) {
                    labels.push(Label::new(LabelId::FanOutHub, evidence));
                }
                let fan_in = node.fan_in.direct.len() + node.fan_in.via_excluded.len();
                let fan_out = node.fan_out.direct.len() + node.fan_out.via_excluded.len();
                let top_rank = thresholds.top_rank(population);
                if score.rank <= top_rank
                    && self.transits(score.before_normalization)
                    && fan_in >= 1
                    && fan_out >= 1
                {
                    labels.push(Label::new(
                        LabelId::TransitPoint,
                        Evidence::Transit {
                            betweenness: score.value,
                            before_normalization: score.before_normalization,
                            floor: thresholds.transit_floor,
                            top_percent: thresholds.top_percent,
                            top_rank: count(top_rank),
                            rank: count(score.rank),
                            population: count(population),
                            fan_in: Some(count(fan_in)),
                            fan_out: Some(count(fan_out)),
                            edge_ids: Vec::new(),
                        },
                    ));
                }

                Some(NodeAnalysis {
                    fan_in: node.fan_in,
                    fan_out: node.fan_out,
                    fan_in_rank,
                    fan_out_rank,
                    blast_radius: node.blast_radius,
                    through_multi_provider_api: node.through_multi_provider_api,
                    exposure: node.exposure,
                    depth,
                    betweenness: score,
                    direct: node.direct,
                    transitive: node.transitive,
                    labels,
                })
            })
            .collect();

        // The shape of the graph: cycles, then the articulation points of U.
        for cycle in structure.cycles() {
            let Some(group) = self.group(GroupKind::Cycle, &cycle.members) else {
                continue;
            };
            let masked = cycle
                .members
                .iter()
                .filter(|&&member| projection.is_masked(member))
                .count();
            // The members are in the group of the document, once: an evidence that listed
            // them would repeat the cycle on each of its members.
            let evidence = Evidence::Cycle {
                group,
                size: count(cycle.members.len()),
                excluded_type_members: count(masked),
                through_multi_provider_api: cycle.through_multi_provider_api,
            };
            for member in &cycle.members {
                if let Some(Some(node)) = nodes.get_mut(member.0) {
                    node.labels
                        .push(Label::new(LabelId::CycleMember, evidence.clone()));
                }
            }
        }
        for point in structure.articulation_points() {
            if !reaches(point.separated, thresholds.separated_floor) {
                continue;
            }
            let Some((island, island_size)) = self.island(structure, point.node) else {
                continue;
            };
            // A masked articulation point is reported and never labelled: it has no entry.
            if let Some(Some(node)) = nodes.get_mut(point.node.0) {
                node.labels.push(Label::new(
                    LabelId::ClusterCoupling,
                    Evidence::Separation {
                        separated: count(point.separated),
                        pieces: point.pieces.iter().copied().map(count).collect(),
                        floor: thresholds.separated_floor,
                        island,
                        island_size,
                        edge_ids: Vec::new(),
                    },
                ));
            }
        }
        for node in nodes.iter_mut().flatten() {
            node.labels.sort_by_key(|label| label.id);
        }

        (nodes, self.pair_labels(structure, betweenness))
    }

    /// The labels of every edge of D-simple. An edge with a masked end has none.
    fn pair_labels(&self, structure: &Structure, betweenness: &Betweenness) -> Vec<Vec<Label>> {
        let projection = self.projection;
        let thresholds = self.thresholds;
        let population = betweenness.edge_population();
        let top_rank = thresholds.top_rank(population);
        let unmasked = |ix: PairIx| {
            let pair = projection.pair(ix);
            !projection.is_masked(pair.source) && !projection.is_masked(pair.target)
        };

        let mut labels: Vec<Vec<Label>> = (0..projection.pairs().len())
            .map(|position| {
                let ix = PairIx(position);
                let mut labels = Vec::new();
                let Some(score) = betweenness.pair(ix) else {
                    return labels;
                };
                // Only an edge of the population has a rank.
                let Some(rank) = score.rank else {
                    return labels;
                };
                if rank <= top_rank && self.transits(score.before_normalization) {
                    labels.push(Label::new(
                        LabelId::TransitPoint,
                        Evidence::Transit {
                            betweenness: score.value,
                            before_normalization: score.before_normalization,
                            floor: thresholds.transit_floor,
                            top_percent: thresholds.top_percent,
                            top_rank: count(top_rank),
                            rank: count(rank),
                            population: count(population),
                            fan_in: None,
                            fan_out: None,
                            edge_ids: projection.edge_ids(ix).map(str::to_owned).collect(),
                        },
                    ));
                }
                labels
            })
            .collect();

        for bridge in structure.bridges() {
            if !reaches(bridge.separated, thresholds.separated_floor) {
                continue;
            }
            let Some((island, island_size)) =
                self.island(structure, projection.link(bridge.link).a)
            else {
                continue;
            };
            let evidence = Evidence::Separation {
                separated: count(bridge.separated),
                pieces: bridge.pieces.iter().copied().map(count).collect(),
                floor: thresholds.separated_floor,
                island,
                island_size,
                edge_ids: projection
                    .link_edge_ids(bridge.link)
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            };
            // A bridge labels every pair it joins: one, or one in each direction.
            for &pair in &projection.link(bridge.link).pairs {
                if !unmasked(pair) {
                    continue;
                }
                if let Some(labels) = labels.get_mut(pair.0) {
                    labels.push(Label::new(LabelId::ClusterCoupling, evidence.clone()));
                }
            }
        }
        for labels in &mut labels {
            labels.sort_by_key(|label| label.id);
        }
        labels
    }
}

/// The rank of every member of a population, `None` for what is not a member: 1 plus the
/// number of members with a strictly greater value.
fn ranks(values: impl Iterator<Item = Option<usize>>) -> Vec<Option<usize>> {
    let values: Vec<Option<usize>> = values.collect();
    let mut descending: Vec<usize> = values.iter().flatten().copied().collect();
    descending.sort_unstable_by(|a, b| b.cmp(a));
    values
        .iter()
        .map(|value| value.map(|value| 1 + descending.partition_point(|&other| other > value)))
        .collect()
}
