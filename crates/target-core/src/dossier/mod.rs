//! The dossier of one target (spec `target-dossier`; brief §7.3): why it stands out, what
//! its loss could affect, which surfaces to probe, what to ask and what the catalog cannot
//! tell.
//!
//! [`dossier`] reads an [`Analysis`] that was computed once for the snapshot and builds the
//! document of one node. It computes nothing of the whole graph: the members of the blast
//! radius and of the exposure of that one node, which the analysis does not hold, are two
//! traversals, and everything else is read. A service that holds one analysis per snapshot
//! serves any number of dossiers from it.
//!
//! | Section | Read from |
//! |---|---|
//! | target, snapshot, analysis | the node record, the snapshot metadata, the configuration |
//! | why | the labels of the node, with the whole lists their evidence samples |
//! | impact | one reverse traversal: an upper bound over declared dependencies |
//! | exposure | one forward traversal |
//! | surfaces | the stored definition records, the neighbours, the edge betweenness |
//! | questions | four fixed templates, filled with ids and counts of the sections above |
//! | unknowns | four fixed entries, and three that apply to what the sections hold |
//! | confidence | four pass or fail checks, each with its input |
//!
//! An API the target provides is its own surface. The neighbour check of the confidence and
//! the mitigation question do not count it as a neighbour or as a dependent: the nodes that
//! directly require the API take its place. The impact section keeps what D holds.
//!
//! A dossier holds no time but those of the snapshot and no generated prose: every sentence
//! is a fixed wording of this module, filled with ids and counts.
//!
//! Wording (`docs/explanation/decisions/0011-upper-bound-wording.md`): the impact is an "upper bound over
//! declared dependencies"; several declared dependency chains between two nodes are each
//! read as required and say nothing of what a node can do without one of them.

use std::collections::BTreeSet;

use crate::TOOL_VERSION;
use crate::analysis::{Analysis, NodeAnalysis};
use crate::dto::dossier::{
    AnalysisSection, ApiSurface, AttributeCheck, Confidence, ConfidenceLevel, DefinitionSurface,
    DefinitionsCheck, Dossier, EdgeDirection, EdgeScore, EdgeSurface, EdgeSurfaces, Entities,
    Entity, EntityPage, Exposure, Ids, Impact, MultiProviderApi, NeighborsCheck, Operations, Part,
    Question, QuestionTemplate, ResourceSurface, Supporting, Surfaces, TargetSection, Unknown, Why,
};
use crate::dto::targets::{Evidence, LabelId, UPPER_BOUND};
use crate::dto::{AnalysisInfo, SnapshotInfo};
use crate::metrics::reach::{BlastRadius, Reach, Spread};
use crate::model::{
    ApiDefinition, DefinitionFormat, Edge, EdgeClass, Node, ParseStatus, Snapshot, SnapshotId,
};
use crate::normalize::normalized_ref;
use crate::projection::{NodeIx, NodeKind, PairIx, Projection};

mod bounded;
mod document;

#[cfg(test)]
mod tests;

pub use bounded::bounded;
pub use document::{DEFAULT_LIST_LIMIT, document};

/// The most dependency edges the surfaces list when nothing else is asked.
pub const DEFAULT_EDGE_LIMIT: usize = 10;

/// The least share of direct neighbours that must declare a dependency edge themselves for
/// the neighbour check to pass, when nothing else is asked.
pub const DEFAULT_NEIGHBOR_SHARE: f64 = 0.5;

/// The most ids the wording of a question lists. The question carries all of them in
/// `ids`.
pub const QUESTION_ID_LIMIT: usize = 5;

/// The identifier of the unknown every dossier states first.
pub const RUNTIME_REDUNDANCY: &str = "runtime-redundancy";

/// The unknown every dossier states first: the runtime redundancy of the target.
pub const UNKNOWN_RUNTIME_REDUNDANCY: &str = "Runtime redundancy of the target: the catalog cannot show whether it is replicated in \
     production.";

/// The unknown on the criticality of the declared dependencies.
pub const UNKNOWN_DEPENDENCY_CRITICALITY: &str = "Whether each declared dependency is hard or soft: the catalog declares that a dependency \
     exists, not what happens without it. Every declared dependency is read as required.";

/// The unknown on the operations each consumer uses.
pub const UNKNOWN_OPERATION_USAGE: &str = "Which operations each consumer uses: the catalog declares the consumers of an API, not \
     those of its operations.";

/// The unknown on what nobody declared (`docs/explanation/decisions/0011-upper-bound-wording.md`).
pub const UNKNOWN_UNDECLARED: &str = "Undeclared and implicit infrastructure dependencies, such as DNS, identity, the network or \
     a message bus: what nobody declared is in no list and in no count of this dossier, so the \
     real impact can be larger.";

/// The unknown of a target with no dependency edge at all.
pub const UNKNOWN_SPARSE: &str = "No dependency relation is declared around the target, so an empty impact may reflect an \
     incomplete descriptor.";

/// What the unknown of an API with several declared providers says after naming them.
pub const UNKNOWN_MULTI_PROVIDER: &str = ". The catalog does not say whether either one suffices: each declared provider is read as \
     required, and the impact that passes through this API is ambiguous.";

