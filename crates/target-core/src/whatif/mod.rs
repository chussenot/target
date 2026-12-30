//! What-if removal: what the declared dependency graph says without some of its nodes and
//! edges (spec `graph-analytics`, "What-if removal", "What-if edge removal by edge id",
//! "What-if betweenness recomputed on request"; `docs/explanation/architecture.md` §6 and §7).
//!
//! The removal is a mask over the projection ([`Projection::without`]). The snapshot and
//! the analysis it is compared with are read and never changed, and nothing is stored.
//!
//! | Term | Meaning here |
//! |---|---|
//! | loses a declared dependency directly | requires a removed node, or is the source of a removed edge |
//! | loses a declared dependency transitively | is not in the first list and reaches, in the reduced graph, a node that is |
//! | reduced graph | D, D-simple and U without the removed nodes, their edges and the removed edges |
//!
//! Declared dependencies are conjunctive: every one is read as required. A node is listed
//! as soon as one chain of declared dependencies leads from it to something removed,
//! whatever other chains it has, and the lists are an upper bound over declared
//! dependencies. A node of an excluded type is crossed and never counted
//! (`docs/explanation/decisions/0010-excluded-types-pass-through.md`): one that requires a removed node is
//! not in the direct list, and what reaches it is in the transitive one.
//!
//! An edge is removed by its id, `source class target`: one class between two nodes. The
//! other classes between the same two nodes stay, and the pair stays joined in D-simple and
//! in U while one remains.
//!
//! # Cost
//!
//! [`report`] analyses the reduced graph once: one pair of traversals per node, as
//! [`Analysis::compute`]. The betweenness, the costly part, is recomputed only on request.

use std::collections::{BTreeMap, BTreeSet};

use rayon::ThreadPool;

use crate::TOOL_VERSION;
use crate::analysis::Analysis;
use crate::dto::targets::{Group, GroupKind, Label, LabelId, Sample, UPPER_BOUND};
use crate::dto::whatif::{
    BetweennessChanges, BlastRadiusChanges, CountChange, EdgeLabelChange, EdgeScoreChange,
    GroupChange, GroupChanges, GroupSize, Impact, LabelChanges, NodeScoreChange, Removed,
    RemovedEdge, RemovedNode, TargetLabelChange, WhatIf, WhatIfQuery, WhatIfReport,
};
use crate::dto::{AnalysisInfo, Envelope, SnapshotInfo};
use crate::model::{Content, Snapshot};
use crate::projection::{DropReason, EdgeIx, NodeIx, NodeKind, PairIx, Projection};

mod document;

#[cfg(test)]
mod tests;

pub use document::{DEFAULT_LIST_LIMIT, document};

/// The most nodes and edges one what-if removes, together (`docs/explanation/architecture.md` §7).
pub const MAX_REMOVALS: usize = 50;

/// What a what-if says of the betweenness it did not recompute.
pub const BETWEENNESS_NOT_RECOMPUTED: &str = "Betweenness was not recomputed: this result holds no betweenness value, and the \
     transit-point label was not compared.";

/// What a what-if says of the betweenness it recomputed.
pub const BETWEENNESS_RECOMPUTED: &str = "Node and edge betweenness were recomputed on the reduced graph. A value is listed when \
     its rounded value changes; a removed node or edge is listed with its former value.";

/// A what-if, as it is asked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WhatIfRequest {
    /// The nodes to remove, by ref. Read in lower case.
    pub remove: Vec<String>,
    /// The dependency edges to remove, by edge id: `source class target`.
    pub remove_edges: Vec<String>,
    /// Whether node and edge betweenness are recomputed on the reduced graph.
    pub recompute_betweenness: bool,
}

