//! The targets document (spec `graph-analytics`, "Target ranking and sorting"; brief §7):
//! every unmasked node of the dependency projection D with each dimension on its own, its
//! labels and their evidence, and the dependency edges that carry a label.
//!
//! There is no composite score (`docs/explanation/decisions/0012-ranking-without-score.md`): a row holds its
//! dimensions and nothing that combines them. API operations are not rows: an operation has
//! the position of its API.
//!
//! A blast radius is an upper bound over declared dependencies
//! (`docs/explanation/decisions/0011-upper-bound-wording.md`), and every blast radius of this document says so
//! in its `qualifier`.
//!
//! # Size: linear in the snapshot
//!
//! The document grows with the nodes and edges of the snapshot, never with their square.
//! Three rules keep it so:
//!
//! 1. **A group is listed once.** A cycle or an island is a [`Group`] of
//!    [`Targets::groups`], with a stable id, its size and **all** its members. Groups of one
//!    kind share no member, so the section holds each node at most once per kind. This is
//!    where the full membership lives: the supporting ids of a `cycle-member` or
//!    `cluster-coupling` label are read there, by the group id of the evidence.
//! 2. **Evidence refers and counts.** The [`Evidence`] of a label names its group by id and
//!    carries the numbers of its rule (size, `separated`, piece sizes, rank, population,
//!    thresholds). It never holds the members of a group. The pieces a cut point or a
//!    bridge separates are given as sizes only: their members, listed for every cut point,
//!    would be quadratic.
//! 3. **Every other list of ids is a [`Sample`].** Neighbours, dependents, consumers,
//!    systems, owners and multi-provider APIs, on an evidence or on a target row: the exact
//!    `total`, and the first [`SAMPLE_SIZE`] ids in sorted order. A sample is complete
//!    exactly when `total` equals its length. The whole list of one target is one traversal
//!    of that target (`Analysis::reach`), which is what a view of a single target prints.
//!
//! The lists left whole have a fixed bound per row: the class edges between two nodes.
//! The table and Markdown renderings cap group members as they cap rows.

use serde::{Deserialize, Serialize};

use super::Envelope;

/// The targets of one snapshot, as `target targets --format json` prints them.
pub type TargetsReport = Envelope<Targets>;

/// What qualifies every blast radius count.
pub const UPPER_BOUND: &str = "upper bound over declared dependencies";

/// The most ids a [`Sample`] holds.
pub const SAMPLE_SIZE: usize = 10;

/// A list of ids too long to repeat on every row: its exact size and its first ids.
///
/// `sample` is the first [`SAMPLE_SIZE`] ids of the sorted list. It is the whole list
/// exactly when `total` equals its length; otherwise it must not be read as complete.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sample {
    /// The number of ids of the whole list. Exact.
    pub total: u64,
    /// The first ids of the whole list, sorted: at most [`SAMPLE_SIZE`].
    pub sample: Vec<String>,
}

impl Sample {
    /// The sample of a sorted list: its size, and its first [`SAMPLE_SIZE`] ids.
    #[must_use]
    pub fn of<I>(sorted: I) -> Self
    where
        I: IntoIterator<Item = String>,
        I::IntoIter: ExactSizeIterator,
    {
        let sorted = sorted.into_iter();
        Self {
            total: u64::try_from(sorted.len()).unwrap_or(u64::MAX),
            sample: sorted.take(SAMPLE_SIZE).collect(),
        }
    }

    /// Whether the whole list is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.total == 0
    }

    /// Whether `sample` is the whole list.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        u64::try_from(self.sample.len()).is_ok_and(|held| held == self.total)
    }
}

/// What a group is.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum GroupKind {
    /// A reported cycle: nodes that require each other through declared dependencies.
    Cycle,
    /// An island: a connected part of the declared graph, direction dropped.
    Island,
}