/// What the confidence level describes.
pub const CONFIDENCE_MEANING: &str = "Completeness of the catalog around the target, from four pass or fail checks. It describes \
     what the catalog declares; it does not say how likely a failure is.";

/// What the entity page link is when there is one.
const ENTITY_PAGE_NOTE: &str = "The entity page of the target in Backstage.";

/// What the target section says when no base URL is configured.
pub const NO_BASE_URL: &str = "No app base URL is configured: no link to the entity page.";

/// The reason of the definition surface of an API the snapshot holds no record for.
const NO_DEFINITION_RECORD: &str = "the snapshot holds no definition record for this API";

/// What a dossier is told beside the snapshot and its analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct DossierOptions {
    /// The base URL of the Backstage app, for the link to the entity page. `None` or empty:
    /// no link.
    pub app_base_url: Option<String>,
    /// The most dependency edges the surfaces list.
    pub edge_limit: usize,
    /// The least share of direct neighbours that must declare a dependency edge themselves,
    /// between 0 and 1. A value outside is read as the nearest bound.
    pub neighbor_share_threshold: f64,
}

impl Default for DossierOptions {
    fn default() -> Self {
        Self {
            app_base_url: None,
            edge_limit: DEFAULT_EDGE_LIMIT,
            neighbor_share_threshold: DEFAULT_NEIGHBOR_SHARE,
        }
    }
}

/// Why no dossier was made. No partial document is given.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DossierError {
    /// The ref names no entity of the snapshot.
    #[error("not found: `{entity_ref}` is not an entity of the snapshot {snapshot}")]
    NotFound {
        /// The ref, as it was read.
        entity_ref: String,
        /// The snapshot that was searched.
        snapshot: SnapshotId,
    },
    /// The ref names an entity that is not a node of the dependency projection.
    #[error(
        "invalid: `{entity_ref}` is a {kind}, and a {kind} is not a target: a dossier exists \
         for a Component, an API or a Resource"
    )]
    NotATarget {
        /// The ref.
        entity_ref: String,
        /// The kind of the entity, as people write it.
        kind: String,
    },
    /// The ref names a component of an excluded type.
    #[error(
        "invalid: `{entity_ref}` has the type `{excluded_type}`, and `{excluded_type}` is an \
         excluded type: its nodes are crossed by dependency chains and are never a target"
    )]
    ExcludedType {
        /// The ref.
        entity_ref: String,
        /// The excluded type the entity declares.
        excluded_type: String,
    },
}

impl DossierError {
    /// Whether the ref names nothing the snapshot holds (`404` over HTTP). Every other
    /// refusal is an invalid request (`400`).
    #[must_use]
    pub const fn is_not_found(&self) -> bool {
        matches!(self, Self::NotFound { .. })
    }
}

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

const fn kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Api => "api",
        NodeKind::Component => "component",
        NodeKind::Resource => "resource",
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

/// The name of a parse status, as the snapshot writes it.
#[must_use]
pub const fn status_name(status: ParseStatus) -> &'static str {
    match status {
        ParseStatus::Parsed => "parsed",
        ParseStatus::Partial => "partial",
        ParseStatus::NoOperations => "no-operations",
        ParseStatus::UnresolvedPlaceholder => "unresolved-placeholder",
        ParseStatus::UnsupportedFormat => "unsupported-format",
        ParseStatus::Invalid => "invalid",
        ParseStatus::LimitExceeded => "limit-exceeded",
        ParseStatus::Missing => "missing",
    }
}

/// Whether a status says the operations of the definition are all in the snapshot.
const fn fully_parsed(status: ParseStatus) -> bool {
    matches!(status, ParseStatus::Parsed | ParseStatus::NoOperations)
}

/// A system, a domain or a group as a question names it: the name alone in the default
/// namespace, `namespace/name` elsewhere.
fn short_name(entity_ref: &str) -> &str {
    let rest = entity_ref
        .split_once(':')
        .map_or(entity_ref, |(_, rest)| rest);
    rest.strip_prefix("default/").unwrap_or(rest)
}

/// One part of a URL path, percent-encoded: everything but unreserved characters.
fn path_segment(part: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(part.len());
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    encoded
}

/// The link to the entity page: `<base>/catalog/<namespace>/<kind>/<name>`, the three in
/// lower case as the node id holds them.
fn entity_page(base_url: Option<&str>, id: &str) -> EntityPage {
    let base = base_url
        .map(|base| base.trim().trim_end_matches('/'))
        .filter(|base| !base.is_empty());
    let parts = id.split_once(':').and_then(|(kind, rest)| {
        rest.split_once('/')
            .map(|(namespace, name)| (kind, namespace, name))
    });
    match (base, parts) {
        (Some(base), Some((kind, namespace, name))) => EntityPage {
            url: Some(format!(
                "{base}/catalog/{}/{}/{}",
                path_segment(namespace),
                path_segment(kind),
                path_segment(name)
            )),
            base_url: Some(base.to_owned()),
            note: ENTITY_PAGE_NOTE.to_owned(),
        },
        (base, _) => EntityPage {
            url: None,
            base_url: base.map(str::to_owned),
            note: NO_BASE_URL.to_owned(),
        },
    }
}