/// Why a what-if was refused. Nothing is computed and no partial result is given.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WhatIfError {
    /// More removals than [`MAX_REMOVALS`].
    #[error("invalid: {given} removals were asked and at most {max} are accepted")]
    TooMany {
        /// The number of nodes and edges asked.
        given: usize,
        /// [`MAX_REMOVALS`].
        max: usize,
    },
    /// The ref names no entity of the snapshot.
    #[error("not found: `{0}` is not an entity of the snapshot")]
    NodeNotFound(String),
    /// The ref names an entity that is not a node of the dependency projection.
    #[error(
        "invalid: `{id}` is a {kind}, and a {kind} is outside the dependency projection: only \
         a Component, an API or a Resource can be removed"
    )]
    NodeOutsideProjection {
        /// The ref.
        id: String,
        /// The kind of the entity, as people write it.
        kind: String,
    },
    /// The edge id names no edge of the snapshot.
    #[error("not found: `{0}` is not a declared edge of the snapshot")]
    EdgeNotFound(String),
    /// The edge id names an edge of the snapshot that is not in the dependency projection.
    #[error("invalid: the edge `{id}` is outside the dependency projection: {reason}")]
    EdgeOutsideProjection {
        /// The edge id.
        id: String,
        /// Why the edge is not in D, in words.
        reason: &'static str,
    },
    /// A node or an edge is named twice.
    #[error("invalid: `{0}` is named more than once")]
    NamedTwice(String),
    /// An edge is named with one of its ends: the node already takes the edge with it.
    #[error("invalid: the edge `{edge}` is already removed with its end `{node}`")]
    EdgeOfRemovedNode {
        /// The edge id.
        edge: String,
        /// The removed end.
        node: String,
    },
}

impl WhatIfError {
    /// Whether the request named something the snapshot does not hold (`404` over HTTP).
    /// Every other refusal is an invalid request (`400`).
    #[must_use]
    pub const fn is_not_found(&self) -> bool {
        matches!(self, Self::NodeNotFound(_) | Self::EdgeNotFound(_))
    }
}

pub(crate) const fn drop_reason(reason: DropReason) -> &'static str {
    match reason {
        DropReason::Containment => "a containment edge is an attribute, not a dependency",
        DropReason::Ownership => "an ownership edge is an attribute, not a dependency",
        DropReason::UnknownRelation => "its relation type is unknown to the mapping",
        DropReason::EndOutsideProjection => "one of its ends is not a Component, API or Resource",
        DropReason::SoleProviderSelfConsumption => {
            "it goes from the only declared provider of an API to that API"
        }
        DropReason::SelfRelation => "it goes from a node to itself",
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

const fn kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Api => "api",
        NodeKind::Component => "component",
        NodeKind::Resource => "resource",
    }
}

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

/// A request read against one projection: the nodes and the edges of D to mask.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Removal {
    nodes: BTreeSet<NodeIx>,
    edges: BTreeSet<EdgeIx>,
    recompute_betweenness: bool,
}

impl Removal {
    /// Reads `request` against `projection`, the projection of `content`.
    ///
    /// A request that names nothing is read: it removes nothing.
    ///
    /// # Errors
    ///
    /// Fails, removing nothing, when the request names more than [`MAX_REMOVALS`] nodes and
    /// edges, something the snapshot does not hold, something outside the dependency
    /// projection, or the same thing twice (an edge named with one of its ends included).
    pub fn resolve(
        content: &Content,
        projection: &Projection,
        request: &WhatIfRequest,
    ) -> Result<Self, WhatIfError> {
        let given = request.remove.len() + request.remove_edges.len();
        if given > MAX_REMOVALS {
            return Err(WhatIfError::TooMany {
                given,
                max: MAX_REMOVALS,
            });
        }

        let mut nodes = BTreeSet::new();
        for asked in &request.remove {
            let id = asked.trim().to_lowercase();
            let Some(ix) = projection.index_of(&id) else {
                return Err(content.nodes.iter().find(|node| node.id == id).map_or_else(
                    || WhatIfError::NodeNotFound(id.clone()),
                    |node| WhatIfError::NodeOutsideProjection {
                        id: id.clone(),
                        kind: kind_text(&node.kind),
                    },
                ));
            };
            if !nodes.insert(ix) {
                return Err(WhatIfError::NamedTwice(id));
            }
        }

        let mut edges = BTreeSet::new();
        for asked in &request.remove_edges {
            let id = asked.trim().to_lowercase();
            let Some(ix) = projection.edge_index_of(&id) else {
                return Err(projection
                    .dropped()
                    .iter()
                    .find(|dropped| dropped.id == id)
                    .map_or_else(
                        || WhatIfError::EdgeNotFound(id.clone()),
                        |dropped| WhatIfError::EdgeOutsideProjection {
                            id: id.clone(),
                            reason: drop_reason(dropped.reason),
                        },
                    ));
            };
            let edge = projection.edge(ix);
            if let Some(end) = [edge.source, edge.target]
                .into_iter()
                .find(|end| nodes.contains(end))
            {
                return Err(WhatIfError::EdgeOfRemovedNode {
                    edge: id,
                    node: projection.node(end).id.clone(),
                });
            }
            if !edges.insert(ix) {
                return Err(WhatIfError::NamedTwice(id));
            }
        }

        Ok(Self {
            nodes,
            edges,
            recompute_betweenness: request.recompute_betweenness,
        })
    }