impl GroupKind {
    /// The name of the kind: the prefix of the group ids.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Cycle => "cycle",
            Self::Island => "island",
        }
    }
}

/// A group of nodes that the evidence of labels refers to: listed once, whatever the
/// number of labels that name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = TargetsGroup)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Group {
    /// The id: the kind, a colon, and the smallest member ref. The same snapshot and
    /// configuration give the same id, and two groups of one kind share no member.
    pub id: String,
    /// What the group is.
    pub kind: GroupKind,
    /// The number of members. Exact.
    pub size: u64,
    /// Every member, by ref, sorted, nodes of an excluded type included. The JSON document
    /// holds them all; the table and the Markdown show the first ones and the total.
    pub members: Vec<String>,
    /// The members that have an excluded type, by ref, sorted.
    pub excluded_type_members: Vec<String>,
    /// For a cycle, whether it goes through a multi-provider API. Absent on an island.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub through_multi_provider_api: Option<bool>,
}

impl Group {
    /// The id of the group of `kind` whose smallest member is `smallest_member`.
    #[must_use]
    pub fn id_of(kind: GroupKind, smallest_member: &str) -> String {
        format!("{}:{smallest_member}", kind.id())
    }
}

/// The identifier of a label: lower-case kebab form, in JSON, in filters and in evidence.
/// The order of the variants is the order of the identifiers.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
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
                 piece (separated ≥ s). The island, its pieces and the separated count are \
                 counts of nodes, nodes of an excluded type included. It describes \
                 connectivity of the declared graph only."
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Label {
    /// The identifier.
    pub id: LabelId,
    /// The text meant for people.
    pub display_text: String,
    /// The rule, in words.
    pub rule: String,
    /// The thresholds applied, the values, and the supporting ids as a group id or a
    /// sample.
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
///
/// An evidence is bounded: it holds numbers, the id of a group of [`Targets::groups`], and
/// [`Sample`]s. See the size rules of this module.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Evidence {
    /// `fan-in-hub`, `fan-out-hub`: a count, its rank and its floor.
    #[schema(rename_all = "camelCase")]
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
        /// The nodes counted, by ref: `value` of them.
        ids: Sample,
    },
    /// `transit-point`: a betweenness, its rank and its floor.
    #[schema(rename_all = "camelCase")]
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
        #[schema(required)]
        fan_in: Option<u64>,
        /// For a node, its fan-out, `direct` plus `viaExcluded`. Absent on an edge.
        #[schema(required)]
        fan_out: Option<u64>,
        /// For an edge, the ids of the class edges of the pair. Empty on a node.
        edge_ids: Vec<String>,
    },
    /// `cluster-coupling`: what the removal separates.
    #[schema(rename_all = "camelCase")]
    Separation {
        /// The number of nodes of the island outside its largest piece.
        separated: u64,
        /// The sizes of the pieces the island breaks into, ascending.
        pieces: Vec<u64>,
        /// `s`.
        floor: u64,
        /// The island that breaks: the id of a group of the document.
        island: String,
        /// The number of nodes of that island, nodes of an excluded type included, as in
        /// `separated` and `pieces`.
        island_size: u64,
        /// For a bridge, every D edge between its two nodes, in both directions and all
        /// classes. Empty on a node.
        edge_ids: Vec<String>,
    },
    /// `cycle-member`: the cycle.
    #[schema(rename_all = "camelCase")]
    Cycle {
        /// The cycle: the id of a group of the document, which lists its members.
        group: String,
        /// The number of members of the cycle.
        size: u64,
        /// The number of members that have an excluded type.
        excluded_type_members: u64,
        /// Whether the cycle goes through a multi-provider API.
        through_multi_provider_api: bool,
    },
    /// `shared-resource`, `shared-api`: who shares it.
    #[schema(rename_all = "camelCase")]
    Sharing {
        /// The distinct declared systems of the dependents, by ref.
        systems: Sample,
        /// The distinct declared owners of the dependents, by ref.
        owners: Sample,
        /// The direct dependents of a Resource, the consumers of an API, by ref.
        ids: Sample,
    },
    /// `potential-spof`: the blast radius and whom it spans.
    #[schema(rename_all = "camelCase")]
    BlastRadius {
        /// The count of the blast radius.
        value: u64,
        /// What the count is: an upper bound over declared dependencies.
        qualifier: String,
        /// The potential-SPOF floor.
        floor: u64,
        /// The distinct declared systems of the transitive dependents, by ref.
        systems: Sample,
        /// The distinct declared owners of the transitive dependents, by ref.
        owners: Sample,
        /// The multi-provider APIs inside the blast radius, by ref: each of their provision
        /// edges is read as required.
        through_multi_provider_api: Sample,
    },
}