/// The wording of a question, in pieces.
#[derive(Default)]
struct Phrase(Vec<Part>);

impl Phrase {
    fn text(mut self, wording: impl Into<String>) -> Self {
        self.0.push(Part::Text(wording.into()));
        self
    }

    fn id(mut self, id: impl Into<String>) -> Self {
        self.0.push(Part::Id(id.into()));
        self
    }

    /// `a`, `b` and `c`: the first [`QUESTION_ID_LIMIT`] ids, then how many more of
    /// `what`.
    fn ids(mut self, ids: &[String], what: &str) -> Self {
        let shown = &ids[..ids.len().min(QUESTION_ID_LIMIT)];
        let more = ids.len() - shown.len();
        for (position, id) in shown.iter().enumerate() {
            if position > 0 {
                let last = position + 1 == shown.len() && more == 0;
                self = self.text(if last { " and " } else { ", " });
            }
            self = self.id(id.clone());
        }
        if more > 0 {
            self = self.text(format!(" and {more} more {what}"));
        }
        self
    }

    /// The wording as one text, each id between backticks.
    fn written(&self) -> String {
        let mut written = String::new();
        for part in &self.0 {
            match part {
                Part::Text(wording) => written.push_str(wording),
                Part::Id(id) => {
                    written.push('`');
                    written.push_str(id);
                    written.push('`');
                }
            }
        }
        written
    }

    fn question(
        self,
        template: QuestionTemplate,
        ids: impl IntoIterator<Item = String>,
    ) -> Question {
        let ids: BTreeSet<String> = ids.into_iter().collect();
        Question {
            template,
            text: self.written(),
            parts: self.0,
            ids: ids.into_iter().collect(),
        }
    }

    fn unknown(self, id: &str, ids: impl IntoIterator<Item = String>) -> Unknown {
        let ids: BTreeSet<String> = ids.into_iter().collect();
        Unknown {
            id: id.to_owned(),
            text: self.written(),
            parts: self.0,
            ids: ids.into_iter().collect(),
        }
    }
}

/// `1 team`, `3 teams`.
fn counted(number: usize, noun: &str) -> String {
    if number == 1 {
        format!("1 {noun}")
    } else {
        format!("{number} {noun}s")
    }
}

/// The dossier of the entity `entity_ref` of `snapshot`, read from `analysis`, the analysis
/// of that snapshot. The ref is read as the catalog model reads one: in any case, the
/// default namespace implied.
///
/// # Errors
///
/// [`DossierError::NotFound`] when the snapshot holds no such entity;
/// [`DossierError::NotATarget`] and [`DossierError::ExcludedType`] when it holds one that
/// is not a target.
pub fn dossier(
    snapshot: &Snapshot,
    analysis: &Analysis,
    entity_ref: &str,
    options: &DossierOptions,
) -> Result<Dossier, DossierError> {
    let id = normalized_ref(entity_ref).unwrap_or_else(|| entity_ref.trim().to_lowercase());
    let declared = node_record(snapshot, &id);
    let target = analysis
        .projection()
        .index_of(&id)
        .and_then(|ix| analysis.node(ix).map(|node| (ix, node)));
    let Some((ix, node)) = target else {
        return Err(match declared {
            None => DossierError::NotFound {
                entity_ref: id,
                snapshot: snapshot.id.clone(),
            },
            Some(declared) if analysis.projection().index_of(&id).is_some() => {
                DossierError::ExcludedType {
                    entity_ref: id,
                    excluded_type: declared.entity_type.clone().unwrap_or_default(),
                }
            }
            Some(declared) => DossierError::NotATarget {
                entity_ref: id,
                kind: kind_text(&declared.kind),
            },
        });
    };
    Ok(Builder {
        snapshot,
        analysis,
        projection: analysis.projection(),
        options,
        ix,
        node,
        declared,
    }
    .build())
}

/// The record of the node `id`. The nodes of a snapshot are in the order of their ids; one
/// that was not put in canonical form is searched from end to end.
fn node_record<'a>(snapshot: &'a Snapshot, id: &str) -> Option<&'a Node> {
    let nodes = &snapshot.content.nodes;
    nodes
        .binary_search_by(|node| node.id.as_str().cmp(id))
        .ok()
        .and_then(|position| nodes.get(position))
        .or_else(|| nodes.iter().find(|node| node.id == id))
}

/// The record of the edge `id`, as [`node_record`].
fn edge_record<'a>(snapshot: &'a Snapshot, id: &str) -> Option<&'a Edge> {
    let edges = &snapshot.content.edges;
    edges
        .binary_search_by(|edge| edge.id.as_str().cmp(id))
        .ok()
        .and_then(|position| edges.get(position))
        .or_else(|| edges.iter().find(|edge| edge.id == id))
}

struct Builder<'a> {
    snapshot: &'a Snapshot,
    analysis: &'a Analysis,
    projection: &'a Projection,
    options: &'a DossierOptions,
    ix: NodeIx,
    node: &'a NodeAnalysis,
    declared: Option<&'a Node>,
}

