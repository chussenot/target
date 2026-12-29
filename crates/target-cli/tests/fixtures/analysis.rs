//! The `analysis` key of `expected.json`: its format, and what can be checked about it
//! without an analysis. The entity files give D by the rules of spec `graph-analytics`
//! (the declared relations, `providesApi` reversed, the sole-provider edge left out);
//! every recorded value must then agree with those edges and with the other values.
//!
//! The values themselves come from the definitions of the spec, derived by hand and by
//! `fixtures/tools/oracle.py`. The checks here are a third, partial route: reachability,
//! neighbours, islands and removals are recomputed from the recorded edge list, sums of
//! betweenness are held to the path-count identity, and ranks and labels are recomputed
//! from the recorded values.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::{Entity, Fixture, assert_no_failures, full_ref, load_shapes};

// ---------------------------------------------------------------------------------------
// The format
// ---------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Analysis {
    pub thresholds: Thresholds,
    /// The number of unmasked nodes of D, island included.
    pub n: usize,
    /// The nodes of an excluded type. They are nodes of D and of U, and of no count.
    pub masked: Vec<String>,
    pub rank_populations: RankPopulations,
    pub d: Projection,
    pub d_simple: Vec<Pair>,
    /// Every unmasked node of D, by id.
    pub nodes: BTreeMap<String, Node>,
    pub cycles: Vec<Cycle>,
    /// Strongly connected components of more than one node that ADR 0014 keeps out of the
    /// cycles: one component and APIs it provides.
    pub not_reported_as_cycle: Vec<Vec<String>>,
    pub islands: Vec<Island>,
    pub articulation_points: Vec<CutNode>,
    pub bridges: Vec<Bridge>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Thresholds {
    pub excluded_types: Vec<String>,
    pub top_percent: usize,
    pub fan_in_floor: usize,
    pub fan_out_floor: usize,
    pub transit_floor: u64,
    pub potential_spof_floor: usize,
    pub separated_floor: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RankPopulations {
    pub nodes: Population,
    pub edges: Population,
}

/// The size of a rank population and the last rank inside its top `p` percent.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Population {
    pub size: usize,
    pub top_rank: usize,
}

/// D as edge ids: those it holds, and those of a sole provider to its own API.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Projection {
    pub edges: Vec<String>,
    pub left_out: Vec<String>,
}

/// One `(source, target)` pair of D-simple.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Pair {
    pub source: String,
    pub target: String,
    pub edge_ids: Vec<String>,
    pub betweenness: Value,
    pub labels: Vec<Label>,
}

/// A betweenness value before normalization, in lowest terms, and its rank where it has one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Value {
    pub num: u64,
    pub den: u64,
    #[serde(default)]
    pub rank: Option<usize>,
}

impl Value {
    /// The value as a pair that compares like the fraction: `num / den` scaled by `LCM`.
    pub fn scaled(&self) -> u64 {
        assert!(
            self.den > 0 && LCM.is_multiple_of(self.den),
            "denominator {}",
            self.den
        );
        self.num * (LCM / self.den)
    }
}

