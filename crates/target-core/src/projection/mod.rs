//! The projections every analysis reads: D, D-simple and U (`docs/explanation/architecture.md` §5, spec
//! `graph-analytics`).
//!
//! | Projection | Holds | Feeds |
//! |---|---|---|
//! | D | the declared dependency edges, one per class between two nodes | impact, propagation, evidence |
//! | D-simple | one edge per ordered pair of nodes, with the D edges it merges | degrees, depth, betweenness, paths |
//! | U | one undirected edge per unordered pair of nodes | islands, articulation points, bridges, and nothing else |
//!
//! An edge `u → v` means **u requires v**. The nodes are the Component, API and Resource
//! nodes of the content; every other kind, and every containment, ownership and unknown
//! edge, stays out of the three projections and can create no path in them.
//!
//! # Order of operations
//!
//! [`Projection::build`] applies, in this order:
//!
//! 1. the provider set of each API is read from the content: the targets of its
//!    `api-provision` edges, all of them, before anything is left out or masked;
//! 2. every edge from a sole provider to its own API is left out, whatever its class
//!    (`docs/explanation/decisions/0014-self-consumption-and-cycles.md`);
//! 3. self-relations are dropped;
//! 4. the type mask is applied: a component whose declared type is an excluded type is
//!    flagged `masked`. It keeps its edges unchanged and paths cross it
//!    (`docs/explanation/decisions/0010-excluded-types-pass-through.md`): the mask removes nothing from D,
//!    D-simple or U, and each metric decides what it does not count.
//!
//! Every stored edge that is not in D is listed by [`Projection::dropped`] with the reason.
//!
//! # Order, and why no graph library
//!
//! Nodes are numbered in the order of their ids, D edges in the order of their edge ids, and
//! D-simple and U edges in the order of their ends. Every adjacency list is sorted. The
//! result therefore does not depend on the order of the nodes and edges of the content, and
//! a traversal that follows the lists visits in id order.
//!
//! The structure is plain sorted vectors, not a `petgraph::StableDiGraph`. The projection is
//! built once and never mutated (a what-if builds another, [`Projection::without`]), so stable indices under removal
//! buy nothing; the analyses need dense indices in id order, both directions of D-simple and
//! the merged class edges of each pair, which `petgraph` would only hold beside its own
//! indices; and the algorithms the catalogue needs are written in this crate in any case
//! (`clippy.toml` bans the recursive ones of `petgraph`). No dependency is added.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::AnalysisConfig;
use crate::model::{Content, EdgeClass};

#[cfg(test)]
pub(crate) mod tests;

/// The classes of the edges of D.
pub const DEPENDENCY_CLASSES: [EdgeClass; 4] = [
    EdgeClass::Technical,
    EdgeClass::Infrastructure,
    EdgeClass::ApiConsumption,
    EdgeClass::ApiProvision,
];

/// The kinds of the nodes of D, as a node writes its kind.
pub const PROJECTED_KINDS: [&str; 3] = [KIND_API, KIND_COMPONENT, KIND_RESOURCE];

const KIND_API: &str = "api";
const KIND_COMPONENT: &str = "component";
const KIND_RESOURCE: &str = "resource";

/// Why a content has no projection.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    /// Two nodes carry the same id.
    #[error("the node id `{0}` occurs more than once")]
    DuplicateNode(String),
    /// Two edges carry the same id.
    #[error("the edge id `{0}` occurs more than once")]
    DuplicateEdge(String),
}

/// The index of a node of the projection. Nodes are numbered from 0 in the order of their ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeIx(pub usize);

/// The index of an edge of D. Edges are numbered from 0 in the order of their edge ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeIx(pub usize);

/// The index of an edge of D-simple. Numbered from 0 in the order of source, then target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PairIx(pub usize);

/// The index of an edge of U. Numbered from 0 in the order of its lower end, then its higher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkIx(pub usize);

/// What a node of D is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    /// An API.
    Api,
    /// A component.
    Component,
    /// A resource.
    Resource,
}