/// A dimension the targets can be sorted by.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
    /// Keep the targets whose name or title holds this text, whatever the case. Absent: every
    /// target. In lower case in the document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub q: Option<String>,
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
            q: None,
        }
    }
}

/// The targets of one snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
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
    /// The cycles and islands that the evidence of a label of `targets` or of `edges`
    /// names, each once with all its members, by id. A filter that leaves out every label
    /// naming a group leaves out the group.
    pub groups: Vec<Group>,
}

/// One page of the targets, as `GET /api/v1/targets` answers.
pub type TargetsPageReport = Envelope<TargetsPage>;

/// One page of the targets of one snapshot: the document of the command ([`Targets`]) with
/// the rows of one page, and what a page must not repeat left out (spec `http-api`,
/// "Targets page and facets").
///
/// What differs from [`Targets`], and nothing else does:
///
/// - `targets` holds the rows of the page;
/// - there is no `edges`: the labels of a dependency edge are in the dossier of either end;
/// - `groups` holds only the groups that a label of a row of the page names, and each
///   gives its members as a [`Sample`], where the command lists them all;
/// - `facets` and `nextCursor` are members of the page only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetsPage {
    /// The order and the filters asked.
    pub query: TargetsQuery,
    /// The populations of the ranks.
    pub populations: Populations,
    /// The number of nodes of an excluded type: in the projection as pass-through, never a
    /// target and in no count.
    pub excluded_nodes: u64,
    /// The number of targets of the snapshot: the unmasked nodes of D.
    pub total: u64,
    /// The number of targets the filters keep: the rows of every page together.
    pub matched: u64,
    /// The platform marking and what the platform filter did.
    pub platform: PlatformMarking,
    /// How many targets and how many dependency edges of the whole snapshot carry each
    /// label, every label present, in the order of the identifiers. Filters do not change
    /// these counts.
    pub label_counts: Vec<LabelCount>,
    /// The values a filter can take, each with the number of targets of the whole
    /// snapshot that have it. Filters do not change these counts.
    pub facets: Facets,
    /// The rows of the page: the targets the filters keep, in the order asked, from the
    /// position of the cursor, at most `limit` of them.
    pub targets: Vec<Target>,
    /// The cycles and islands that the evidence of a label of a row of this page names,
    /// each once, by id.
    pub groups: Vec<GroupSummary>,
    /// When more targets follow this page: the cursor of the next page. Absent from the
    /// last page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub next_cursor: Option<String>,
}

/// The values of the filters of the targets, each with the number of targets of the whole
/// snapshot that have it (spec `http-api`, "Targets page and facets").
///
/// The counts are over every target of the snapshot, whatever the filters of the request:
/// they do not say how many rows a value would add to a list that is filtered already.
/// A value no target has is not listed, and a target that declares no owner, no system or
/// no domain is counted under no value of that facet: the counts of `kind` add up to the
/// number of targets, the others need not. Computed once, with the analysis.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = TargetsFacets)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Facets {
    /// The kinds, by name: values of the `kind` filter.
    pub kind: Vec<FacetValue>,
    /// The declared systems, by ref: values of the `system` filter.
    pub system: Vec<FacetValue>,
    /// The declared domains of the declared systems, by ref: values of the `domain` filter.
    pub domain: Vec<FacetValue>,
    /// The declared owners, by ref: values of the `owner` filter.
    pub owner: Vec<FacetValue>,
    /// The labels at least one target carries, in the order of the identifiers: values of
    /// the `label` filter.
    pub label: Vec<FacetValue>,
}