/// A common multiple of every denominator a shape fixture can give: a value is a sum of
/// `1 / (number of shortest paths of one pair)`, and no pair has more than a few.
pub const LCM: u64 = 5040;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Node {
    pub kind: String,
    pub fan_in: Fan,
    pub fan_out: Fan,
    pub blast_radius: Reach,
    pub exposure: Reach,
    pub depth: Depth,
    pub betweenness: Value,
    pub sharing: Sharing,
    /// APIs only.
    #[serde(default)]
    pub consumers: Option<Counted>,
    pub labels: Vec<Label>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Counted {
    pub count: usize,
    pub ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Fan {
    pub direct: Counted,
    pub via_excluded: Counted,
    /// The rank of `direct.count` among the unmasked nodes.
    pub rank: usize,
}

/// A blast radius or an exposure.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Reach {
    pub count: usize,
    pub ids: Vec<String>,
    /// Blast radius only.
    #[serde(default)]
    pub through_multi_provider_api: Option<Vec<String>>,
    pub by_kind: BTreeMap<String, usize>,
    pub by_system: BTreeMap<String, usize>,
    pub by_domain: BTreeMap<String, usize>,
    pub by_owner: BTreeMap<String, usize>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Depth {
    pub above: usize,
    pub below: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sharing {
    pub direct: Spans,
    pub transitive: Spans,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spans {
    pub systems: Counted,
    pub domains: Counted,
    pub owners: Counted,
}

/// A label and its evidence. Which fields are present depends on the label.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Label {
    pub id: String,
    #[serde(default)]
    pub value: Option<serde_json::Value>,
    #[serde(default)]
    pub floor: Option<usize>,
    #[serde(default)]
    pub rank: Option<usize>,
    #[serde(default)]
    pub population: Option<usize>,
    #[serde(default)]
    pub ids: Option<Vec<String>>,
    #[serde(default)]
    pub systems: Option<Vec<String>>,
    #[serde(default)]
    pub owners: Option<Vec<String>>,
    #[serde(default)]
    pub separated: Option<usize>,
    #[serde(default)]
    pub pieces: Option<Vec<usize>>,
    #[serde(default)]
    pub edge_ids: Option<Vec<String>>,
    #[serde(default)]
    pub through_multi_provider_api: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Cycle {
    pub members: Vec<String>,
    pub through_multi_provider_api: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Island {
    pub size: usize,
    pub members: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutNode {
    pub id: String,
    pub pieces: Vec<usize>,
    pub separated: usize,
    pub masked: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Bridge {
    pub nodes: [String; 2],
    pub pieces: Vec<usize>,
    pub separated: usize,
    pub edge_ids: Vec<String>,
    pub masked: bool,
}

pub const LABEL_IDS: &[&str] = &[
    "cluster-coupling",
    "cycle-member",
    "fan-in-hub",
    "fan-out-hub",
    "potential-spof",
    "shared-api",
    "shared-resource",
    "transit-point",
];

// ---------------------------------------------------------------------------------------
// What the entity files say
// ---------------------------------------------------------------------------------------

/// The Components, APIs and Resources of a fixture, and D as the entity files declare it.
struct Declared {
    /// Node id to entity.
    nodes: BTreeMap<String, Entity>,
    masked: BTreeSet<String>,
    /// `(source, class, target)`, u requires v, the left-out edges removed.
    edges: BTreeSet<(String, String, String)>,
    left_out: BTreeSet<(String, String, String)>,
    /// API id to the ids of its providers.
    providers: BTreeMap<String, BTreeSet<String>>,
    /// System id to the Domain it declares.
    domain_of_system: BTreeMap<String, String>,
}

fn kind_of(id: &str) -> &str {
    id.split(':').next().unwrap_or_default()
}

impl Declared {
    fn read(fixture: &Fixture) -> Self {
        let nodes: BTreeMap<String, Entity> = fixture
            .entities
            .iter()
            .filter(|entity| matches!(entity.kind.as_str(), "Component" | "API" | "Resource"))
            .map(|entity| (entity.entity_ref(), entity.clone()))
            .collect();
        let masked = nodes
            .iter()
            .filter(|(_, entity)| {
                entity.kind == "Component" && entity.spec_str("type") == Some("library")
            })
            .map(|(id, _)| id.clone())
            .collect();

        let mut raw = BTreeSet::new();
        for triple in fixture.triples() {
            let (source, class, target) = match triple.kind.as_str() {
                "dependsOn" => (triple.source, None, triple.target),
                "dependencyOf" => (triple.target, None, triple.source),
                "consumesApi" => (triple.source, Some("api-consumption"), triple.target),
                "apiConsumedBy" => (triple.target, Some("api-consumption"), triple.source),
                // Reversed: the API requires its provider.
                "providesApi" => (triple.target, Some("api-provision"), triple.source),
                "apiProvidedBy" => (triple.source, Some("api-provision"), triple.target),
                _ => continue,
            };
            if !nodes.contains_key(&source) || !nodes.contains_key(&target) {
                continue;
            }
            let class = class.unwrap_or(if kind_of(&target) == "resource" {
                "infrastructure"
            } else {
                "technical"
            });
            raw.insert((source, class.to_owned(), target));
        }

        let mut providers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (api, class, provider) in &raw {
            if class == "api-provision" {
                providers
                    .entry(api.clone())
                    .or_default()
                    .insert(provider.clone());
            }
        }
        let sole = |source: &String, target: &String| {
            providers
                .get(target)
                .is_some_and(|set| set.len() == 1 && set.contains(source))
        };
        let (left_out, edges): (BTreeSet<_>, BTreeSet<_>) = raw
            .iter()
            .cloned()
            .partition(|(source, _, target)| sole(source, target));
        let edges = edges
            .into_iter()
            .filter(|(source, _, target)| source != target)
            .collect();

        let domain_of_system = fixture
            .entities
            .iter()
            .filter(|entity| entity.kind == "System")
            .filter_map(|entity| {
                let domain = full_ref(entity.spec_str("domain")?, Some("domain")).ok()?;
                Some((entity.entity_ref(), domain))
            })
            .collect();

        Self {
            nodes,
            masked,
            edges,
            left_out,
            providers,
            domain_of_system,
        }
    }

    fn attribute(&self, id: &str, field: &str, kind: &str) -> Option<String> {
        let written = self.nodes.get(id)?.spec_str(field)?;
        full_ref(written, Some(kind)).ok()
    }

    fn system(&self, id: &str) -> Option<String> {
        self.attribute(id, "system", "system")
    }

    fn owner(&self, id: &str) -> Option<String> {
        self.attribute(id, "owner", "group")
    }

    fn domain(&self, id: &str) -> Option<String> {
        self.domain_of_system.get(&self.system(id)?).cloned()
    }

    fn kind_name(&self, id: &str) -> Option<String> {
        self.nodes.get(id).map(|entity| entity.kind.clone())
    }
}

fn edge_id(edge: &(String, String, String)) -> String {
    format!("{} {} {}", edge.0, edge.1, edge.2)
}

// ---------------------------------------------------------------------------------------
// Walking the recorded edge list
// ---------------------------------------------------------------------------------------

/// The recorded D-simple of one fixture, as adjacency.
struct Recorded<'a> {
    analysis: &'a Analysis,
    succ: BTreeMap<&'a str, BTreeSet<&'a str>>,
    pred: BTreeMap<&'a str, BTreeSet<&'a str>>,
    masked: BTreeSet<&'a str>,
    /// Every node of D: the unmasked ones and the masked ones.
    all: BTreeSet<&'a str>,
}

type Adjacency<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

impl<'a> Recorded<'a> {
    fn of(analysis: &'a Analysis) -> Self {
        let mut succ: Adjacency = BTreeMap::new();
        let mut pred: Adjacency = BTreeMap::new();
        for pair in &analysis.d_simple {
            succ.entry(&pair.source).or_default().insert(&pair.target);
            pred.entry(&pair.target).or_default().insert(&pair.source);
        }
        let masked: BTreeSet<&str> = analysis.masked.iter().map(String::as_str).collect();
        let all = analysis
            .nodes
            .keys()
            .map(String::as_str)
            .chain(masked.iter().copied())
            .collect();
        Self {
            analysis,
            succ,
            pred,
            masked,
            all,
        }
    }

    fn next(adjacency: &Adjacency<'a>, node: &str) -> Vec<&'a str> {
        adjacency
            .get(node)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    /// The unmasked nodes reached from `start` by one edge or more, `start` left out.
    fn reach(&self, adjacency: &Adjacency<'a>, start: &str) -> Vec<String> {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut frontier = Self::next(adjacency, start);
        while let Some(node) = frontier.pop() {
            if seen.insert(node) {
                frontier.extend(Self::next(adjacency, node));
            }
        }
        seen.into_iter()
            .filter(|node| *node != start && !self.masked.contains(node))
            .map(str::to_owned)
            .collect()
    }

    fn direct(&self, adjacency: &Adjacency<'a>, node: &str) -> Vec<String> {
        Self::next(adjacency, node)
            .into_iter()
            .filter(|other| !self.masked.contains(other))
            .map(str::to_owned)
            .collect()
    }

    /// The unmasked nodes reached through masked nodes only, the direct neighbours left out.
    fn via_excluded(&self, adjacency: &Adjacency<'a>, start: &str) -> Vec<String> {
        let direct = self.direct(adjacency, start);
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut found: BTreeSet<&str> = BTreeSet::new();
        let mut frontier: Vec<&str> = Self::next(adjacency, start)
            .into_iter()
            .filter(|node| self.masked.contains(node))
            .collect();
        while let Some(node) = frontier.pop() {
            if !seen.insert(node) {
                continue;
            }
            for other in Self::next(adjacency, node) {
                if self.masked.contains(other) {
                    frontier.push(other);
                } else if other != start {
                    found.insert(other);
                }
            }
        }
        found
            .into_iter()
            .filter(|node| !direct.iter().any(|id| id == node))
            .map(str::to_owned)
            .collect()
    }

    /// The number of edges of a shortest path from `source` to every node it reaches.
    fn distances(&self, source: &'a str) -> BTreeMap<&'a str, u64> {
        let mut distance = BTreeMap::from([(source, 0)]);
        let mut layer = vec![source];
        let mut steps = 0;
        while !layer.is_empty() {
            steps += 1;
            let mut following = Vec::new();
            for node in layer {
                for other in Self::next(&self.succ, node) {
                    if !distance.contains_key(other) {
                        distance.insert(other, steps);
                        following.push(other);
                    }
                }
            }
            layer = following;
        }
        distance
    }

    /// The connected pieces of U restricted to `nodes`, after one node or one edge is removed.
    fn pieces(
        &self,
        nodes: &BTreeSet<&'a str>,
        without_node: Option<&str>,
        without_edge: Option<(&str, &str)>,
    ) -> Vec<BTreeSet<&'a str>> {
        let cut = |a: &str, b: &str| {
            without_edge.is_some_and(|(x, y)| (a == x && b == y) || (a == y && b == x))
        };
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut pieces = Vec::new();
        for start in nodes {
            if Some(*start) == without_node || seen.contains(start) {
                continue;
            }
            let mut piece = BTreeSet::new();
            let mut frontier = vec![*start];
            while let Some(node) = frontier.pop() {
                if !piece.insert(node) {
                    continue;
                }
                let neighbours = Self::next(&self.succ, node)
                    .into_iter()
                    .chain(Self::next(&self.pred, node));
                for other in neighbours {
                    if nodes.contains(other) && Some(other) != without_node && !cut(node, other) {
                        frontier.push(other);
                    }
                }
            }
            seen.extend(piece.iter().copied());
            pieces.push(piece);
        }
        pieces
    }

    fn island_of(&self, node: &str) -> BTreeSet<&'a str> {
        self.analysis
            .islands
            .iter()
            .find(|island| island.members.iter().any(|member| member == node))
            .map(|island| island.members.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }
}

/// A bridge as the checks compare it: its two nodes, piece sizes, D edge ids, masked or not.
type CutEdge = ([String; 2], Vec<usize>, Vec<String>, bool);

fn sizes(pieces: &[BTreeSet<&str>]) -> Vec<usize> {
    let mut sizes: Vec<usize> = pieces.iter().map(BTreeSet::len).collect();
    sizes.sort_unstable();
    sizes
}

fn is_sorted_set(ids: &[String]) -> bool {
    ids.windows(2).all(|pair| pair[0] < pair[1])
}

/// 1 plus the number of population members with a strictly greater value.
fn rank_of(value: u64, population: &[u64]) -> usize {
    1 + population.iter().filter(|other| **other > value).count()
}

/// The last rank inside the top `p` percent: `max(1, ceil(p * population / 100))`.
fn top_rank(percent: usize, population: usize) -> usize {
    (percent * population).div_ceil(100).max(1)
}

/// Runs `check` on every shape fixture and fails with every message it pushed.
fn for_every_shape(check: impl Fn(&str, &Analysis, &Declared, &mut Vec<String>)) {
    let mut failures = Vec::new();
    for (shape, fixture) in load_shapes() {
        let Some(analysis) = &fixture.expected.analysis else {
            failures.push(format!("{}: expected.json has no `analysis`", shape.name));
            continue;
        };
        let mut found = Vec::new();
        check(shape.name, analysis, &Declared::read(&fixture), &mut found);
        failures.extend(
            found
                .into_iter()
                .map(|failure| format!("{}: {failure}", shape.name)),
        );
    }
    assert_no_failures(&failures);
}

// ---------------------------------------------------------------------------------------
// The checks
// ---------------------------------------------------------------------------------------

#[test]
fn analysis_names_the_default_thresholds_and_the_unmasked_nodes() {
    for_every_shape(|_, analysis, declared, failures| {
        let defaults = Thresholds {
            excluded_types: vec!["library".to_owned()],
            top_percent: 5,
            fan_in_floor: 5,
            fan_out_floor: 5,
            transit_floor: 5,
            potential_spof_floor: 5,
            separated_floor: 5,
        };
        if analysis.thresholds != defaults {
            failures.push(format!(
                "thresholds are {:?}, the defaults of the spec are {defaults:?}",
                analysis.thresholds
            ));
        }
        let masked: Vec<&String> = declared.masked.iter().collect();
        if masked != analysis.masked.iter().collect::<Vec<_>>() {
            failures.push(format!(
                "masked is {:?}, the library components are {masked:?}",
                analysis.masked
            ));
        }
        let unmasked: Vec<&String> = declared
            .nodes
            .keys()
            .filter(|id| !declared.masked.contains(*id))
            .collect();
        if unmasked != analysis.nodes.keys().collect::<Vec<_>>() {
            failures.push(format!(
                "nodes are {:?}, the unmasked Components, APIs and Resources are {unmasked:?}",
                analysis.nodes.keys()
            ));
        }
        if analysis.n != unmasked.len() {
            failures.push(format!("n is {}, not {}", analysis.n, unmasked.len()));
        }
        for (id, node) in &analysis.nodes {
            if Some(&node.kind) != declared.kind_name(id).as_ref() {
                failures.push(format!("{id} is recorded as a {}", node.kind));
            }
            if node.consumers.is_some() != (node.kind == "API") {
                failures.push(format!("{id}: `consumers` belongs to APIs, and to all"));
            }
            if node.blast_radius.through_multi_provider_api.is_none()
                || node.exposure.through_multi_provider_api.is_some()
            {
                failures.push(format!(
                    "{id}: `throughMultiProviderApi` belongs to the blast radius only"
                ));
            }
        }
    });
}

#[test]
fn d_and_d_simple_are_what_the_entity_files_declare() {
    for_every_shape(|_, analysis, declared, failures| {
        let edges: Vec<String> = declared.edges.iter().map(edge_id).collect();
        if edges != analysis.d.edges {
            failures.push(format!(
                "d.edges is {:?}, the entities declare {edges:?}",
                analysis.d.edges
            ));
        }
        let left_out: Vec<String> = declared.left_out.iter().map(edge_id).collect();
        if left_out != analysis.d.left_out {
            failures.push(format!(
                "d.leftOut is {:?}, the sole providers declare {left_out:?}",
                analysis.d.left_out
            ));
        }
        let mut pairs: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
        for edge in &declared.edges {
            pairs
                .entry((&edge.0, &edge.2))
                .or_default()
                .push(edge_id(edge));
        }
        let recorded: Vec<((&str, &str), &Vec<String>)> = analysis
            .d_simple
            .iter()
            .map(|pair| ((pair.source.as_str(), pair.target.as_str()), &pair.edge_ids))
            .collect();
        if recorded != pairs.iter().map(|(k, v)| (*k, v)).collect::<Vec<_>>() {
            failures.push(format!(
                "dSimple is {recorded:?}, the edges merge into {pairs:?}"
            ));
        }
    });
}

#[test]
fn sets_and_sizes_agree() {
    for_every_shape(|_, analysis, declared, failures| {
        let known = |id: &String| analysis.nodes.contains_key(id);
        for (id, node) in &analysis.nodes {
            let mut sets: Vec<(&str, usize, &Vec<String>)> = vec![
                (
                    "fanIn.direct",
                    node.fan_in.direct.count,
                    &node.fan_in.direct.ids,
                ),
                (
                    "fanIn.viaExcluded",
                    node.fan_in.via_excluded.count,
                    &node.fan_in.via_excluded.ids,
                ),
                (
                    "fanOut.direct",
                    node.fan_out.direct.count,
                    &node.fan_out.direct.ids,
                ),
                (
                    "fanOut.viaExcluded",
                    node.fan_out.via_excluded.count,
                    &node.fan_out.via_excluded.ids,
                ),
                (
                    "blastRadius",
                    node.blast_radius.count,
                    &node.blast_radius.ids,
                ),
                ("exposure", node.exposure.count, &node.exposure.ids),
            ];
            if let Some(consumers) = &node.consumers {
                sets.push(("consumers", consumers.count, &consumers.ids));
            }
            for (name, count, ids) in sets {
                if count != ids.len() {
                    failures.push(format!("{id} {name}: count {count} for {} ids", ids.len()));
                }
                if !is_sorted_set(ids) {
                    failures.push(format!("{id} {name}: ids are not sorted and distinct"));
                }
                if ids.contains(id) {
                    failures.push(format!("{id} {name}: holds the node itself"));
                }
                if let Some(unknown) = ids.iter().find(|other| !known(other)) {
                    failures.push(format!("{id} {name}: {unknown} is not an unmasked node"));
                }
            }

            for (name, reach) in [
                ("blastRadius", &node.blast_radius),
                ("exposure", &node.exposure),
            ] {
                let count = |attribute: &dyn Fn(&str) -> Option<String>| {
                    let mut totals: BTreeMap<String, usize> = BTreeMap::new();
                    for other in &reach.ids {
                        if let Some(value) = attribute(other) {
                            *totals.entry(value).or_default() += 1;
                        }
                    }
                    totals
                };
                for (by, recorded, wanted) in [
                    ("byKind", &reach.by_kind, count(&|o| declared.kind_name(o))),
                    ("bySystem", &reach.by_system, count(&|o| declared.system(o))),
                    ("byDomain", &reach.by_domain, count(&|o| declared.domain(o))),
                    ("byOwner", &reach.by_owner, count(&|o| declared.owner(o))),
                ] {
                    if *recorded != wanted {
                        failures.push(format!(
                            "{id} {name}.{by} is {recorded:?}, the entities give {wanted:?}"
                        ));
                    }
                }
            }
        }
    });
}

#[test]
fn blast_radius_and_exposure_mirror_each_other_and_follow_the_edges() {
    for_every_shape(|_, analysis, _, failures| {
        let recorded = Recorded::of(analysis);
        for (id, node) in &analysis.nodes {
            for other in &node.exposure.ids {
                let mirrored = analysis
                    .nodes
                    .get(other)
                    .is_some_and(|o| o.blast_radius.ids.contains(id));
                if !mirrored {
                    failures.push(format!(
                        "{other} is in the exposure of {id}, {id} is not in its blast radius"
                    ));
                }
            }
            for other in &node.blast_radius.ids {
                let mirrored = analysis
                    .nodes
                    .get(other)
                    .is_some_and(|o| o.exposure.ids.contains(id));
                if !mirrored {
                    failures.push(format!(
                        "{other} is in the blast radius of {id}, {id} is not in its exposure"
                    ));
                }
            }
            let exposure = recorded.reach(&recorded.succ, id);
            if exposure != node.exposure.ids {
                failures.push(format!(
                    "{id} exposure is {:?}, the edges reach {exposure:?}",
                    node.exposure.ids
                ));
            }
            let blast = recorded.reach(&recorded.pred, id);
            if blast != node.blast_radius.ids {
                failures.push(format!(
                    "{id} blast radius is {:?}, the edges are reached from {blast:?}",
                    node.blast_radius.ids
                ));
            }
        }
    });
}

#[test]
fn fan_in_and_fan_out_follow_the_edges() {
    for_every_shape(|_, analysis, _, failures| {
        let recorded = Recorded::of(analysis);
        for (id, node) in &analysis.nodes {
            for (name, fan, adjacency, reach) in [
                (
                    "fanIn",
                    &node.fan_in,
                    &recorded.pred,
                    &node.blast_radius.ids,
                ),
                ("fanOut", &node.fan_out, &recorded.succ, &node.exposure.ids),
            ] {
                let direct = recorded.direct(adjacency, id);
                if direct != fan.direct.ids {
                    failures.push(format!(
                        "{id} {name}.direct is {:?}, the edges give {direct:?}",
                        fan.direct.ids
                    ));
                }
                let via = recorded.via_excluded(adjacency, id);
                if via != fan.via_excluded.ids {
                    failures.push(format!(
                        "{id} {name}.viaExcluded is {:?}, the edges give {via:?}",
                        fan.via_excluded.ids
                    ));
                }
                // Spec scenario "Blast radius contains the direct dependents".
                let outside = fan
                    .direct
                    .ids
                    .iter()
                    .chain(&fan.via_excluded.ids)
                    .find(|other| !reach.contains(other));
                if let Some(outside) = outside {
                    failures.push(format!(
                        "{id} {name}: {outside} is a neighbour and is not reached"
                    ));
                }
            }
        }
    });
}

#[test]
fn depths_grow_along_every_dependency_chain() {
    for_every_shape(|_, analysis, _, failures| {
        for (id, node) in &analysis.nodes {
            for other_id in &node.exposure.ids {
                let Some(other) = analysis.nodes.get(other_id) else {
                    continue;
                };
                if node.blast_radius.ids.contains(other_id) {
                    // Same strongly connected component: one step, one depth.
                    if node.depth != other.depth {
                        failures.push(format!(
                            "{id} and {other_id} reach each other and differ in depth"
                        ));
                    }
                } else if node.depth.below <= other.depth.below
                    || other.depth.above <= node.depth.above
                {
                    failures.push(format!(
                        "{id} requires {other_id}: `below` must be greater on {id}, \
                         `above` on {other_id}"
                    ));
                }
            }
            let chain = analysis.nodes.len() + analysis.masked.len();
            if node.depth.above + node.depth.below >= chain {
                failures.push(format!(
                    "{id}: depths are longer than the projection allows"
                ));
            }
        }
    });
}

/// With `d(s, t)` the length of a shortest path between two distinct unmasked nodes, and
/// every shortest path of a pair sharing one unit: the edge values sum to the sum of
/// `d(s, t)`, and the node values to the sum of `d(s, t) - 1`, less what masked nodes carry.
#[test]
fn betweenness_sums_obey_the_path_count_identity() {
    for_every_shape(|_, analysis, _, failures| {
        let recorded = Recorded::of(analysis);
        let mut edges_wanted = 0;
        let mut nodes_wanted = 0;
        for source in analysis.nodes.keys() {
            for (target, distance) in recorded.distances(source) {
                if distance > 0 && analysis.nodes.contains_key(target) {
                    edges_wanted += distance * LCM;
                    nodes_wanted += (distance - 1) * LCM;
                }
            }
        }
        let edges: u64 = analysis
            .d_simple
            .iter()
            .map(|pair| pair.betweenness.scaled())
            .sum();
        if edges != edges_wanted {
            failures.push(format!(
                "edge betweenness sums to {edges}/{LCM}, the shortest paths hold {edges_wanted}/{LCM} edges"
            ));
        }
        let nodes: u64 = analysis
            .nodes
            .values()
            .map(|node| node.betweenness.scaled())
            .sum();
        let masked_carry_nothing = analysis.d_simple.iter().all(|pair| {
            !recorded.masked.contains(pair.source.as_str())
                || !recorded.pred.contains_key(pair.source.as_str())
        });
        if nodes > nodes_wanted || (masked_carry_nothing && nodes != nodes_wanted) {
            failures.push(format!(
                "node betweenness sums to {nodes}/{LCM}, the shortest paths hold \
                 {nodes_wanted}/{LCM} inner nodes"
            ));
        }
    });
}

#[test]
fn betweenness_values_are_in_lowest_terms_and_ranks_follow_the_values() {
    fn gcd(a: u64, b: u64) -> u64 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    for_every_shape(|_, analysis, _, failures| {
        let thresholds = &analysis.thresholds;
        let unmasked = |id: &String| analysis.nodes.contains_key(id);
        let values = analysis
            .nodes
            .values()
            .map(|node| &node.betweenness)
            .chain(analysis.d_simple.iter().map(|pair| &pair.betweenness));
        for value in values {
            if value.den == 0 || gcd(value.num, value.den) != 1 {
                failures.push(format!(
                    "{}/{} is not in lowest terms",
                    value.num, value.den
                ));
            }
        }

        let nodes = &analysis.rank_populations.nodes;
        if nodes.size != analysis.n
            || nodes.top_rank != top_rank(thresholds.top_percent, nodes.size)
        {
            failures.push(format!(
                "the node rank population is {nodes:?} for n {}",
                analysis.n
            ));
        }
        let fan_in: Vec<u64> = analysis
            .nodes
            .values()
            .map(|node| node.fan_in.direct.count as u64)
            .collect();
        let fan_out: Vec<u64> = analysis
            .nodes
            .values()
            .map(|node| node.fan_out.direct.count as u64)
            .collect();
        let between: Vec<u64> = analysis
            .nodes
            .values()
            .map(|node| node.betweenness.scaled())
            .collect();
        for (id, node) in &analysis.nodes {
            for (name, recorded, wanted) in [
                (
                    "fanIn",
                    Some(node.fan_in.rank),
                    rank_of(node.fan_in.direct.count as u64, &fan_in),
                ),
                (
                    "fanOut",
                    Some(node.fan_out.rank),
                    rank_of(node.fan_out.direct.count as u64, &fan_out),
                ),
                (
                    "betweenness",
                    node.betweenness.rank,
                    rank_of(node.betweenness.scaled(), &between),
                ),
            ] {
                if recorded != Some(wanted) {
                    failures.push(format!("{id} {name} rank is {recorded:?}, not {wanted}"));
                }
            }
        }

        // The edge rank population: the pairs whose two endpoints are unmasked.
        let ranked: Vec<u64> = analysis
            .d_simple
            .iter()
            .filter(|pair| unmasked(&pair.source) && unmasked(&pair.target))
            .map(|pair| pair.betweenness.scaled())
            .collect();
        let edges = &analysis.rank_populations.edges;
        if edges.size != ranked.len()
            || edges.top_rank != top_rank(thresholds.top_percent, edges.size)
        {
            failures.push(format!(
                "the edge rank population is {edges:?} for {} pairs",
                ranked.len()
            ));
        }
        for pair in &analysis.d_simple {
            let wanted = (unmasked(&pair.source) && unmasked(&pair.target))
                .then(|| rank_of(pair.betweenness.scaled(), &ranked));
            if pair.betweenness.rank != wanted {
                failures.push(format!(
                    "{} → {} rank is {:?}, not {wanted:?}",
                    pair.source, pair.target, pair.betweenness.rank
                ));
            }
            if wanted.is_none() && !pair.labels.is_empty() {
                failures.push(format!(
                    "{} → {} has a masked endpoint and a label",
                    pair.source, pair.target
                ));
            }
        }
    });
}

#[test]
fn cycles_are_the_sets_of_nodes_that_reach_each_other() {
    for_every_shape(|_, analysis, declared, failures| {
        let multi: BTreeSet<&String> = declared
            .providers
            .iter()
            .filter(|(_, providers)| providers.len() > 1)
            .map(|(api, _)| api)
            .collect();
        let mut placed: BTreeSet<&String> = BTreeSet::new();
        let groups = analysis
            .cycles
            .iter()
            .map(|cycle| (&cycle.members, true))
            .chain(
                analysis
                    .not_reported_as_cycle
                    .iter()
                    .map(|members| (members, false)),
            );
        for (members, reported) in groups {
            if members.len() < 2 || !is_sorted_set(members) {
                failures.push(format!(
                    "{members:?}: two members or more, sorted and distinct"
                ));
            }
            for member in members {
                placed.insert(member);
                let Some(node) = analysis.nodes.get(member) else {
                    // A masked member is marked, not counted; no shape fixture has one.
                    if !analysis.masked.contains(member) {
                        failures.push(format!("{member} of {members:?} is not a node of D"));
                    }
                    continue;
                };
                for other in members.iter().filter(|other| *other != member) {
                    if analysis.nodes.contains_key(other)
                        && !(node.blast_radius.ids.contains(other)
                            && node.exposure.ids.contains(other))
                    {
                        failures.push(format!(
                            "{member} and {other} of {members:?} do not reach each other"
                        ));
                    }
                }
            }
            // ADR 0014: one component and APIs it provides is not a cycle.
            let components: Vec<&String> = members
                .iter()
                .filter(|member| kind_of(member) == "component")
                .collect();
            let self_consumption = components.len() == 1
                && members.iter().all(|member| {
                    member == components[0]
                        || declared
                            .providers
                            .get(member)
                            .is_some_and(|providers| providers.contains(components[0]))
                });
            if self_consumption == reported {
                failures.push(format!(
                    "{members:?}: reported {reported}, one component and its own APIs {self_consumption}"
                ));
            }
        }
        for cycle in &analysis.cycles {
            let through = cycle.members.iter().any(|member| multi.contains(member));
            if through != cycle.through_multi_provider_api {
                failures.push(format!(
                    "{:?}: throughMultiProviderApi must be {through}",
                    cycle.members
                ));
            }
        }
        // Nothing is missing: two unmasked nodes that reach each other are in one group.
        for (id, node) in &analysis.nodes {
            let mutual = node
                .exposure
                .ids
                .iter()
                .any(|other| node.blast_radius.ids.contains(other));
            if mutual && !placed.contains(id) {
                failures.push(format!(
                    "{id} reaches a node that reaches it, and is in no cycle"
                ));
            }
            let through: Vec<&String> = node
                .blast_radius
                .ids
                .iter()
                .filter(|other| multi.contains(other))
                .collect();
            let recorded = node.blast_radius.through_multi_provider_api.as_ref();
            if recorded.map(|ids| ids.iter().collect::<Vec<_>>()) != Some(through.clone()) {
                failures.push(format!(
                    "{id} blast radius: throughMultiProviderApi is {recorded:?}, \
                     it holds the multi-provider APIs {through:?}"
                ));
            }
        }
    });
}

#[test]
fn islands_are_the_connected_parts_of_the_projection() {
    for_every_shape(|_, analysis, _, failures| {
        let recorded = Recorded::of(analysis);
        let mut wanted: Vec<Vec<&str>> = recorded
            .pieces(&recorded.all, None, None)
            .into_iter()
            .map(|piece| piece.into_iter().collect())
            .collect();
        // By size descending, then by smallest member id.
        wanted.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(b[0])));
        let found: Vec<Vec<&str>> = analysis
            .islands
            .iter()
            .map(|island| island.members.iter().map(String::as_str).collect())
            .collect();
        if found != wanted {
            failures.push(format!(
                "islands are {found:?}, the edges connect {wanted:?}"
            ));
        }
        for island in &analysis.islands {
            if island.size != island.members.len() {
                failures.push(format!("island {:?}: size {}", island.members, island.size));
            }
        }
    });
}

#[test]
fn articulation_points_and_bridges_are_what_one_removal_separates() {
    for_every_shape(|_, analysis, declared, failures| {
        let recorded = Recorded::of(analysis);

        let mut cut_nodes = Vec::new();
        for node in &recorded.all {
            let island = recorded.island_of(node);
            let pieces = recorded.pieces(&island, Some(node), None);
            if pieces.len() > 1 {
                cut_nodes.push((
                    (*node).to_owned(),
                    sizes(&pieces),
                    recorded.masked.contains(node),
                ));
            }
        }
        let found: Vec<(String, Vec<usize>, bool)> = analysis
            .articulation_points
            .iter()
            .map(|point| (point.id.clone(), point.pieces.clone(), point.masked))
            .collect();
        if found != cut_nodes {
            failures.push(format!(
                "articulation points are {found:?}, removals give {cut_nodes:?}"
            ));
        }
        for point in &analysis.articulation_points {
            let island = recorded.island_of(&point.id).len();
            let total: usize = point.pieces.iter().sum();
            let largest = point.pieces.iter().max().copied().unwrap_or_default();
            if total + 1 != island || point.separated != total - largest {
                failures.push(format!(
                    "{}: pieces {:?} and separated {} in an island of {island}",
                    point.id, point.pieces, point.separated
                ));
            }
        }

        let mut joined: BTreeSet<(&str, &str)> = BTreeSet::new();
        for pair in &analysis.d_simple {
            let (a, b) = (pair.source.as_str(), pair.target.as_str());
            joined.insert(if a < b { (a, b) } else { (b, a) });
        }
        let mut cut_edges = Vec::new();
        for (a, b) in joined {
            let island = recorded.island_of(a);
            let pieces = recorded.pieces(&island, None, Some((a, b)));
            if pieces.len() > 1 {
                let edge_ids: Vec<String> = declared
                    .edges
                    .iter()
                    .filter(|e| (e.0 == a && e.2 == b) || (e.0 == b && e.2 == a))
                    .map(edge_id)
                    .collect();
                let masked = recorded.masked.contains(a) || recorded.masked.contains(b);
                cut_edges.push((
                    [a.to_owned(), b.to_owned()],
                    sizes(&pieces),
                    edge_ids,
                    masked,
                ));
            }
        }
        let found: Vec<CutEdge> = analysis
            .bridges
            .iter()
            .map(|bridge| {
                (
                    bridge.nodes.clone(),
                    bridge.pieces.clone(),
                    bridge.edge_ids.clone(),
                    bridge.masked,
                )
            })
            .collect();
        if found != cut_edges {
            failures.push(format!(
                "bridges are {found:?}, removals give {cut_edges:?}"
            ));
        }
        for bridge in &analysis.bridges {
            let island = recorded.island_of(&bridge.nodes[0]).len();
            let total: usize = bridge.pieces.iter().sum();
            let largest = bridge.pieces.iter().max().copied().unwrap_or_default();
            if bridge.pieces.len() != 2 || total != island || bridge.separated != total - largest {
                failures.push(format!(
                    "{:?}: pieces {:?} and separated {} in an island of {island}",
                    bridge.nodes, bridge.pieces, bridge.separated
                ));
            }
        }
    });
}

/// The distinct systems, domains and owners among `ids`, from the entity files.
fn spans_of(declared: &Declared, ids: &[String]) -> Spans {
    let distinct = |attribute: &dyn Fn(&str) -> Option<String>| {
        let ids: BTreeSet<String> = ids.iter().filter_map(|id| attribute(id)).collect();
        Counted {
            count: ids.len(),
            ids: ids.into_iter().collect(),
        }
    };
    Spans {
        systems: distinct(&|id| declared.system(id)),
        domains: distinct(&|id| declared.domain(id)),
        owners: distinct(&|id| declared.owner(id)),
    }
}

/// The consumers of an API: the unmasked sources of the `api-consumption` and `technical`
/// edges of D that end at it.
fn consumers_of(declared: &Declared, api: &str) -> Vec<String> {
    let consumers: BTreeSet<String> = declared
        .edges
        .iter()
        .filter(|(source, class, target)| {
            target == api
                && (class == "api-consumption" || class == "technical")
                && !declared.masked.contains(source)
        })
        .map(|(source, _, _)| source.clone())
        .collect();
    consumers.into_iter().collect()
}

#[test]
fn sharing_and_consumers_follow_the_dependents() {
    for_every_shape(|_, analysis, declared, failures| {
        for (id, node) in &analysis.nodes {
            let direct = spans_of(declared, &node.fan_in.direct.ids);
            if node.sharing.direct != direct {
                failures.push(format!(
                    "{id} sharing.direct is {:?}, the direct dependents span {direct:?}",
                    node.sharing.direct
                ));
            }
            let transitive = spans_of(declared, &node.blast_radius.ids);
            if node.sharing.transitive != transitive {
                failures.push(format!(
                    "{id} sharing.transitive is {:?}, the blast radius spans {transitive:?}",
                    node.sharing.transitive
                ));
            }
            if let Some(consumers) = &node.consumers {
                let wanted = consumers_of(declared, id);
                if consumers.ids != wanted {
                    failures.push(format!(
                        "{id} consumers are {:?}, D gives {wanted:?}",
                        consumers.ids
                    ));
                }
            }
        }
    });
}

/// The labels a node must carry under the recorded thresholds, from its recorded values.
fn node_labels(analysis: &Analysis, declared: &Declared, id: &str, node: &Node) -> Vec<String> {
    let thresholds = &analysis.thresholds;
    let top = analysis.rank_populations.nodes.top_rank;
    let mut labels = Vec::new();
    let cut = analysis
        .articulation_points
        .iter()
        .find(|point| point.id == id);
    if cut.is_some_and(|point| point.separated >= thresholds.separated_floor) {
        labels.push("cluster-coupling");
    }
    if analysis
        .cycles
        .iter()
        .any(|cycle| cycle.members.iter().any(|m| m == id))
    {
        labels.push("cycle-member");
    }
    if node.fan_in.rank <= top && node.fan_in.direct.count >= thresholds.fan_in_floor {
        labels.push("fan-in-hub");
    }
    if node.fan_out.rank <= top && node.fan_out.direct.count >= thresholds.fan_out_floor {
        labels.push("fan-out-hub");
    }
    let spans = &node.sharing.transitive;
    if node.blast_radius.count >= thresholds.potential_spof_floor
        && (spans.systems.count >= 2 || spans.owners.count >= 2)
    {
        labels.push("potential-spof");
    }
    let shared = |ids: &[String]| {
        let spans = spans_of(declared, ids);
        spans.systems.count >= 2 || spans.owners.count >= 2
    };
    if node.kind == "API" && shared(&consumers_of(declared, id)) {
        labels.push("shared-api");
    }
    if node.kind == "Resource" && shared(&node.fan_in.direct.ids) {
        labels.push("shared-resource");
    }
    if node.betweenness.rank.is_some_and(|rank| rank <= top)
        && node.betweenness.scaled() >= thresholds.transit_floor * LCM
        && node.fan_in.direct.count + node.fan_in.via_excluded.count >= 1
        && node.fan_out.direct.count + node.fan_out.via_excluded.count >= 1
    {
        labels.push("transit-point");
    }
    labels.into_iter().map(str::to_owned).collect()
}

fn value_json(value: &Value) -> serde_json::Value {
    serde_json::json!({"num": value.num, "den": value.den})
}

#[test]
fn node_labels_follow_the_recorded_values_and_carry_their_evidence() {
    for_every_shape(|_, analysis, declared, failures| {
        let thresholds = &analysis.thresholds;
        for (id, node) in &analysis.nodes {
            let found: Vec<String> = node.labels.iter().map(|label| label.id.clone()).collect();
            let wanted = node_labels(analysis, declared, id, node);
            if found != wanted {
                failures.push(format!(
                    "{id} carries {found:?}, its values give {wanted:?}"
                ));
            }
            for label in &node.labels {
                let spans = &node.sharing.transitive;
                let ok = match label.id.as_str() {
                    "fan-in-hub" => {
                        label.value == Some(node.fan_in.direct.count.into())
                            && label.floor == Some(thresholds.fan_in_floor)
                            && label.rank == Some(node.fan_in.rank)
                            && label.population == Some(analysis.n)
                            && label.ids.as_ref() == Some(&node.fan_in.direct.ids)
                    }
                    "fan-out-hub" => {
                        label.value == Some(node.fan_out.direct.count.into())
                            && label.floor == Some(thresholds.fan_out_floor)
                            && label.rank == Some(node.fan_out.rank)
                            && label.population == Some(analysis.n)
                            && label.ids.as_ref() == Some(&node.fan_out.direct.ids)
                    }
                    "transit-point" => {
                        label.value == Some(value_json(&node.betweenness))
                            && label.floor == usize::try_from(thresholds.transit_floor).ok()
                            && label.rank == node.betweenness.rank
                            && label.population == Some(analysis.n)
                    }
                    "shared-api" | "shared-resource" => {
                        let ids = if node.kind == "API" {
                            consumers_of(declared, id)
                        } else {
                            node.fan_in.direct.ids.clone()
                        };
                        let spans = spans_of(declared, &ids);
                        label.ids == Some(ids)
                            && label.systems == Some(spans.systems.ids)
                            && label.owners == Some(spans.owners.ids)
                    }
                    "cluster-coupling" => analysis
                        .articulation_points
                        .iter()
                        .find(|point| &point.id == id)
                        .is_some_and(|point| {
                            label.separated == Some(point.separated)
                                && label.pieces.as_ref() == Some(&point.pieces)
                                && label.floor == Some(thresholds.separated_floor)
                        }),
                    "cycle-member" => analysis
                        .cycles
                        .iter()
                        .any(|cycle| Some(&cycle.members) == label.ids.as_ref()),
                    "potential-spof" => {
                        label.value == Some(node.blast_radius.count.into())
                            && label.floor == Some(thresholds.potential_spof_floor)
                            && label.systems.as_ref() == Some(&spans.systems.ids)
                            && label.owners.as_ref() == Some(&spans.owners.ids)
                            && label.through_multi_provider_api
                                == node.blast_radius.through_multi_provider_api
                    }
                    _ => false,
                };
                if !ok {
                    failures.push(format!(
                        "{id}: the evidence of `{}` is not what the node records: {label:?}",
                        label.id
                    ));
                }
            }
        }
    });
}

#[test]
fn edge_labels_follow_the_recorded_values_and_carry_their_evidence() {
    for_every_shape(|_, analysis, _, failures| {
        let thresholds = &analysis.thresholds;
        let edges = &analysis.rank_populations.edges;
        for pair in &analysis.d_simple {
            let name = format!("{} → {}", pair.source, pair.target);
            let Some(rank) = pair.betweenness.rank else {
                continue;
            };
            let bridge = analysis.bridges.iter().find(|bridge| {
                let [a, b] = &bridge.nodes;
                (a == &pair.source && b == &pair.target) || (a == &pair.target && b == &pair.source)
            });
            let mut wanted = Vec::new();
            if bridge.is_some_and(|bridge| bridge.separated >= thresholds.separated_floor) {
                wanted.push("cluster-coupling");
            }
            if rank <= edges.top_rank && pair.betweenness.scaled() >= thresholds.transit_floor * LCM
            {
                wanted.push("transit-point");
            }
            let found: Vec<&str> = pair.labels.iter().map(|label| label.id.as_str()).collect();
            if found != wanted {
                failures.push(format!(
                    "{name} carries {found:?}, its values give {wanted:?}"
                ));
            }
            for label in &pair.labels {
                let ok = match label.id.as_str() {
                    "cluster-coupling" => bridge.is_some_and(|bridge| {
                        label.separated == Some(bridge.separated)
                            && label.pieces.as_ref() == Some(&bridge.pieces)
                            && label.floor == Some(thresholds.separated_floor)
                            && label.edge_ids.as_ref() == Some(&bridge.edge_ids)
                    }),
                    "transit-point" => {
                        label.value == Some(value_json(&pair.betweenness))
                            && label.floor == usize::try_from(thresholds.transit_floor).ok()
                            && label.rank == Some(rank)
                            && label.population == Some(edges.size)
                    }
                    // An edge carries no other label.
                    _ => false,
                };
                if !ok {
                    failures.push(format!(
                        "{name}: the evidence of `{}` is not what the pair records: {label:?}",
                        label.id
                    ));
                }
            }
        }
    });
}

#[test]
fn every_label_has_one_of_the_eight_identifiers() {
    for_every_shape(|_, analysis, _, failures| {
        let labels = analysis
            .nodes
            .values()
            .flat_map(|node| &node.labels)
            .chain(analysis.d_simple.iter().flat_map(|pair| &pair.labels));
        for label in labels {
            if !LABEL_IDS.contains(&label.id.as_str()) {
                failures.push(format!("`{}` is not a label identifier", label.id));
            }
        }
    });
}