impl NodeKind {
    /// The kind as the catalog and the filters write it, in lower case.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Api => KIND_API,
            Self::Component => KIND_COMPONENT,
            Self::Resource => KIND_RESOURCE,
        }
    }

    fn of(kind: &str) -> Option<Self> {
        match kind {
            KIND_API => Some(Self::Api),
            KIND_COMPONENT => Some(Self::Component),
            KIND_RESOURCE => Some(Self::Resource),
            _ => None,
        }
    }
}

/// One node of the projections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectedNode {
    /// The node id.
    pub id: String,
    /// What the node is.
    pub kind: NodeKind,
    /// Whether the node has an excluded type. A masked node stays in D, D-simple and U and
    /// paths cross it; it is never a target and never counted.
    pub masked: bool,
}

/// One edge of D: one declared dependency class between two nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyEdge {
    /// The edge id, as the content stores it.
    pub id: String,
    /// The node that requires the other.
    pub source: NodeIx,
    /// The node that is required.
    pub target: NodeIx,
    /// The class of the edge.
    pub class: EdgeClass,
}

/// One edge of D-simple: every D edge from one node to another, merged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleEdge {
    /// The node that requires the other.
    pub source: NodeIx,
    /// The node that is required.
    pub target: NodeIx,
    /// The D edges the pair merges, in the order of their ids. Never empty.
    pub edges: Vec<EdgeIx>,
}

/// One edge of U: the D-simple edges between two nodes, in either direction, merged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndirectedEdge {
    /// The end with the lower index.
    pub a: NodeIx,
    /// The end with the higher index.
    pub b: NodeIx,
    /// The D-simple edges the link merges: one, or one in each direction. Never empty.
    pub pairs: Vec<PairIx>,
}

/// Why a stored edge is not in D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DropReason {
    /// A containment edge: an attribute, never a dependency.
    Containment,
    /// An ownership edge: an attribute, never a dependency.
    Ownership,
    /// An edge of a relation type the mapping does not know.
    UnknownRelation,
    /// A dependency edge with an end that is not a Component, API or Resource node.
    EndOutsideProjection,
    /// A dependency edge from the only declared provider of an API to that API.
    SoleProviderSelfConsumption,
    /// A dependency edge from a node to itself.
    SelfRelation,
}

/// One stored edge that is not in D.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedEdge {
    /// The edge id, as the content stores it.
    pub id: String,
    /// The class of the edge.
    pub class: EdgeClass,
    /// Why it is not in D.
    pub reason: DropReason,
}

/// D, D-simple and U of one content under one configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Projection {
    excluded_types: BTreeSet<String>,
    nodes: Vec<ProjectedNode>,
    index: BTreeMap<String, NodeIx>,
    edges: Vec<DependencyEdge>,
    pairs: Vec<SimpleEdge>,
    outgoing: Vec<Vec<PairIx>>,
    incoming: Vec<Vec<PairIx>>,
    links: Vec<UndirectedEdge>,
    neighbours: Vec<Vec<NodeIx>>,
    incident: Vec<Vec<LinkIx>>,
    providers: BTreeMap<NodeIx, Vec<String>>,
    dropped: Vec<DroppedEdge>,
}

impl Projection {
    /// Builds the three projections of `content` under `config`.
    ///
    /// The content may list its nodes and edges in any order.
    ///
    /// # Errors
    ///
    /// Fails when two nodes or two edges of the content share an id.
    pub fn build(content: &Content, config: &AnalysisConfig) -> Result<Self, ProjectionError> {
        let (nodes, index) = project_nodes(content, config)?;

        let mut stored: Vec<_> = content.edges.iter().collect();
        stored.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        if let Some(pair) = stored.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(ProjectionError::DuplicateEdge(pair[0].id.clone()));
        }

        // Step 1: the provider sets, read from every stored provision edge.
        let mut declared_providers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for edge in &stored {
            if edge.class == EdgeClass::ApiProvision {
                declared_providers
                    .entry(edge.source.as_str())
                    .or_default()
                    .insert(edge.target.as_str());
            }
        }
        let sole_provider_of = |api: &str| {
            declared_providers
                .get(api)
                .filter(|providers| providers.len() == 1)
                .and_then(|providers| providers.first().copied())
        };