    /// The nodes to mask, as indices of the projection the request was read against.
    #[must_use]
    pub const fn nodes(&self) -> &BTreeSet<NodeIx> {
        &self.nodes
    }

    /// The edges of D to mask, as indices of the projection the request was read against.
    #[must_use]
    pub const fn edges(&self) -> &BTreeSet<EdgeIx> {
        &self.edges
    }

    /// Whether nothing is removed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.edges.is_empty()
    }

    /// The analysis of the reduced graph: `analysis`, the analysis of `content`, without
    /// what this removal masks. Neither is changed.
    #[must_use]
    pub fn reduced(
        &self,
        content: &Content,
        analysis: &Analysis,
        pool: Option<&ThreadPool>,
    ) -> Analysis {
        analysis.without(
            content,
            &self.nodes,
            &self.edges,
            self.recompute_betweenness,
            pool,
        )
    }
}

/// The what-if of `snapshot` under `request`: `analysis`, the analysis of that snapshot,
/// compared with the analysis of the reduced graph, computed here on the threads of `pool`
/// when one is given. The result is the same on any number of threads.
///
/// # Errors
///
/// As [`Removal::resolve`]: a refused request gives no partial result.
pub fn report(
    snapshot: &Snapshot,
    analysis: &Analysis,
    request: &WhatIfRequest,
    pool: Option<&ThreadPool>,
) -> Result<WhatIfReport, WhatIfError> {
    let removal = Removal::resolve(&snapshot.content, analysis.projection(), request)?;
    let reduced = removal.reduced(&snapshot.content, analysis, pool);
    Ok(Envelope {
        tool_version: TOOL_VERSION.to_owned(),
        snapshot: SnapshotInfo::of(snapshot),
        analysis: AnalysisInfo::with_labels(analysis.config(), snapshot),
        data: Comparison {
            before: analysis,
            after: &reduced,
            removal: &removal,
        }
        .what_if(),
    })
}

/// The two analyses of one what-if, and how the nodes of the first are numbered in the
/// second.
struct Comparison<'a> {
    before: &'a Analysis,
    after: &'a Analysis,
    removal: &'a Removal,
}

