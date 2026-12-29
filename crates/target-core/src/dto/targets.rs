//! The targets document (spec `graph-analytics`, "Target ranking and sorting"; brief §7):
//! every unmasked node of the dependency projection D with each dimension on its own, its
//! labels and their evidence, and the dependency edges that carry a label.
//!
//! There is no composite score (`docs/adr/0012-ranking-without-score.md`): a row holds its
//! dimensions and nothing that combines them. API operations are not rows: an operation has
//! the position of its API.
//!
//! A blast radius is an upper bound over declared dependencies
//! (`docs/adr/0011-upper-bound-wording.md`), and every blast radius of this document says so
//! in its `qualifier`.

use serde::{Deserialize, Serialize};

use super::Envelope;

/// The targets of one snapshot, as `target targets --format json` prints them.
pub type TargetsReport = Envelope<Targets>;

/// What qualifies every blast radius count.
pub const UPPER_BOUND: &str = "upper bound over declared dependencies";

/// The identifier of a label: lower-case kebab form, in JSON, in filters and in evidence.
/// The order of the variants is the order of the identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LabelId {
    /// An articulation point or a bridge of the declared graph that separates enough nodes.
    ClusterCoupling,
    /// A member of a reported cycle.
    CycleMember,
    /// Among the highest direct fan-ins, and at least the floor.
    FanInHub,
    /// Among the highest direct fan-outs, and at least the floor.
    FanOutHub,
    /// Enough transitive dependents, across systems or owners.
    PotentialSpof,
    /// An API whose consumers span systems or owners.
    SharedApi,
    /// A Resource whose direct dependents span systems or owners.
    SharedResource,
    /// Among the highest betweenness values, and at least the floor.
    TransitPoint,
}

impl LabelId {
    /// Every label, in the order of the identifiers.
    pub const ALL: [Self; 8] = [
        Self::ClusterCoupling,
        Self::CycleMember,
        Self::FanInHub,
        Self::FanOutHub,
        Self::PotentialSpof,
        Self::SharedApi,
        Self::SharedResource,
        Self::TransitPoint,
    ];

    /// The identifier.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::ClusterCoupling => "cluster-coupling",
            Self::CycleMember => "cycle-member",
            Self::FanInHub => "fan-in-hub",
            Self::FanOutHub => "fan-out-hub",
            Self::PotentialSpof => "potential-spof",
            Self::SharedApi => "shared-api",
            Self::SharedResource => "shared-resource",
            Self::TransitPoint => "transit-point",
        }
    }

    /// The text meant for people.
    #[must_use]
    pub const fn display_text(self) -> &'static str {
        match self {
            Self::ClusterCoupling => "Cluster coupling",
            Self::CycleMember => "Cycle member",
            Self::FanInHub => "Fan-in hub",
            Self::FanOutHub => "Fan-out hub",
            Self::PotentialSpof => "Potential SPOF",
            Self::SharedApi => "Shared API",
            Self::SharedResource => "Shared resource",
            Self::TransitPoint => "Transit point",
        }
    }

    /// The rule of the label, in words. The thresholds it names are in the evidence.
    #[must_use]
    pub const fn rule(self) -> &'static str {
        match self {
            Self::ClusterCoupling => {
                "An articulation point or a bridge of the declared graph, direction dropped, \
                 whose removal leaves at least s nodes of its own island outside the largest \
                 piece (separated ≥ s). It describes connectivity of the declared graph only."
            }
            Self::CycleMember => {
                "A member of a reported cycle: a group of more than one node that require each \
                 other through declared dependencies. One component with APIs it provides is \
                 not reported."
            }
            Self::FanInHub => {
                "The direct fan-in ranks in the top p percent of the nodes of the dependency \
                 projection and is at least the fan-in floor."
            }
            Self::FanOutHub => {
                "The direct fan-out ranks in the top p percent of the nodes of the dependency \
                 projection and is at least the fan-out floor."
            }
            Self::PotentialSpof => {
                "The blast radius, an upper bound over declared dependencies, counts at least \
                 the Potential SPOF floor, and the transitive dependents span at least 2 \
                 declared systems or at least 2 declared owners."
            }
            Self::SharedApi => {
                "An API whose declared consumers span at least 2 declared systems or at least \
                 2 declared owners."
            }
            Self::SharedResource => {
                "A Resource whose direct dependents span at least 2 declared systems or at \
                 least 2 declared owners."
            }
            Self::TransitPoint => {
                "Transit of declared dependency chains: the betweenness ranks in the top p \
                 percent of its population and is at least the transit floor before \
                 normalization; a node also has at least one dependent and one dependency."
            }
        }
    }

    /// The label with this identifier.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|label| label.id() == id)
    }
}