/// One value of a facet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = TargetsFacetValue)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FacetValue {
    /// The value, as the filter takes it: a kind, an entity ref or a label identifier.
    /// A ref is catalog text: untrusted.
    pub value: String,
    /// The number of targets of the whole snapshot that have this value. Exact.
    pub count: u64,
}

/// A group as a page names it: what it is and how large, with a sample of its members.
/// The command lists every member ([`Group`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = TargetsGroupSummary)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupSummary {
    /// The id: the kind, a colon, and the smallest member ref.
    pub id: String,
    /// What the group is.
    pub kind: GroupKind,
    /// The number of members. Exact.
    pub size: u64,
    /// The members, by ref, nodes of an excluded type included: their number and the
    /// first ones.
    pub members: Sample,
    /// The members that have an excluded type, by ref: their number and the first ones.
    pub excluded_type_members: Sample,
    /// For a cycle, whether it goes through a multi-provider API. Absent on an island.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub through_multi_provider_api: Option<bool>,
}

impl From<Group> for GroupSummary {
    fn from(group: Group) -> Self {
        Self {
            id: group.id,
            kind: group.kind,
            size: group.size,
            members: Sample::of(group.members),
            excluded_type_members: Sample::of(group.excluded_type_members),
            through_multi_provider_api: group.through_multi_provider_api,
        }
    }
}

/// The populations of the ranks, and the last rank inside the top `p` percent of each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Populations {
    /// The node ranks: over the unmasked nodes of D. Its size is `n`, the population the
    /// betweenness is normalized by.
    pub nodes: Population,
    /// The edge ranks: over the `(source, target)` pairs of D whose two ends are unmasked.
    pub edges: Population,
}

/// One rank population.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Population {
    /// The number of members.
    pub size: u64,
    /// The last rank inside the top `p` percent: `max(1, ceil(p × size / 100))`.
    pub top_rank: u64,
}

/// The platform marking of one output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    /// The entity ref.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    /// The kind, in lower case.
    pub kind: String,
    /// The declared type. Catalog text: untrusted.
    #[serde(rename = "type")]
    #[schema(required)]
    pub entity_type: Option<String>,
    /// The name, in its original case.
    pub name: String,
    /// The declared title. Catalog text: untrusted.
    #[schema(required)]
    pub title: Option<String>,
    /// The declared owner, by ref.
    #[schema(required)]
    pub owner: Option<String>,
    /// The declared system, by ref.
    #[schema(required)]
    pub system: Option<String>,
    /// The domain the system declares, by ref.
    #[schema(required)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlastRadiusCount {
    /// The number of nodes that can reach the target, the target left out.
    pub count: u64,
    /// What the count is: an upper bound over declared dependencies.
    pub qualifier: String,
    /// The multi-provider APIs inside the blast radius, by ref.
    pub through_multi_provider_api: Sample,
}

/// The count of an exposure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExposureCount {
    /// The number of nodes the target can reach, the target left out.
    pub count: u64,
}

/// A fan-in or a fan-out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DepthCount {
    /// The length of the longest chain of dependents that ends at the target.
    pub above: u64,
    /// The length of the longest chain of dependencies that starts at the target.
    pub below: u64,
}

/// A betweenness and its rank.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharingCount {
    /// Among the direct dependents.
    pub direct: SpreadCount,
    /// Among the transitive dependents.
    pub transitive: SpreadCount,
}

/// The numbers of distinct declared systems, domains and owners among a set of dependents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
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