        let mut edges = Vec::new();
        let mut dropped = Vec::new();
        for edge in stored {
            let ends = index
                .get(&edge.source)
                .copied()
                .zip(index.get(&edge.target).copied());
            let reason = match edge.class {
                EdgeClass::Containment => Some(DropReason::Containment),
                EdgeClass::Ownership => Some(DropReason::Ownership),
                EdgeClass::Unknown => Some(DropReason::UnknownRelation),
                EdgeClass::Technical
                | EdgeClass::Infrastructure
                | EdgeClass::ApiConsumption
                | EdgeClass::ApiProvision => {
                    if ends.is_none() {
                        Some(DropReason::EndOutsideProjection)
                    } else if edge.source != edge.target
                        && sole_provider_of(&edge.target) == Some(edge.source.as_str())
                    {
                        // Step 2.
                        Some(DropReason::SoleProviderSelfConsumption)
                    } else if edge.source == edge.target {
                        // Step 3.
                        Some(DropReason::SelfRelation)
                    } else {
                        None
                    }
                }
            };
            match (reason, ends) {
                (None, Some((source, target))) => edges.push(DependencyEdge {
                    id: edge.id.clone(),
                    source,
                    target,
                    class: edge.class,
                }),
                (reason, _) => dropped.push(DroppedEdge {
                    id: edge.id.clone(),
                    class: edge.class,
                    reason: reason.unwrap_or(DropReason::EndOutsideProjection),
                }),
            }
        }

        let providers = declared_providers
            .iter()
            .filter_map(|(api, providers)| {
                let api = index.get(*api).copied()?;
                (nodes[api.0].kind == NodeKind::Api).then(|| {
                    let listed = providers.iter().map(|&id| id.to_owned()).collect();
                    (api, listed)
                })
            })
            .collect();