/// A label with its evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Label {
    /// The identifier.
    pub id: LabelId,
    /// The text meant for people.
    pub display_text: String,
    /// The rule, in words.
    pub rule: String,
    /// The thresholds applied, the values and the supporting ids.
    pub evidence: Evidence,
}

impl Label {
    /// The label `id` with its evidence.
    #[must_use]
    pub fn new(id: LabelId, evidence: Evidence) -> Self {
        Self {
            id,
            display_text: id.display_text().to_owned(),
            rule: id.rule().to_owned(),
            evidence,
        }
    }
}

/// The evidence of a label. `kind` says which rule it supports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Evidence {
    /// `fan-in-hub`, `fan-out-hub`: a count, its rank and its floor.
    Rank {
        /// What is counted: `direct fan-in` or `direct fan-out`.
        metric: String,
        /// The count.
        value: u64,
        /// The floor the count reaches.
        floor: u64,
        /// `p`.
        top_percent: u32,
        /// The last rank inside the top `p` percent of the population.
        top_rank: u64,
        /// 1 plus the number of members of the population with a strictly greater value.
        rank: u64,
        /// The size of the population: the unmasked nodes of D.
        population: u64,
        /// The nodes counted, by ref.
        ids: Vec<String>,
    },
    /// `transit-point`: a betweenness, its rank and its floor.
    Transit {
        /// The betweenness, normalized and rounded to 12 significant digits: what the rank
        /// reads.
        betweenness: f64,
        /// The betweenness before normalization, rounded: what the floor is compared with.
        before_normalization: f64,
        /// The transit floor.
        floor: u64,
        /// `p`.
        top_percent: u32,
        /// The last rank inside the top `p` percent of the population.
        top_rank: u64,
        /// 1 plus the number of members of the population with a strictly greater value.
        rank: u64,
        /// The size of the population: the unmasked nodes of D for a node; for an edge, the
        /// `(source, target)` pairs of D whose two ends are unmasked.
        population: u64,
        /// For a node, its fan-in, `direct` plus `viaExcluded`. Absent on an edge.
        fan_in: Option<u64>,
        /// For a node, its fan-out, `direct` plus `viaExcluded`. Absent on an edge.
        fan_out: Option<u64>,
        /// For an edge, the ids of the class edges of the pair. Empty on a node.
        edge_ids: Vec<String>,
    },
    /// `cluster-coupling`: what the removal separates.
    Separation {
        /// The number of nodes of the island outside its largest piece.
        separated: u64,
        /// The sizes of the pieces the island breaks into, ascending.
        pieces: Vec<u64>,
        /// `s`.
        floor: u64,
        /// For a bridge, every D edge between its two nodes, in both directions and all
        /// classes. Empty on a node.
        edge_ids: Vec<String>,
    },
    /// `cycle-member`: the cycle.
    Cycle {
        /// The members of the cycle, by ref.
        ids: Vec<String>,
        /// The members that have an excluded type, by ref.
        excluded_type_ids: Vec<String>,
        /// Whether the cycle goes through a multi-provider API.
        through_multi_provider_api: bool,
    },
    /// `shared-resource`, `shared-api`: who shares it.
    Sharing {
        /// The distinct declared systems of the dependents, by ref.
        systems: Vec<String>,
        /// The distinct declared owners of the dependents, by ref.
        owners: Vec<String>,
        /// The direct dependents of a Resource, the consumers of an API, by ref.
        ids: Vec<String>,
    },
    /// `potential-spof`: the blast radius and whom it spans.
    BlastRadius {
        /// The count of the blast radius.
        value: u64,
        /// What the count is: an upper bound over declared dependencies.
        qualifier: String,
        /// The potential-SPOF floor.
        floor: u64,
        /// The distinct declared systems of the transitive dependents, by ref.
        systems: Vec<String>,
        /// The distinct declared owners of the transitive dependents, by ref.
        owners: Vec<String>,
        /// The multi-provider APIs inside the blast radius, by ref: each of their provision
        /// edges is read as required.
        through_multi_provider_api: Vec<String>,
    },
}