impl Comparison<'_> {
    fn id(&self, ix: NodeIx) -> &str {
        &self.before.projection().node(ix).id
    }

    fn ids(&self, nodes: impl IntoIterator<Item = NodeIx>) -> Vec<String> {
        nodes.into_iter().map(|ix| self.id(ix).to_owned()).collect()
    }

    /// The index in the reduced graph of the node at `ix` of the whole one.
    fn kept(&self, ix: NodeIx) -> Option<NodeIx> {
        self.after.projection().index_of(self.id(ix))
    }

    fn what_if(&self) -> WhatIf {
        let recomputed = self.removal.recompute_betweenness;
        WhatIf {
            query: WhatIfQuery {
                remove: self.ids(self.removal.nodes.iter().copied()),
                remove_edges: self
                    .removal
                    .edges
                    .iter()
                    .map(|&edge| self.before.projection().edge(edge).id.clone())
                    .collect(),
                recompute_betweenness: recomputed,
            },
            removed: self.removed(),
            impact: self.impact(),
            islands: self.islands(),
            cycles: self.cycles(),
            blast_radius: self.blast_radius(),
            labels: self.labels(),
            betweenness: self.betweenness(),
        }
    }

    fn removed(&self) -> Removed {
        let projection = self.before.projection();
        let reduced = self.after.projection();
        Removed {
            nodes: self
                .removal
                .nodes
                .iter()
                .map(|&ix| {
                    let node = projection.node(ix);
                    RemovedNode {
                        entity_ref: node.id.clone(),
                        kind: kind_name(node.kind).to_owned(),
                        excluded_type: node.masked,
                    }
                })
                .collect(),
            edges: self
                .removal
                .edges
                .iter()
                .map(|&ix| {
                    let edge = projection.edge(ix);
                    let still_joined = self
                        .kept(edge.source)
                        .zip(self.kept(edge.target))
                        .is_some_and(|(source, target)| {
                            reduced.pair_between(source, target).is_some()
                        });
                    RemovedEdge {
                        id: edge.id.clone(),
                        source: self.id(edge.source).to_owned(),
                        class: edge.class.as_str().to_owned(),
                        target: self.id(edge.target).to_owned(),
                        pair_still_joined: still_joined,
                    }
                })
                .collect(),
            edges_of_removed_nodes: count(
                projection
                    .edges()
                    .iter()
                    .filter(|edge| {
                        self.removal.nodes.contains(&edge.source)
                            || self.removal.nodes.contains(&edge.target)
                    })
                    .count(),
            ),
        }
    }

    /// The nodes that lose a declared dependency, as indices of the whole graph: those
    /// that do directly, masked ones included, and every node that does, in order.
    fn losers(&self) -> (BTreeSet<NodeIx>, BTreeSet<NodeIx>) {
        let projection = self.before.projection();
        let removed = &self.removal.nodes;
        let mut direct: BTreeSet<NodeIx> = removed
            .iter()
            .flat_map(|&node| projection.dependents(node))
            .filter(|dependent| !removed.contains(dependent))
            .collect();
        direct.extend(
            self.removal
                .edges
                .iter()
                .map(|&edge| projection.edge(edge).source),
        );

        // Against the arrows, never through a removed node. Following a removed edge back
        // leads to its source, which is a start in any case.
        let mut all = direct.clone();
        let mut queue: Vec<NodeIx> = direct.iter().copied().collect();
        while let Some(node) = queue.pop() {
            for dependent in projection.dependents(node) {
                if !removed.contains(&dependent) && all.insert(dependent) {
                    queue.push(dependent);
                }
            }
        }
        (direct, all)
    }

    fn impact(&self) -> Impact {
        let projection = self.before.projection();
        let attributes = self.before.attributes();
        let (seeds, all) = self.losers();
        let unmasked = |ix: &NodeIx| !projection.is_masked(*ix);
        let direct: Vec<NodeIx> = seeds.iter().copied().filter(unmasked).collect();
        let transitive: Vec<NodeIx> = all
            .iter()
            .copied()
            .filter(|ix| !seeds.contains(ix))
            .filter(unmasked)
            .collect();
        let counted: Vec<NodeIx> = all.iter().copied().filter(unmasked).collect();

        let breakdown = self.before.reach().breakdown(&counted);
        let counts = |map: &BTreeMap<String, usize>| -> BTreeMap<String, u64> {
            map.iter()
                .map(|(id, &total)| (id.clone(), count(total)))
                .collect()
        };
        let undeclared = |attribute: &dyn Fn(NodeIx) -> bool| {
            count(counted.iter().filter(|&&ix| !attribute(ix)).count())
        };
        Impact {
            qualifier: UPPER_BOUND.to_owned(),
            count: count(counted.len()),
            by_kind: breakdown
                .by_kind
                .iter()
                .map(|(&kind, &total)| (kind_name(kind).to_owned(), count(total)))
                .collect(),
            by_system: counts(&breakdown.by_system),
            by_domain: counts(&breakdown.by_domain),
            by_owner: counts(&breakdown.by_owner),
            undeclared_system: undeclared(&|ix| attributes.system(ix).is_some()),
            undeclared_owner: undeclared(&|ix| attributes.owner(ix).is_some()),
            through_excluded_type: self
                .ids(all.iter().copied().filter(|&ix| projection.is_masked(ix))),
            through_multi_provider_api: self.ids(
                counted
                    .iter()
                    .copied()
                    .filter(|&ix| projection.is_multi_provider_api(ix)),
            ),
            direct: self.ids(direct),
            transitive: self.ids(transitive),
        }
    }

    /// The change of the groups of one kind. `before` holds the members of each group of
    /// the whole graph, `after` those of the reduced one in its own indices, and `touched`
    /// says which groups of `before` the removal can change.
    fn group_changes(
        &self,
        kind: GroupKind,
        before: &[&[NodeIx]],
        after: &[&[NodeIx]],
        touched: impl Fn(&[NodeIx]) -> bool,
    ) -> GroupChanges {
        let whole_graph = self.before.projection();
        let reduced = self.after.projection();
        // The group of the reduced graph each of its nodes is in.
        let mut group_of: BTreeMap<NodeIx, usize> = BTreeMap::new();
        for (position, members) in after.iter().enumerate() {
            group_of.extend(members.iter().map(|&member| (member, position)));
        }
        let size_of = |members: &[NodeIx], projection: &Projection| {
            members.first().map(|&smallest| GroupSize {
                id: Group::id_of(kind, &projection.node(smallest).id),
                size: count(members.len()),
                excluded_type_members: count(
                    members
                        .iter()
                        .filter(|&&member| projection.is_masked(member))
                        .count(),
                ),
            })
        };

        let mut changed: Vec<GroupChange> = before
            .iter()
            .filter(|members| touched(members))
            .filter_map(|members| {
                let whole = size_of(members, whole_graph)?;
                let removed_members = members
                    .iter()
                    .filter(|member| self.removal.nodes.contains(member))
                    .count();
                let parts: BTreeSet<usize> = members
                    .iter()
                    .filter_map(|&member| self.kept(member))
                    .filter_map(|member| group_of.get(&member).copied())
                    .collect();
                let mut parts: Vec<GroupSize> = parts
                    .into_iter()
                    .filter_map(|part| size_of(after.get(part)?, reduced))
                    .collect();
                parts.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.id.cmp(&b.id)));
                let same = removed_members == 0
                    && matches!(parts.as_slice(), [part] if part.size == whole.size);
                (!same).then(|| GroupChange {
                    before: whole,
                    members: Sample::of(members.iter().map(|&member| self.id(member).to_owned())),
                    excluded_type_members: Sample::of(
                        members
                            .iter()
                            .filter(|&&member| whole_graph.is_masked(member))
                            .map(|&member| self.id(member).to_owned())
                            .collect::<Vec<_>>(),
                    ),
                    removed_members: count(removed_members),
                    gone: parts.is_empty(),
                    after: parts,
                })
            })
            .collect();
        changed.sort_by(|a, b| a.before.id.cmp(&b.before.id));
        GroupChanges {
            before: count(before.len()),
            after: count(after.len()),
            changed,
        }
    }

    /// Whether the removal names a member of `members`, or an edge between two of them.
    fn touches(&self, members: &[NodeIx]) -> bool {
        let projection = self.before.projection();
        let member = |ix: NodeIx| members.binary_search(&ix).is_ok();
        self.removal.nodes.iter().any(|&node| member(node))
            || self.removal.edges.iter().any(|&edge| {
                let edge = projection.edge(edge);
                member(edge.source) && member(edge.target)
            })
    }

    fn islands(&self) -> GroupChanges {
        let members = |analysis: &'_ Analysis| -> Vec<Vec<NodeIx>> {
            analysis
                .structure()
                .islands()
                .iter()
                .map(|island| island.members.clone())
                .collect()
        };
        let (before, after) = (members(self.before), members(self.after));
        self.group_changes(
            GroupKind::Island,
            &before.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            &after.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            |members| self.touches(members),
        )
    }

    fn cycles(&self) -> GroupChanges {
        let members = |analysis: &'_ Analysis| -> Vec<Vec<NodeIx>> {
            analysis
                .structure()
                .cycles()
                .iter()
                .map(|cycle| cycle.members.clone())
                .collect()
        };
        let (before, after) = (members(self.before), members(self.after));
        self.group_changes(
            GroupKind::Cycle,
            &before.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            &after.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            |members| self.touches(members),
        )
    }

    fn blast_radius(&self) -> BlastRadiusChanges {
        let mut changed: Vec<CountChange> = self
            .before
            .targets()
            .filter_map(|(ix, node)| {
                let after = self.after.node(self.kept(ix)?)?;
                (after.blast_radius != node.blast_radius).then(|| CountChange {
                    entity_ref: self.id(ix).to_owned(),
                    before: count(node.blast_radius),
                    after: count(after.blast_radius),
                })
            })
            .collect();
        // The targets come in the order of their refs: ties stay there.
        changed.sort_by_key(|change| std::cmp::Reverse(change.before.abs_diff(change.after)));
        BlastRadiusChanges {
            qualifier: UPPER_BOUND.to_owned(),
            changed,
        }
    }

    fn labels(&self) -> LabelChanges {
        let compared: Vec<LabelId> = LabelId::ALL
            .into_iter()
            .filter(|&label| label != LabelId::TransitPoint || self.removal.recompute_betweenness)
            .collect();
        let carried = |labels: &[Label]| -> BTreeSet<LabelId> {
            labels
                .iter()
                .map(|label| label.id)
                .filter(|label| compared.contains(label))
                .collect()
        };
        let difference = |before: &[Label], after: &[Label]| {
            let (before, after) = (carried(before), carried(after));
            let gained: Vec<LabelId> = after.difference(&before).copied().collect();
            let lost: Vec<LabelId> = before.difference(&after).copied().collect();
            (!gained.is_empty() || !lost.is_empty()).then_some((gained, lost))
        };

        let targets = self
            .before
            .targets()
            .filter_map(|(ix, node)| {
                let after = self.after.node(self.kept(ix)?)?;
                let (gained, lost) = difference(&node.labels, &after.labels)?;
                Some(TargetLabelChange {
                    entity_ref: self.id(ix).to_owned(),
                    gained,
                    lost,
                })
            })
            .collect();

        let projection = self.before.projection();
        let reduced = self.after.projection();
        // The pairs come in the order of source then target.
        let edges = projection
            .pairs()
            .iter()
            .enumerate()
            .filter_map(|(position, pair)| {
                // A pair that is no more is removed: it loses no label, it is gone.
                let kept =
                    reduced.pair_between(self.kept(pair.source)?, self.kept(pair.target)?)?;
                let (gained, lost) = difference(
                    self.before.pair_labels(PairIx(position)),
                    self.after.pair_labels(kept),
                )?;
                Some(EdgeLabelChange {
                    source: self.id(pair.source).to_owned(),
                    target: self.id(pair.target).to_owned(),
                    gained,
                    lost,
                })
            })
            .collect();

        LabelChanges {
            compared,
            targets,
            edges,
        }
    }

    fn betweenness(&self) -> BetweennessChanges {
        if !self.removal.recompute_betweenness {
            return BetweennessChanges {
                recomputed: false,
                note: BETWEENNESS_NOT_RECOMPUTED.to_owned(),
                nodes: Vec::new(),
                edges: Vec::new(),
            };
        }
        let projection = self.before.projection();
        let reduced = self.after.projection();

        let nodes = self
            .before
            .targets()
            .filter_map(|(ix, node)| {
                let before = node.betweenness.value;
                let after = self
                    .kept(ix)
                    .and_then(|kept| self.after.node(kept))
                    .map(|node| node.betweenness.value);
                (after != Some(before)).then(|| NodeScoreChange {
                    entity_ref: self.id(ix).to_owned(),
                    before,
                    after,
                })
            })
            .collect();

        let edges = projection
            .pairs()
            .iter()
            .enumerate()
            .filter_map(|(position, pair)| {
                let ix = PairIx(position);
                let before = self.before.betweenness().pair(ix)?.value;
                let after = self
                    .kept(pair.source)
                    .zip(self.kept(pair.target))
                    .and_then(|(source, target)| reduced.pair_between(source, target))
                    .and_then(|kept| self.after.betweenness().pair(kept))
                    .map(|score| score.value);
                // A pair one of whose class edges is removed is listed in any case.
                let named = pair
                    .edges
                    .iter()
                    .any(|edge| self.removal.edges.contains(edge));
                (named || after != Some(before)).then(|| EdgeScoreChange {
                    source: self.id(pair.source).to_owned(),
                    target: self.id(pair.target).to_owned(),
                    edge_ids: projection.edge_ids(ix).map(str::to_owned).collect(),
                    before,
                    after,
                })
            })
            .collect();

        BetweennessChanges {
            recomputed: true,
            note: BETWEENNESS_RECOMPUTED.to_owned(),
            nodes,
            edges,
        }
    }
}