        Ok(Self::assemble(
            config.excluded_types.clone(),
            nodes,
            index,
            edges,
            providers,
            dropped,
        ))
    }

    /// D-simple, U and every adjacency list, from the nodes and the edges of D.
    fn assemble(
        excluded_types: BTreeSet<String>,
        nodes: Vec<ProjectedNode>,
        index: BTreeMap<String, NodeIx>,
        edges: Vec<DependencyEdge>,
        providers: BTreeMap<NodeIx, Vec<String>>,
        dropped: Vec<DroppedEdge>,
    ) -> Self {
        let pairs = merge_pairs(&edges);
        let mut outgoing = vec![Vec::new(); nodes.len()];
        let mut incoming = vec![Vec::new(); nodes.len()];
        for (position, pair) in pairs.iter().enumerate() {
            outgoing[pair.source.0].push(PairIx(position));
            incoming[pair.target.0].push(PairIx(position));
        }
        // `pairs` is sorted by source then target: `outgoing` is already in target order.
        for list in &mut incoming {
            list.sort_unstable_by_key(|pair: &PairIx| pairs[pair.0].source);
        }

        let links = merge_links(&pairs);
        let mut neighbours = vec![Vec::new(); nodes.len()];
        let mut incident = vec![Vec::new(); nodes.len()];
        for (position, link) in links.iter().enumerate() {
            neighbours[link.a.0].push(link.b);
            neighbours[link.b.0].push(link.a);
            incident[link.a.0].push(LinkIx(position));
            incident[link.b.0].push(LinkIx(position));
        }
        for list in &mut neighbours {
            list.sort_unstable();
        }
        for (node, list) in incident.iter_mut().enumerate() {
            list.sort_unstable_by_key(|link: &LinkIx| other_end(&links[link.0], NodeIx(node)));
        }

        Self {
            excluded_types,
            nodes,
            index,
            edges,
            pairs,
            outgoing,
            incoming,
            links,
            neighbours,
            incident,
            providers,
            dropped,
        }
    }

    /// The projections without the nodes `removed_nodes` and the D edges `removed_edges`:
    /// the mask of a what-if. Nothing of `self`, and nothing of the content it was built
    /// from, is changed.
    ///
    /// A removed node goes with every edge that has it as an end. The nodes that stay keep
    /// their id, their kind and their type mask, in the same order, under new indices: an
    /// index of `self` is not an index of the result, and [`Projection::index_of`] maps by
    /// id. The decisions of [`Projection::build`] stand as they were taken on the content:
    /// the declared providers of an API are still those the content declares, an edge left
    /// out of D stays out, and a removed provider makes no other provider a sole one. An
    /// index that is not one of `self` removes nothing.
    #[must_use]
    pub fn without(
        &self,
        removed_nodes: &BTreeSet<NodeIx>,
        removed_edges: &BTreeSet<EdgeIx>,
    ) -> Self {
        let mut renumbered: Vec<Option<NodeIx>> = Vec::with_capacity(self.nodes.len());
        let mut nodes = Vec::new();
        for (position, node) in self.nodes.iter().enumerate() {
            if removed_nodes.contains(&NodeIx(position)) {
                renumbered.push(None);
            } else {
                renumbered.push(Some(NodeIx(nodes.len())));
                nodes.push(node.clone());
            }
        }
        let kept = |ix: NodeIx| renumbered.get(ix.0).copied().flatten();
        let index = nodes
            .iter()
            .enumerate()
            .map(|(position, node)| (node.id.clone(), NodeIx(position)))
            .collect();
        // The edges stay in the order of their ids.
        let edges = self
            .edges
            .iter()
            .enumerate()
            .filter(|(position, _)| !removed_edges.contains(&EdgeIx(*position)))
            .filter_map(|(_, edge)| {
                Some(DependencyEdge {
                    id: edge.id.clone(),
                    source: kept(edge.source)?,
                    target: kept(edge.target)?,
                    class: edge.class,
                })
            })
            .collect();
        let providers = self
            .providers
            .iter()
            .filter_map(|(api, providers)| Some((kept(*api)?, providers.clone())))
            .collect();
        Self::assemble(
            self.excluded_types.clone(),
            nodes,
            index,
            edges,
            providers,
            self.dropped.clone(),
        )
    }

    /// The excluded types the mask was applied with.
    #[must_use]
    pub const fn excluded_types(&self) -> &BTreeSet<String> {
        &self.excluded_types
    }

    /// The nodes of D, D-simple and U, masked ones included, in the order of their ids. The
    /// position of a node is its [`NodeIx`].
    #[must_use]
    pub fn nodes(&self) -> &[ProjectedNode] {
        &self.nodes
    }

    /// The node at `ix`.
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn node(&self, ix: NodeIx) -> &ProjectedNode {
        &self.nodes[ix.0]
    }

    /// The index of the node `id`, when it is a node of the projection.
    #[must_use]
    pub fn index_of(&self, id: &str) -> Option<NodeIx> {
        self.index.get(id).copied()
    }

    /// Every node index, in order.
    pub fn node_indices(&self) -> impl DoubleEndedIterator<Item = NodeIx> + use<> {
        (0..self.nodes.len()).map(NodeIx)
    }

    /// Whether the node at `ix` has an excluded type.
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn is_masked(&self, ix: NodeIx) -> bool {
        self.nodes[ix.0].masked
    }

    /// The masked nodes, in order.
    pub fn masked(&self) -> impl Iterator<Item = NodeIx> + '_ {
        self.node_indices().filter(|&ix| self.is_masked(ix))
    }

    /// The number of nodes, masked ones included.
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// `n`: the number of unmasked nodes of D.
    #[must_use]
    pub fn unmasked_count(&self) -> usize {
        self.nodes.iter().filter(|node| !node.masked).count()
    }

    /// The number of masked nodes: the excluded count every output states.
    #[must_use]
    pub fn masked_count(&self) -> usize {
        self.nodes.len() - self.unmasked_count()
    }

    /// The edges of D, parallel classes kept, in the order of their ids. The position of an
    /// edge is its [`EdgeIx`].
    #[must_use]
    pub fn edges(&self) -> &[DependencyEdge] {
        &self.edges
    }

    /// The index of the D edge `id`, when it is an edge of D.
    #[must_use]
    pub fn edge_index_of(&self, id: &str) -> Option<EdgeIx> {
        // The edges are in the order of their ids.
        self.edges
            .binary_search_by(|edge| edge.id.as_str().cmp(id))
            .ok()
            .map(EdgeIx)
    }

    /// The D edge at `ix`.
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn edge(&self, ix: EdgeIx) -> &DependencyEdge {
        &self.edges[ix.0]
    }

    /// The edges of D-simple, in the order of source, then target. The position of an edge is
    /// its [`PairIx`].
    #[must_use]
    pub fn pairs(&self) -> &[SimpleEdge] {
        &self.pairs
    }

    /// The D-simple edge at `ix`.
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn pair(&self, ix: PairIx) -> &SimpleEdge {
        &self.pairs[ix.0]
    }

    /// The D-simple edge from `source` to `target`, when one is declared.
    #[must_use]
    pub fn pair_between(&self, source: NodeIx, target: NodeIx) -> Option<PairIx> {
        let outgoing = self.outgoing.get(source.0)?;
        outgoing
            .binary_search_by_key(&target, |pair| self.pairs[pair.0].target)
            .ok()
            .map(|position| outgoing[position])
    }

    /// The D-simple edges that leave `ix`, in the order of their targets: what `ix` requires.
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn outgoing(&self, ix: NodeIx) -> &[PairIx] {
        &self.outgoing[ix.0]
    }

    /// The D-simple edges that enter `ix`, in the order of their sources: what requires `ix`.
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn incoming(&self, ix: NodeIx) -> &[PairIx] {
        &self.incoming[ix.0]
    }

    /// The nodes `ix` requires directly, masked ones included, in order.
    pub fn requirements(&self, ix: NodeIx) -> impl Iterator<Item = NodeIx> + '_ {
        self.outgoing(ix)
            .iter()
            .map(|pair| self.pairs[pair.0].target)
    }

    /// The nodes that require `ix` directly, masked ones included, in order.
    pub fn dependents(&self, ix: NodeIx) -> impl Iterator<Item = NodeIx> + '_ {
        self.incoming(ix)
            .iter()
            .map(|pair| self.pairs[pair.0].source)
    }

    /// The ids of the D edges a D-simple edge merges, in order: its evidence.
    pub fn edge_ids(&self, ix: PairIx) -> impl Iterator<Item = &str> + '_ {
        self.pair(ix)
            .edges
            .iter()
            .map(|edge| self.edges[edge.0].id.as_str())
    }

    /// The edges of U, in the order of their lower end, then their higher. The position of an
    /// edge is its [`LinkIx`]. U says which nodes are joined and nothing about propagation.
    #[must_use]
    pub fn links(&self) -> &[UndirectedEdge] {
        &self.links
    }

    /// The U edge at `ix`.
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn link(&self, ix: LinkIx) -> &UndirectedEdge {
        &self.links[ix.0]
    }

    /// The neighbours of `ix` in U, masked ones included, in order.
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn neighbours(&self, ix: NodeIx) -> &[NodeIx] {
        &self.neighbours[ix.0]
    }

    /// The U edges at `ix`, in the order of their other ends: position for position, the
    /// edges that lead to [`Projection::neighbours`].
    ///
    /// # Panics
    ///
    /// When `ix` is not an index of this projection.
    #[must_use]
    pub fn incident(&self, ix: NodeIx) -> &[LinkIx] {
        &self.incident[ix.0]
    }

    /// The ids of the D edges a U edge merges, in order: its evidence.
    #[must_use]
    pub fn link_edge_ids(&self, ix: LinkIx) -> Vec<&str> {
        let mut ids: Vec<&str> = self
            .link(ix)
            .pairs
            .iter()
            .flat_map(|&pair| self.edge_ids(pair))
            .collect();
        ids.sort_unstable();
        ids
    }

    /// The declared providers of the API at `api`, as node ids in order, read from the
    /// content before anything was left out or masked. A provider is listed whether or not
    /// it is a node of the projection. Empty for a node that is not an API or has none.
    #[must_use]
    pub fn declared_providers(&self, api: NodeIx) -> &[String] {
        self.providers.get(&api).map_or(&[], Vec::as_slice)
    }

    /// Whether the API at `api` has several declared providers.
    #[must_use]
    pub fn is_multi_provider_api(&self, api: NodeIx) -> bool {
        self.declared_providers(api).len() > 1
    }

    /// The consumers of the API at `api`, in order: the unmasked sources of the
    /// `api-consumption` edges of D that end at it, and of its `technical` edges, which come
    /// from a `dependsOn` to it. Each source counts once. An edge left out of D gives no
    /// consumer. Empty for a node that is not an API.
    #[must_use]
    pub fn consumers(&self, api: NodeIx) -> Vec<NodeIx> {
        let Some(node) = self.nodes.get(api.0) else {
            return Vec::new();
        };
        if node.kind != NodeKind::Api {
            return Vec::new();
        }
        self.incoming[api.0]
            .iter()
            .map(|pair| &self.pairs[pair.0])
            .filter(|pair| !self.nodes[pair.source.0].masked)
            .filter(|pair| {
                pair.edges.iter().any(|edge| {
                    matches!(
                        self.edges[edge.0].class,
                        EdgeClass::ApiConsumption | EdgeClass::Technical
                    )
                })
            })
            .map(|pair| pair.source)
            .collect()
    }

    /// Every stored edge that is not in D, with the reason, in the order of the edge ids.
    #[must_use]
    pub fn dropped(&self) -> &[DroppedEdge] {
        &self.dropped
    }

    /// The ids of the stored edges left out of D for `reason`, in order.
    pub fn dropped_for(&self, reason: DropReason) -> impl Iterator<Item = &str> + '_ {
        self.dropped
            .iter()
            .filter(move |edge| edge.reason == reason)
            .map(|edge| edge.id.as_str())
    }
}