/// A dimension the targets can be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dimension {
    /// The count of the blast radius.
    BlastRadius,
    /// The count of the exposure.
    Exposure,
    /// The `direct` fan-in.
    FanIn,
    /// The `direct` fan-out.
    FanOut,
    /// The depth above.
    DepthAbove,
    /// The depth below.
    DepthBelow,
    /// The betweenness.
    Betweenness,
    /// The distinct declared systems of the transitive dependents.
    DependentSystems,
    /// The distinct declared owners of the transitive dependents.
    DependentOwners,
}

impl Dimension {
    /// Every dimension.
    pub const ALL: [Self; 9] = [
        Self::BlastRadius,
        Self::Exposure,
        Self::FanIn,
        Self::FanOut,
        Self::DepthAbove,
        Self::DepthBelow,
        Self::Betweenness,
        Self::DependentSystems,
        Self::DependentOwners,
    ];

    /// The name of the dimension, as a sort key.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::BlastRadius => "blast-radius",
            Self::Exposure => "exposure",
            Self::FanIn => "fan-in",
            Self::FanOut => "fan-out",
            Self::DepthAbove => "depth-above",
            Self::DepthBelow => "depth-below",
            Self::Betweenness => "betweenness",
            Self::DependentSystems => "dependent-systems",
            Self::DependentOwners => "dependent-owners",
        }
    }

    /// The dimension with this name.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|dimension| dimension.id() == id)
    }
}

/// Which rows the platform marking selects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlatformFilter {
    /// Every target, marked or not.
    #[default]
    All,
    /// The marked targets only.
    Only,
    /// Every target but the marked ones.
    Hide,
}

/// What was asked of the targets: the order and the filters. Filters select rows and change
/// no value: every value, rank and population is computed on the whole snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetsQuery {
    /// The dimension the targets are sorted by. Ties are in the order of the entity refs.
    pub sort: Dimension,
    /// Whether the greatest value comes first.
    pub descending: bool,
    /// Keep the targets of one of these kinds, in lower case. Empty: every kind.
    pub kinds: Vec<String>,
    /// Keep the targets that declare one of these systems. Empty: every target.
    pub systems: Vec<String>,
    /// Keep the targets whose system declares one of these domains. Empty: every target.
    pub domains: Vec<String>,
    /// Keep the targets that declare one of these owners. Empty: every target.
    pub owners: Vec<String>,
    /// Keep the targets, and the dependency edges, that carry one of these labels. Empty:
    /// every target, and every dependency edge that carries a label.
    pub labels: Vec<LabelId>,
    /// Which rows the platform marking selects.
    pub platform: PlatformFilter,
}

impl Default for TargetsQuery {
    /// By blast radius, the greatest first, and no filter.
    fn default() -> Self {
        Self {
            sort: Dimension::BlastRadius,
            descending: true,
            kinds: Vec::new(),
            systems: Vec::new(),
            domains: Vec::new(),
            owners: Vec::new(),
            labels: Vec::new(),
            platform: PlatformFilter::All,
        }
    }
}

/// The targets of one snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Targets {
    /// The order and the filters asked.
    pub query: TargetsQuery,
    /// The populations of the ranks.
    pub populations: Populations,
    /// The number of nodes of an excluded type: in the projection as pass-through, never a
    /// target and in no count.
    pub excluded_nodes: u64,
    /// The number of targets of the snapshot: the unmasked nodes of D.
    pub total: u64,
    /// The number of targets the filters keep: the length of `targets`.
    pub matched: u64,
    /// The platform marking and what the platform filter did.
    pub platform: PlatformMarking,
    /// How many targets and how many dependency edges of the whole snapshot carry each
    /// label, every label present, in the order of the identifiers. Filters do not change
    /// these counts.
    pub label_counts: Vec<LabelCount>,
    /// The targets the filters keep, in the order asked.
    pub targets: Vec<Target>,
    /// The dependency edges that carry a label, one per `(source, target)` pair, by edge
    /// betweenness descending, then source and target.
    pub edges: Vec<EdgeTarget>,
}

/// The populations of the ranks, and the last rank inside the top `p` percent of each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Populations {
    /// The node ranks: over the unmasked nodes of D. Its size is `n`, the population the
    /// betweenness is normalized by.
    pub nodes: Population,
    /// The edge ranks: over the `(source, target)` pairs of D whose two ends are unmasked.
    pub edges: Population,
}