impl Builder<'_> {
    fn id(&self, ix: NodeIx) -> &str {
        &self.projection.node(ix).id
    }

    fn ids(&self, nodes: &[NodeIx]) -> Ids {
        Ids::of(nodes.iter().map(|&ix| self.id(ix).to_owned()).collect())
    }

    fn entity(&self, ix: NodeIx) -> Entity {
        let attributes = self.analysis.attributes();
        Entity {
            entity_ref: self.id(ix).to_owned(),
            kind: kind_name(self.projection.node(ix).kind).to_owned(),
            system: attributes.system(ix).map(str::to_owned),
            domain: attributes.domain(ix).map(str::to_owned),
            owner: attributes.owner(ix).map(str::to_owned),
        }
    }

    fn entities(&self, nodes: &[NodeIx]) -> Entities {
        Entities::of(nodes.iter().map(|&ix| self.entity(ix)).collect())
    }

    fn carries(&self, ix: NodeIx, label: LabelId) -> bool {
        self.analysis
            .node(ix)
            .is_some_and(|node| node.labels.iter().any(|found| found.id == label))
    }

    /// The nodes of an excluded type reached from the target along `next`, in order.
    fn crossed<I>(&self, next: impl Fn(NodeIx) -> I) -> Vec<NodeIx>
    where
        I: Iterator<Item = NodeIx>,
    {
        let mut seen: BTreeSet<NodeIx> = BTreeSet::from([self.ix]);
        let mut queue = vec![self.ix];
        while let Some(at) = queue.pop() {
            for neighbour in next(at) {
                if seen.insert(neighbour) {
                    queue.push(neighbour);
                }
            }
        }
        seen.into_iter()
            .filter(|&ix| self.projection.is_masked(ix))
            .collect()
    }

    fn build(&self) -> Dossier {
        let mut reach = self.analysis.reach();
        let blast = reach.blast_radius(self.ix).unwrap_or_default();
        let spread = reach.spread(&blast.nodes);
        let exposed = reach
            .exposure(self.ix)
            .map(|exposure| exposure.nodes)
            .unwrap_or_default();

        let surfaces = self.surfaces();
        let questions = self.questions(&surfaces, &reach);
        Dossier {
            target: self.target(),
            snapshot: SnapshotInfo::of(self.snapshot),
            analysis: self.analysis_section(),
            why: self.why(&blast, &spread, &reach),
            impact: self.impact(&blast, &spread),
            exposure: self.exposure(&exposed),
            unknowns: self.unknowns(&surfaces, &blast),
            confidence: self.confidence(&surfaces),
            surfaces,
            questions,
        }
    }

    fn target(&self) -> TargetSection {
        let id = self.id(self.ix);
        let attributes = self.analysis.attributes();
        let declared = self.declared;
        let (namespace, name) = id
            .split_once(':')
            .and_then(|(_, rest)| rest.split_once('/'))
            .unwrap_or(("", id));
        let section = TargetSection {
            entity_ref: id.to_owned(),
            kind: kind_name(self.projection.node(self.ix).kind).to_owned(),
            entity_type: declared.and_then(|node| node.entity_type.clone()),
            name: declared.map_or_else(|| name.to_owned(), |node| node.name.clone()),
            namespace: declared.map_or_else(|| namespace.to_owned(), |node| node.namespace.clone()),
            title: declared.and_then(|node| node.title.clone()),
            owner: attributes.owner(self.ix).map(str::to_owned),
            system: attributes.system(self.ix).map(str::to_owned),
            domain: attributes.domain(self.ix).map(str::to_owned),
            lifecycle: declared.and_then(|node| node.lifecycle.clone()),
            not_declared: Vec::new(),
            platform: self.analysis.config().platform_entities.contains(id),
            entity_page: entity_page(self.options.app_base_url.as_deref(), id),
        };
        let not_declared = [
            ("type", section.entity_type.is_none()),
            ("owner", section.owner.is_none()),
            ("system", section.system.is_none()),
            ("domain", section.domain.is_none()),
            ("lifecycle", section.lifecycle.is_none()),
        ]
        .into_iter()
        .filter(|(_, missing)| *missing)
        .map(|(name, _)| name.to_owned())
        .collect();
        TargetSection {
            not_declared,
            ..section
        }
    }

    fn threshold(&self) -> f64 {
        let asked = self.options.neighbor_share_threshold;
        if asked.is_nan() {
            DEFAULT_NEIGHBOR_SHARE
        } else {
            asked.clamp(0.0, 1.0)
        }
    }

    fn analysis_section(&self) -> AnalysisSection {
        let config = self.analysis.config();
        let info = AnalysisInfo::of(config, self.snapshot);
        AnalysisSection {
            tool_version: TOOL_VERSION.to_owned(),
            excluded_types: info.excluded_types,
            excluded_counts: info.excluded_counts,
            excluded_nodes: count(self.projection.masked_count()),
            thresholds: config.thresholds.into(),
            platform_entities: config.platform_entities.iter().cloned().collect(),
            edge_limit: count(self.options.edge_limit),
            neighbor_share_threshold: self.threshold(),
        }
    }

    fn why(&self, blast: &BlastRadius, spread: &Spread, reach: &Reach<'_>) -> Vec<Why> {
        let sharing = |nodes: &[NodeIx]| {
            let among = reach.spread(nodes);
            Supporting {
                nodes: self.ids(nodes),
                systems: Ids::of(among.systems.ids),
                owners: Ids::of(among.owners.ids),
            }
        };
        self.node
            .labels
            .iter()
            .map(|label| {
                let supporting = match (&label.evidence, label.id) {
                    (Evidence::Rank { .. }, LabelId::FanOutHub) => Supporting {
                        nodes: self.ids(&self.node.fan_out.direct),
                        ..Supporting::default()
                    },
                    (Evidence::Rank { .. }, _) => Supporting {
                        nodes: self.ids(&self.node.fan_in.direct),
                        ..Supporting::default()
                    },
                    (Evidence::Sharing { .. }, LabelId::SharedApi) => {
                        sharing(&self.projection.consumers(self.ix))
                    }
                    (Evidence::Sharing { .. }, _) => sharing(&self.node.fan_in.direct),
                    (Evidence::BlastRadius { .. }, _) => Supporting {
                        nodes: self.ids(&blast.nodes),
                        systems: Ids::of(spread.systems.ids.clone()),
                        owners: Ids::of(spread.owners.ids.clone()),
                    },
                    (Evidence::Cycle { .. }, _) => Supporting {
                        nodes: self.ids(self.cycle()),
                        ..Supporting::default()
                    },
                    // A betweenness and a `separated` are values of the target itself.
                    (Evidence::Transit { .. } | Evidence::Separation { .. }, _) => {
                        Supporting::default()
                    }
                };
                Why {
                    label: label.clone(),
                    supporting,
                }
            })
            .collect()
    }

    /// The members of the reported cycle of the target, in order; empty when it is in none.
    fn cycle(&self) -> &[NodeIx] {
        self.analysis
            .structure()
            .cycles()
            .iter()
            .find(|cycle| cycle.members.binary_search(&self.ix).is_ok())
            .map_or(&[], |cycle| cycle.members.as_slice())
    }

    fn multi_provider(&self, api: NodeIx) -> MultiProviderApi {
        MultiProviderApi {
            api: self.id(api).to_owned(),
            providers: Ids::of(self.projection.declared_providers(api).to_vec()),
        }
    }

    fn impact(&self, blast: &BlastRadius, spread: &Spread) -> Impact {
        let counts = |map: &std::collections::BTreeMap<String, usize>| {
            map.iter()
                .map(|(key, &nodes)| (key.clone(), count(nodes)))
                .collect()
        };
        Impact {
            qualifier: UPPER_BOUND.to_owned(),
            direct: self.ids(&self.node.fan_in.direct),
            via_excluded_type: self.ids(&self.node.fan_in.via_excluded),
            transitive: self.entities(&blast.nodes),
            systems: Ids::of(spread.systems.ids.clone()),
            domains: Ids::of(spread.domains.ids.clone()),
            owners: Ids::of(spread.owners.ids.clone()),
            by_kind: blast
                .breakdown
                .by_kind
                .iter()
                .map(|(&kind, &nodes)| (kind_name(kind).to_owned(), count(nodes)))
                .collect(),
            by_system: counts(&blast.breakdown.by_system),
            by_domain: counts(&blast.breakdown.by_domain),
            by_owner: counts(&blast.breakdown.by_owner),
            undeclared_system: count(spread.systems.undeclared),
            undeclared_owner: count(spread.owners.undeclared),
            through_excluded_type: self.ids(&self.crossed(|at| self.projection.dependents(at))),
            through_multi_provider_api: blast
                .through_multi_provider_api
                .iter()
                .map(|&api| self.multi_provider(api))
                .collect(),
        }
    }

    fn exposure(&self, exposed: &[NodeIx]) -> Exposure {
        let shared: Vec<NodeIx> = exposed
            .iter()
            .copied()
            .filter(|&ix| self.carries(ix, LabelId::SharedResource))
            .collect();
        Exposure {
            direct: self.ids(&self.node.fan_out.direct),
            via_excluded_type: self.ids(&self.node.fan_out.via_excluded),
            transitive: self.entities(exposed),
            shared_resources: self.ids(&shared),
            through_excluded_type: self.ids(&self.crossed(|at| self.projection.requirements(at))),
        }
    }

    fn definition(&self, api: &str) -> (DefinitionSurface, Operations) {
        let record: Option<&ApiDefinition> = self.snapshot.content.definitions.get(api);
        record.map_or_else(
            || {
                (
                    DefinitionSurface {
                        format: DefinitionFormat::Unknown,
                        status: ParseStatus::Missing,
                        reason: NO_DEFINITION_RECORD.to_owned(),
                        fully_parsed: false,
                    },
                    Operations::default(),
                )
            },
            |record| {
                (
                    DefinitionSurface {
                        format: record.format,
                        status: record.status,
                        reason: record.reason.clone(),
                        fully_parsed: fully_parsed(record.status),
                    },
                    Operations {
                        count: count(record.operations.len()),
                        operations: record.operations.clone(),
                    },
                )
            },
        )
    }

    fn api_surface(&self, api: NodeIx) -> ApiSurface {
        let id = self.id(api);
        let (definition, operations) = self.definition(id);
        ApiSurface {
            api: id.to_owned(),
            is_target: api == self.ix,
            api_type: node_record(self.snapshot, id).and_then(|node| node.entity_type.clone()),
            providers: Ids::of(self.projection.declared_providers(api).to_vec()),
            consumers: self.entities(&self.projection.consumers(api)),
            definition,
            operations,
        }
    }

    fn resource_surface(&self, resource: NodeIx) -> ResourceSurface {
        let id = self.id(resource);
        let required_by: Vec<NodeIx> = self
            .projection
            .dependents(resource)
            .filter(|&dependent| dependent != self.ix && !self.projection.is_masked(dependent))
            .collect();
        ResourceSurface {
            resource: id.to_owned(),
            is_target: resource == self.ix,
            resource_type: node_record(self.snapshot, id).and_then(|node| node.entity_type.clone()),
            shared: self.carries(resource, LabelId::SharedResource),
            required_by: self.entities(&required_by),
        }
    }

    fn edge_surface(&self, pair_ix: PairIx, direction: EdgeDirection) -> Option<EdgeSurface> {
        let pair = self.projection.pair(pair_ix);
        let score = self.analysis.betweenness().pair(pair_ix)?;
        let other = match direction {
            EdgeDirection::Outgoing => pair.target,
            EdgeDirection::Incoming => pair.source,
        };
        Some(EdgeSurface {
            source: self.id(pair.source).to_owned(),
            target: self.id(pair.target).to_owned(),
            direction,
            classes: pair
                .edges
                .iter()
                .map(|&edge| self.projection.edge(edge).class.as_str().to_owned())
                .collect(),
            edge_ids: self
                .projection
                .edge_ids(pair_ix)
                .map(str::to_owned)
                .collect(),
            excluded_type_end: self.projection.is_masked(other),
            betweenness: EdgeScore {
                value: score.value,
                before_normalization: score.before_normalization,
                rank: score.rank.map(count),
            },
            labels: self.analysis.pair_labels(pair_ix).to_vec(),
        })
    }

    fn surfaces(&self) -> Surfaces {
        let projection = self.projection;
        let kind = projection.node(self.ix).kind;

        let apis: Vec<NodeIx> = match kind {
            NodeKind::Api => vec![self.ix],
            // An API requires its provider: the provision edges that end at the target.
            NodeKind::Component => projection
                .incoming(self.ix)
                .iter()
                .map(|&pair| projection.pair(pair))
                .filter(|pair| projection.node(pair.source).kind == NodeKind::Api)
                .filter(|pair| {
                    pair.edges
                        .iter()
                        .any(|&edge| projection.edge(edge).class == EdgeClass::ApiProvision)
                })
                .map(|pair| pair.source)
                .collect(),
            NodeKind::Resource => Vec::new(),
        };
        let resources: Vec<NodeIx> = if kind == NodeKind::Resource {
            vec![self.ix]
        } else {
            self.node
                .fan_out
                .direct
                .iter()
                .copied()
                .filter(|&required| projection.node(required).kind == NodeKind::Resource)
                .collect()
        };

        let mut edges: Vec<EdgeSurface> = projection
            .incoming(self.ix)
            .iter()
            .map(|&pair| (pair, EdgeDirection::Incoming))
            .chain(
                projection
                    .outgoing(self.ix)
                    .iter()
                    .map(|&pair| (pair, EdgeDirection::Outgoing)),
            )
            .filter_map(|(pair, direction)| self.edge_surface(pair, direction))
            .collect();
        edges.sort_by(|a, b| {
            b.betweenness
                .value
                .total_cmp(&a.betweenness.value)
                .then_with(|| a.edge_ids.cmp(&b.edge_ids))
        });
        let total = edges.len();
        edges.truncate(self.options.edge_limit);

        Surfaces {
            apis: apis.into_iter().map(|api| self.api_surface(api)).collect(),
            resources: resources
                .into_iter()
                .map(|resource| self.resource_surface(resource))
                .collect(),
            edges: EdgeSurfaces {
                total: count(total),
                limit: count(self.options.edge_limit),
                listed: edges,
            },
        }
    }

    fn questions(&self, surfaces: &Surfaces, reach: &Reach<'_>) -> Vec<Question> {
        let projection = self.projection;
        let attributes = self.analysis.attributes();
        let mut questions = Vec::new();

        // (1) The consumers of each API surface.
        for api in &surfaces.apis {
            let consumers: Vec<&Entity> = api.consumers.entities.iter().collect();
            if consumers.is_empty() {
                continue;
            }
            let system = projection
                .index_of(&api.api)
                .and_then(|ix| attributes.system(ix));
            let mut phrase = Phrase::default().text("If ").id(api.api.clone()).text(
                if consumers.len() == 1 {
                    " is unavailable, does its 1 consumer fail, degrade or serve stale data?"
                        .to_owned()
                } else {
                    format!(
                        " is unavailable, do its {} consumers fail, degrade or serve stale data?",
                        consumers.len()
                    )
                },
            );
            let mut ids: Vec<String> = vec![api.api.clone()];
            ids.extend(consumers.iter().map(|consumer| consumer.entity_ref.clone()));
            if let Some(system) = system {
                // Outside: a consumer that declares another system. One that declares none
                // is not known to be outside.
                let outside: Vec<String> = consumers
                    .iter()
                    .filter(|consumer| {
                        consumer
                            .system
                            .as_deref()
                            .is_some_and(|declared| declared != system)
                    })
                    .map(|consumer| consumer.entity_ref.clone())
                    .collect();
                if !outside.is_empty() {
                    phrase = phrase
                        .text(" Start with consumers outside ")
                        .id(short_name(system))
                        .text(": ")
                        .ids(&outside, "consumers")
                        .text(".");
                    ids.push(system.to_owned());
                }
            }
            questions.push(phrase.question(QuestionTemplate::ApiConsumers, ids));
        }

        // (2) Each shared resource surface.
        for resource in surfaces.resources.iter().filter(|resource| resource.shared) {
            let Some(ix) = projection.index_of(&resource.resource) else {
                continue;
            };
            let dependents: Vec<NodeIx> = projection
                .dependents(ix)
                .filter(|&dependent| !projection.is_masked(dependent))
                .collect();
            let among = reach.spread(&dependents);
            let phrase = Phrase::default()
                .id(resource.resource.clone())
                .text(format!(
                    " is required by components of {} across {}. What happens to each when it \
                     is slow rather than down?",
                    counted(among.owners.ids.len(), "team"),
                    counted(among.systems.ids.len(), "system")
                ));
            let ids = std::iter::once(resource.resource.clone())
                .chain(
                    dependents
                        .iter()
                        .map(|&dependent| self.id(dependent).to_owned()),
                )
                .chain(among.owners.ids)
                .chain(among.systems.ids);
            questions.push(phrase.question(QuestionTemplate::SharedResource, ids));
        }

        // (3) The cycle of the target.
        let members: Vec<String> = self
            .cycle()
            .iter()
            .map(|&member| self.id(member).to_owned())
            .collect();
        if !members.is_empty() {
            let phrase = Phrase::default()
                .ids(&members, "nodes")
                .text(" require each other. Can any of them start alone?");
            questions.push(phrase.question(QuestionTemplate::Cycle, members));
        }

        // (4) The dependents of the target: its direct dependents, an API it provides
        // replaced by what requires that API.
        let (dependents, through) = self.looked_through(&self.node.fan_in.direct);
        let dependents = self.ids(&dependents).ids;
        if !dependents.is_empty() {
            let target = self.id(self.ix).to_owned();
            let one = dependents.len() == 1;
            let phrase = Phrase::default()
                .id(target.clone())
                .text(match (through.is_empty(), one) {
                    (true, true) => " has 1 declared direct dependent: ".to_owned(),
                    (true, false) => {
                        format!(" has {} declared direct dependents: ", dependents.len())
                    }
                    (false, true) => " has 1 declared dependent, directly or as a consumer of \
                                      an API it provides: "
                        .to_owned(),
                    (false, false) => format!(
                        " has {} declared dependents, directly or as consumers of an API it \
                         provides: ",
                        dependents.len()
                    ),
                })
                .ids(
                    &dependents,
                    if through.is_empty() {
                        "direct dependents"
                    } else {
                        "dependents"
                    },
                )
                .text(if one {
                    ". Does it fail open, serve cached data or treat "
                } else {
                    ". Which of them fail open, serve cached data or treat "
                })
                .id(target.clone())
                .text(" as optional?");
            let ids = std::iter::once(target)
                .chain(dependents)
                .chain(self.ids(&through).ids);
            questions.push(phrase.question(QuestionTemplate::Mitigation, ids));
        }
        questions
    }

    fn unknowns(&self, surfaces: &Surfaces, blast: &BlastRadius) -> Vec<Unknown> {
        let fixed = |id: &str, text: &str| Phrase::default().text(text).unknown(id, []);
        let mut unknowns = vec![
            fixed(RUNTIME_REDUNDANCY, UNKNOWN_RUNTIME_REDUNDANCY),
            fixed("dependency-criticality", UNKNOWN_DEPENDENCY_CRITICALITY),
            fixed("operation-usage", UNKNOWN_OPERATION_USAGE),
            fixed("undeclared-dependencies", UNKNOWN_UNDECLARED),
        ];
        for api in &surfaces.apis {
            if !api.definition.fully_parsed {
                let phrase = Phrase::default()
                    .text("The definition of ")
                    .id(api.api.clone())
                    .text(format!(
                        " has the parse status {}: its operations are missing from the \
                         snapshot, or incomplete.",
                        status_name(api.definition.status)
                    ));
                unknowns.push(phrase.unknown("api-definition", [api.api.clone()]));
            }
        }
        if self.projection.incoming(self.ix).is_empty()
            && self.projection.outgoing(self.ix).is_empty()
        {
            unknowns.push(fixed("sparse-relations", UNKNOWN_SPARSE));
        }
        // On the target, then in its blast radius: an API the target provides is in it.
        let on_target = self
            .projection
            .is_multi_provider_api(self.ix)
            .then_some(self.ix);
        for api in on_target
            .into_iter()
            .chain(blast.through_multi_provider_api.iter().copied())
        {
            let providers = self.projection.declared_providers(api);
            let phrase = Phrase::default()
                .id(self.id(api))
                .text(" declares the providers ")
                .ids(providers, "declared providers")
                .text(UNKNOWN_MULTI_PROVIDER);
            let ids = std::iter::once(self.id(api).to_owned()).chain(providers.iter().cloned());
            unknowns.push(phrase.unknown("multi-provider-api", ids));
        }
        unknowns
    }

    /// Whether the node at `api` is an API the target is a declared provider of: its own
    /// surface, not a neighbour (spec `target-dossier`, "A provided API is looked through").
    fn provides(&self, api: NodeIx) -> bool {
        self.projection.node(api).kind == NodeKind::Api
            && self
                .projection
                .declared_providers(api)
                .iter()
                .any(|provider| provider == self.id(self.ix))
    }

    /// `nodes` with every API the target provides replaced by the unmasked nodes that
    /// directly require that API, the target itself left out; in order, each once. Beside
    /// them, the APIs that were replaced, in order.
    fn looked_through(&self, nodes: &[NodeIx]) -> (Vec<NodeIx>, Vec<NodeIx>) {
        let (mut seen, mut through) = (BTreeSet::new(), BTreeSet::new());
        for &node in nodes {
            if !self.provides(node) {
                seen.insert(node);
                continue;
            }
            through.insert(node);
            let consumers = self
                .analysis
                .node(node)
                .map_or(&[][..], |api| api.fan_in.direct.as_slice());
            seen.extend(
                consumers
                    .iter()
                    .copied()
                    .filter(|&consumer| consumer != self.ix && !self.provides(consumer)),
            );
        }
        (seen.into_iter().collect(), through.into_iter().collect())
    }

    /// Whether the node at `neighbour` declares at least one dependency edge itself: one
    /// edge of D that touches it names it as the entity that declared the relation.
    fn declares(&self, neighbour: NodeIx) -> bool {
        let id = self.id(neighbour);
        self.projection
            .outgoing(neighbour)
            .iter()
            .chain(self.projection.incoming(neighbour))
            .flat_map(|&pair| self.projection.edge_ids(pair))
            .any(|edge| {
                edge_record(self.snapshot, edge).is_some_and(|record| record.declared_by == id)
            })
    }

    fn confidence(&self, surfaces: &Surfaces) -> Confidence {
        let attributes = self.analysis.attributes();
        let attribute = |declared: Option<&str>| AttributeCheck {
            passed: declared.is_some(),
            declared: declared.map(str::to_owned),
        };
        let owner_declared = attribute(attributes.owner(self.ix));
        let system_declared = attribute(attributes.system(self.ix));

        let not_parsed: Vec<String> = surfaces
            .apis
            .iter()
            .filter(|api| !api.definition.fully_parsed)
            .map(|api| api.api.clone())
            .collect();
        let definitions_parsed = DefinitionsCheck {
            passed: not_parsed.is_empty(),
            apis: Ids::of(surfaces.apis.iter().map(|api| api.api.clone()).collect()),
            not_parsed: Ids::of(not_parsed),
        };

        // On both sides. An API the target provides is not one of them: what requires that
        // API stands for it.
        let direct: Vec<NodeIx> = self
            .node
            .fan_in
            .direct
            .iter()
            .chain(&self.node.fan_out.direct)
            .copied()
            .collect();
        let (neighbours, _) = self.looked_through(&direct);
        let declaring: Vec<NodeIx> = neighbours
            .iter()
            .copied()
            .filter(|&neighbour| self.declares(neighbour))
            .collect();
        let threshold = self.threshold();
        // Counts of neighbours are far below 2^53: the casts are exact.
        #[allow(clippy::cast_precision_loss)]
        let enough = declaring.len() as f64 >= threshold * neighbours.len() as f64;
        let neighbors_declaring = NeighborsCheck {
            passed: !neighbours.is_empty() && enough,
            neighbors: self.ids(&neighbours),
            declaring: self.ids(&declaring),
            threshold,
        };

        let failed = [
            owner_declared.passed,
            system_declared.passed,
            definitions_parsed.passed,
            neighbors_declaring.passed,
        ]
        .into_iter()
        .filter(|passed| !passed)
        .count();
        Confidence {
            level: match failed {
                0 => ConfidenceLevel::High,
                1 => ConfidenceLevel::Medium,
                _ => ConfidenceLevel::Low,
            },
            meaning: CONFIDENCE_MEANING.to_owned(),
            failed_checks: count(failed),
            owner_declared,
            system_declared,
            definitions_parsed,
            neighbors_declaring,
        }
    }
}