/// The Component, API and Resource nodes of the content in id order, with the mask.
fn project_nodes(
    content: &Content,
    config: &AnalysisConfig,
) -> Result<(Vec<ProjectedNode>, BTreeMap<String, NodeIx>), ProjectionError> {
    let mut all: Vec<_> = content.nodes.iter().collect();
    all.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    if let Some(pair) = all.windows(2).find(|pair| pair[0].id == pair[1].id) {
        return Err(ProjectionError::DuplicateNode(pair[0].id.clone()));
    }
    let nodes: Vec<ProjectedNode> = all
        .into_iter()
        .filter_map(|node| {
            let kind = NodeKind::of(&node.kind)?;
            // Step 4: the mask. Excluded types are component types, exact names.
            let masked = kind == NodeKind::Component
                && node
                    .entity_type
                    .as_ref()
                    .is_some_and(|declared| config.excluded_types.contains(declared));
            Some(ProjectedNode {
                id: node.id.clone(),
                kind,
                masked,
            })
        })
        .collect();
    let index = nodes
        .iter()
        .enumerate()
        .map(|(position, node)| (node.id.clone(), NodeIx(position)))
        .collect();
    Ok((nodes, index))
}

/// D-simple: the D edges grouped by source and target, in that order.
fn merge_pairs(edges: &[DependencyEdge]) -> Vec<SimpleEdge> {
    let mut grouped: BTreeMap<(NodeIx, NodeIx), Vec<EdgeIx>> = BTreeMap::new();
    for (position, edge) in edges.iter().enumerate() {
        grouped
            .entry((edge.source, edge.target))
            .or_default()
            .push(EdgeIx(position));
    }
    grouped
        .into_iter()
        .map(|((source, target), edges)| SimpleEdge {
            source,
            target,
            edges,
        })
        .collect()
}

/// U: the D-simple edges grouped by their two ends, direction dropped.
fn merge_links(pairs: &[SimpleEdge]) -> Vec<UndirectedEdge> {
    let mut grouped: BTreeMap<(NodeIx, NodeIx), Vec<PairIx>> = BTreeMap::new();
    for (position, pair) in pairs.iter().enumerate() {
        // D holds no self-relation, so the two ends differ.
        let ends = (pair.source.min(pair.target), pair.source.max(pair.target));
        grouped.entry(ends).or_default().push(PairIx(position));
    }
    grouped
        .into_iter()
        .map(|((a, b), pairs)| UndirectedEdge { a, b, pairs })
        .collect()
}

fn other_end(link: &UndirectedEdge, node: NodeIx) -> NodeIx {
    if link.a == node { link.b } else { link.a }
}