/// One rank population.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Population {
    /// The number of members.
    pub size: u64,
    /// The last rank inside the top `p` percent: `max(1, ceil(p × size / 100))`.
    pub top_rank: u64,
}

/// The platform marking of one output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlatformMarking {
    /// The number of targets of the snapshot that are marked.
    pub marked: u64,
    /// The configured platform entities that are not a target of this snapshot, by ref.
    pub not_a_target: Vec<String>,
    /// The number of marked targets the platform filter left out. Zero unless the filter
    /// hides them.
    pub filtered_out: u64,
}

/// How many targets and dependency edges carry one label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelCount {
    /// The identifier.
    pub id: LabelId,
    /// The text meant for people.
    pub display_text: String,
    /// The number of targets that carry the label.
    pub targets: u64,
    /// The number of dependency edges, as `(source, target)` pairs, that carry the label.
    pub edges: u64,
}

/// One target: an unmasked node of D, with each dimension on its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The kind, in lower case.
    pub kind: String,
    /// The declared type. Catalog text: untrusted.
    #[serde(rename = "type")]
    pub entity_type: Option<String>,
    /// The name, in its original case.
    pub name: String,
    /// The declared title. Catalog text: untrusted.
    pub title: Option<String>,
    /// The declared owner, by ref.
    pub owner: Option<String>,
    /// The declared system, by ref.
    pub system: Option<String>,
    /// The domain the system declares, by ref.
    pub domain: Option<String>,
    /// Whether the operator marked the entity as a platform entity.
    pub platform: bool,
    /// The blast radius: every node that can reach this one.
    pub blast_radius: BlastRadiusCount,
    /// The exposure: every node this one can reach.
    pub exposure: ExposureCount,
    /// The fan-in: the distinct nodes that require this one.
    pub fan_in: FanCount,
    /// The fan-out: the distinct nodes this one requires.
    pub fan_out: FanCount,
    /// The dependency depth.
    pub depth: DepthCount,
    /// The betweenness.
    pub betweenness: Score,
    /// The distinct declared systems, domains and owners among the dependents.
    pub sharing: SharingCount,
    /// The labels, in the order of the identifiers.
    pub labels: Vec<Label>,
}

/// The count of a blast radius.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlastRadiusCount {
    /// The number of nodes that can reach the target, the target left out.
    pub count: u64,
    /// What the count is: an upper bound over declared dependencies.
    pub qualifier: String,
    /// The multi-provider APIs inside the blast radius, by ref.
    pub through_multi_provider_api: Vec<String>,
}

/// The count of an exposure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExposureCount {
    /// The number of nodes the target can reach, the target left out.
    pub count: u64,
}

/// A fan-in or a fan-out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FanCount {
    /// The number of unmasked direct neighbours.
    pub direct: u64,
    /// The number of unmasked nodes reached only through nodes of an excluded type.
    pub via_excluded: u64,
    /// The rank of `direct` among the unmasked nodes of D.
    pub rank: u64,
}

/// The two depths of a target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DepthCount {
    /// The length of the longest chain of dependents that ends at the target.
    pub above: u64,
    /// The length of the longest chain of dependencies that starts at the target.
    pub below: u64,
}

/// A betweenness and its rank.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Score {
    /// The normalized value, rounded to 12 significant digits: what the rank reads.
    pub value: f64,
    /// The value before normalization, rounded to 12 significant digits.
    pub before_normalization: f64,
    /// 1 plus the number of members of the population with a strictly greater value.
    pub rank: u64,
}

/// The cross-boundary sharing of a target, as counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharingCount {
    /// Among the direct dependents.
    pub direct: SpreadCount,
    /// Among the transitive dependents.
    pub transitive: SpreadCount,
}

/// The numbers of distinct declared systems, domains and owners among a set of dependents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpreadCount {
    /// The distinct declared systems.
    pub systems: u64,
    /// The distinct declared domains.
    pub domains: u64,
    /// The distinct declared owners.
    pub owners: u64,
}

/// One dependency edge that carries a label: a `(source, target)` pair of D.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeTarget {
    /// The node that requires the other, by ref.
    pub source: String,
    /// The node that is required, by ref.
    pub target: String,
    /// The ids of the class edges of the pair.
    pub edge_ids: Vec<String>,
    /// The edge betweenness, shared by the class edges.
    pub betweenness: Score,
    /// The labels, in the order of the identifiers.
    pub labels: Vec<Label>,
}
