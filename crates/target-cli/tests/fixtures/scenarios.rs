//! The values the scenarios of spec `graph-analytics` state, transcribed by hand, against
//! the `analysis` key of `expected.json`. One test per scenario that states a value under
//! the default configuration, named after its requirement and its scenario.
//!
//! This is a second transcription of the spec: it shares nothing with
//! `scripts/oracle.py`, so a slip in the oracle does not pass by agreeing with
//! itself. Scenarios about another configuration (a floor of 6, `p` 100, an empty excluded
//! list), about `relation-edge-cases` or `generated-large`, and about the commands
//! (`whatif`, paths, wording, formats) state nothing these files hold.

use std::fs;

use super::analysis::{Analysis, Bridge, CutNode, Node, Pair};
use super::fixtures_dir;

// ---------------------------------------------------------------------------------------
// Reading one fixture
// ---------------------------------------------------------------------------------------

fn analysis(fixture: &str) -> Analysis {
    let path = fixtures_dir().join(fixture).join("expected.json");
    let json = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{fixture}: {error}"));
    let expected: super::Expected =
        serde_json::from_str(&json).unwrap_or_else(|error| panic!("{fixture}: {error}"));
    expected
        .analysis
        .unwrap_or_else(|| panic!("{fixture}: expected.json has no `analysis`"))
}

/// The id of a fixture entity named as the spec names it: a Component unless the name is
/// one of the APIs or Resources of the shapes.
fn id(name: &str) -> String {
    let kind = match name {
        "h" | "db" => "resource",
        _ if name.ends_with("-api") => "api",
        _ => "component",
    };
    format!("{kind}:default/{name}")
}

/// Ids from names, sorted as ids.
fn ids(names: &[&str]) -> Vec<String> {
    let mut ids: Vec<String> = names.iter().map(|name| id(name)).collect();
    ids.sort();
    ids
}

fn node<'a>(analysis: &'a Analysis, name: &str) -> &'a Node {
    analysis
        .nodes
        .get(&id(name))
        .unwrap_or_else(|| panic!("no unmasked node {name}"))
}

fn pair<'a>(analysis: &'a Analysis, source: &str, target: &str) -> Option<&'a Pair> {
    analysis
        .d_simple
        .iter()
        .find(|pair| pair.source == id(source) && pair.target == id(target))
}

/// The betweenness of a pair before normalization, as `(num, den)`.
fn edge_value(analysis: &Analysis, source: &str, target: &str) -> (u64, u64) {
    let pair = pair(analysis, source, target).unwrap_or_else(|| panic!("no {source} → {target}"));
    (pair.betweenness.num, pair.betweenness.den)
}

fn node_value(analysis: &Analysis, name: &str) -> (u64, u64) {
    let value = &node(analysis, name).betweenness;
    (value.num, value.den)
}

fn labels(node: &Node) -> Vec<&str> {
    node.labels.iter().map(|label| label.id.as_str()).collect()
}

fn pair_labels<'a>(analysis: &'a Analysis, source: &str, target: &str) -> Vec<&'a str> {
    pair(analysis, source, target)
        .unwrap_or_else(|| panic!("no {source} → {target}"))
        .labels
        .iter()
        .map(|label| label.id.as_str())
        .collect()
}

fn articulation_point<'a>(analysis: &'a Analysis, name: &str) -> Option<&'a CutNode> {
    analysis
        .articulation_points
        .iter()
        .find(|point| point.id == id(name))
}

fn bridge<'a>(analysis: &'a Analysis, a: &str, b: &str) -> Option<&'a Bridge> {
    let nodes = ids(&[a, b]);
    analysis
        .bridges
        .iter()
        .find(|bridge| bridge.nodes.as_slice() == nodes.as_slice())
}

fn is_island_entity(id: &str) -> bool {
    id.contains("/extra-")
}

/// The name of an entity, from its id.
fn short(id: &str) -> &str {
    id.split('/').next_back().unwrap_or_default()
}

/// The articulation points and the bridges that hold no island entity, as names.
fn shape_cuts(analysis: &Analysis) -> (Vec<&str>, Vec<[&str; 2]>) {
    let points = analysis
        .articulation_points
        .iter()
        .filter(|point| !is_island_entity(&point.id))
        .map(|point| short(&point.id))
        .collect();
    let bridges = analysis
        .bridges
        .iter()
        .filter(|bridge| !bridge.nodes.iter().any(|id| is_island_entity(id)))
        .map(|bridge| [short(&bridge.nodes[0]), short(&bridge.nodes[1])])
        .collect();
    (points, bridges)
}

/// Every shape entity and shape pair that carries `label`, as names.
fn shape_carriers(analysis: &Analysis, label: &str) -> Vec<String> {
    let name = |id: &str| id.split('/').next_back().unwrap_or_default().to_owned();
    let nodes = analysis
        .nodes
        .iter()
        .filter(|(id, node)| !is_island_entity(id) && labels(node).contains(&label))
        .map(|(id, _)| name(id));
    let pairs = analysis
        .d_simple
        .iter()
        .filter(|pair| !is_island_entity(&pair.source))
        .filter(|pair| pair.labels.iter().any(|found| found.id == label))
        .map(|pair| format!("{} → {}", name(&pair.source), name(&pair.target)));
    nodes.chain(pairs).collect()
}

const ISLAND_UNMASKED: usize = 4;

// ---------------------------------------------------------------------------------------
// Conventions
// ---------------------------------------------------------------------------------------

/// "`n` is the number of unmasked nodes of D for the whole fixture, island included", and
/// the island adds four unmasked nodes, one masked node and two edges.
#[test]
fn conventions_n_counts_the_unmasked_nodes_island_included() {
    for (fixture, shape_unmasked) in [
        ("linear-chain", 4),
        ("star", 6),
        ("fan-out", 6),
        ("diamond", 4),
        ("shared-database", 6),
        ("bridge", 12),
        ("cycle", 5),
        ("disconnected", 6),
        ("multi-path", 5),
        ("library-pass-through", 5),
        ("self-consumption", 9),
        ("workload-hints", 15),
        ("workload-hints-changed", 14),
        ("proposal-rows", 10),
    ] {
        let analysis = analysis(fixture);
        assert_eq!(analysis.n, shape_unmasked + ISLAND_UNMASKED, "{fixture}");
        assert!(
            analysis.masked.contains(&id("extra-lib")),
            "{fixture}: extra-lib is masked"
        );
        for provider in ["extra-p1", "extra-p2"] {
            assert!(
                pair(&analysis, "extra-api", provider).is_some(),
                "{fixture}: extra-api → {provider}"
            );
        }
        assert_eq!(node(&analysis, "extra-svc").exposure.count, 0, "{fixture}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Dependency projection D
// ---------------------------------------------------------------------------------------

#[test]
fn dependency_projection_sole_provider_consuming_its_own_api() {
    let analysis = analysis("self-consumption");
    assert!(pair(&analysis, "own-api", "svc").is_some());
    assert!(pair(&analysis, "c1", "own-api").is_some());
    assert!(pair(&analysis, "c2", "own-api").is_some());
    assert!(pair(&analysis, "svc", "own-api").is_none());
    assert_eq!(
        node(&analysis, "svc").blast_radius.ids,
        ids(&["own-api", "c1", "c2"])
    );
}

#[test]
fn dependency_projection_sole_provider_requiring_its_own_api_through_depends_on() {
    let analysis = analysis("self-consumption");
    assert!(pair(&analysis, "dep-api", "dep-svc").is_some());
    assert!(pair(&analysis, "dep-svc", "dep-api").is_none());
}

#[test]
fn dependency_projection_provider_set_is_read_before_the_mask() {
    let analysis = analysis("library-pass-through");
    assert!(pair(&analysis, "mixed-api", "svc").is_some());
    assert!(pair(&analysis, "mixed-api", "lib").is_some());
    let blast = &node(&analysis, "svc").blast_radius;
    assert_eq!(blast.ids, ids(&["mixed-api"]));
    assert_eq!(blast.through_multi_provider_api, Some(ids(&["mixed-api"])));
}

// ---------------------------------------------------------------------------------------
// Requirement: Coupling projection U
// ---------------------------------------------------------------------------------------

#[test]
fn coupling_projection_shared_database_is_not_an_articulation_point() {
    let analysis = analysis("shared-database");
    assert_eq!(node(&analysis, "db").blast_radius.count, 5);
    assert!(articulation_point(&analysis, "db").is_none());
}

// ---------------------------------------------------------------------------------------
// Requirement: Excluded-type mask
// ---------------------------------------------------------------------------------------

#[test]
fn excluded_type_mask_chain_through_a_library_is_kept() {
    let analysis = analysis("library-pass-through");
    let db = node(&analysis, "db");
    assert_eq!(db.blast_radius.ids, ids(&["mixed-api", "svc"]));
    assert_eq!(db.blast_radius.count, 2);
    let svc = node(&analysis, "svc");
    assert_eq!(svc.exposure.ids, ids(&["db"]));
    assert_eq!(svc.exposure.count, 1);

    // `lib` appears in no target list, no label and no count.
    let lib = id("lib");
    assert!(!analysis.nodes.contains_key(&lib));
    for (name, node) in &analysis.nodes {
        let sets = [
            &node.fan_in.direct.ids,
            &node.fan_in.via_excluded.ids,
            &node.fan_out.direct.ids,
            &node.fan_out.via_excluded.ids,
            &node.blast_radius.ids,
            &node.exposure.ids,
        ];
        assert!(
            sets.iter().all(|set| !set.contains(&lib)),
            "{name} counts lib"
        );
    }
    // Excluded types `library` and an excluded count of 3.
    assert_eq!(analysis.thresholds.excluded_types, ["library"]);
    assert_eq!(analysis.masked, ids(&["extra-lib", "lib", "lib2"]));
}

// ---------------------------------------------------------------------------------------
// Requirement: Fan-in and fan-out
// ---------------------------------------------------------------------------------------

#[test]
fn fan_in_and_fan_out_star() {
    let analysis = analysis("star");
    let h = node(&analysis, "h");
    assert_eq!(h.fan_in.direct.count, 5);
    assert_eq!(h.fan_in.direct.ids, ids(&["s1", "s2", "s3", "s4", "s5"]));
    assert_eq!(h.fan_out.direct.count, 0);
    for name in ["s1", "s2", "s3", "s4", "s5"] {
        let s = node(&analysis, name);
        assert_eq!(s.fan_in.direct.count + s.fan_in.via_excluded.count, 0);
        assert_eq!(s.fan_out.direct.count, 1);
    }
}

#[test]
fn fan_in_and_fan_out_neighbor_reached_only_through_a_library() {
    let analysis = analysis("library-pass-through");
    let db = node(&analysis, "db");
    assert_eq!(db.fan_in.direct.count, 0);
    assert_eq!(db.fan_in.via_excluded.count, 2);
    assert_eq!(db.fan_in.via_excluded.ids, ids(&["mixed-api", "svc"]));
    let svc = node(&analysis, "svc");
    assert_eq!(svc.fan_out.direct.count, 0);
    assert_eq!(svc.fan_out.via_excluded.count, 1);
    assert_eq!(svc.fan_out.via_excluded.ids, ids(&["db"]));
    assert_eq!(svc.fan_in.direct.count, 1);
    assert_eq!(svc.fan_in.direct.ids, ids(&["mixed-api"]));
}

#[test]
fn fan_in_and_fan_out_pair_joined_directly_and_through_a_library() {
    let analysis = analysis("library-pass-through");
    let cache = node(&analysis, "cache");
    assert_eq!(cache.fan_in.direct.count, 1);
    assert_eq!(cache.fan_in.direct.ids, ids(&["app"]));
    assert_eq!(cache.fan_in.via_excluded.count, 0);
    assert_eq!(cache.blast_radius.ids, ids(&["app"]));
}

// ---------------------------------------------------------------------------------------
// Requirement: Blast radius and exposure
// ---------------------------------------------------------------------------------------

#[test]
fn blast_radius_and_exposure_linear_chain() {
    let analysis = analysis("linear-chain");
    assert_eq!(node(&analysis, "d").blast_radius.ids, ids(&["a", "b", "c"]));
    assert_eq!(node(&analysis, "c").blast_radius.ids, ids(&["a", "b"]));
    assert!(node(&analysis, "a").blast_radius.ids.is_empty());
    assert_eq!(node(&analysis, "a").exposure.ids, ids(&["b", "c", "d"]));
    assert!(node(&analysis, "d").exposure.ids.is_empty());
}

#[test]
fn blast_radius_and_exposure_diamond_counts_each_dependent_once() {
    let analysis = analysis("diamond");
    let blast = &node(&analysis, "d").blast_radius;
    assert_eq!(blast.ids, ids(&["a", "b", "c"]));
    assert_eq!(blast.count, 3);
}

#[test]
fn blast_radius_and_exposure_shared_database_by_system_and_owner() {
    let analysis = analysis("shared-database");
    let blast = &node(&analysis, "db").blast_radius;
    assert_eq!(blast.ids, ids(&["o1", "o2", "p1", "s1", "w"]));
    assert_eq!(blast.count, 5);
    let counts = |entries: &[(&str, usize)]| {
        entries
            .iter()
            .map(|(key, count)| ((*key).to_owned(), *count))
            .collect::<std::collections::BTreeMap<String, usize>>()
    };
    assert_eq!(
        blast.by_system,
        counts(&[
            ("system:default/orders", 2),
            ("system:default/payments", 1),
            ("system:default/shipping", 1),
            ("system:default/storefront", 1),
        ])
    );
    assert_eq!(
        blast.by_owner,
        counts(&[
            ("group:default/team-orders", 2),
            ("group:default/team-payments", 1),
            ("group:default/team-shipping", 1),
            ("group:default/team-web", 1),
        ])
    );
    assert_eq!(blast.by_domain, counts(&[("domain:default/retail", 5)]));
    assert_eq!(blast.by_kind, counts(&[("Component", 5)]));
}

#[test]
fn blast_radius_and_exposure_blast_radius_through_a_multi_provider_api() {
    let analysis = analysis("self-consumption");
    assert!(pair(&analysis, "pair-api", "p1").is_some());
    assert!(pair(&analysis, "pair-api", "p2").is_some());
    assert!(pair(&analysis, "p1", "pair-api").is_some());
    let blast = &node(&analysis, "p2").blast_radius;
    assert_eq!(blast.ids, ids(&["pair-api", "p1"]));
    assert_eq!(blast.through_multi_provider_api, Some(ids(&["pair-api"])));
}

// ---------------------------------------------------------------------------------------
// Requirement: Dependency depth
// ---------------------------------------------------------------------------------------

fn depth(analysis: &Analysis, name: &str) -> (usize, usize) {
    let depth = &node(analysis, name).depth;
    (depth.above, depth.below)
}

#[test]
fn dependency_depth_linear_chain() {
    let analysis = analysis("linear-chain");
    assert_eq!(depth(&analysis, "a"), (0, 3));
    assert_eq!(depth(&analysis, "b"), (1, 2));
    assert_eq!(depth(&analysis, "c"), (2, 1));
    assert_eq!(depth(&analysis, "d"), (3, 0));
}

#[test]
fn dependency_depth_longest_chain_wins_over_shortest() {
    let analysis = analysis("multi-path");
    assert_eq!(depth(&analysis, "s").1, 3);
    assert_eq!(depth(&analysis, "t").0, 3);
    assert_eq!(depth(&analysis, "m"), (1, 1));
}

#[test]
fn dependency_depth_cycle_is_one_step() {
    let analysis = analysis("cycle");
    assert_eq!(depth(&analysis, "in"), (0, 2));
    assert_eq!(depth(&analysis, "x"), (1, 1));
    assert_eq!(depth(&analysis, "y"), (1, 1));
    assert_eq!(depth(&analysis, "z"), (1, 1));
    assert_eq!(depth(&analysis, "out"), (2, 0));
}

#[test]
fn dependency_depth_hop_through_a_library_counts() {
    let analysis = analysis("library-pass-through");
    assert_eq!(depth(&analysis, "svc"), (1, 2));
    assert_eq!(depth(&analysis, "db").0, 3);
}

// ---------------------------------------------------------------------------------------
// Requirement: Node and edge betweenness. Values before normalization: the spec writes
// `k/((n-1)(n-2))` for a node and `k/(n(n-1))` for an edge, and the files hold `k`.
// ---------------------------------------------------------------------------------------

#[test]
fn node_and_edge_betweenness_linear_chain() {
    let analysis = analysis("linear-chain");
    assert_eq!(node_value(&analysis, "b"), (2, 1));
    assert_eq!(node_value(&analysis, "c"), (2, 1));
    assert_eq!(node_value(&analysis, "a"), (0, 1));
    assert_eq!(node_value(&analysis, "d"), (0, 1));
    assert_eq!(edge_value(&analysis, "a", "b"), (3, 1));
    assert_eq!(edge_value(&analysis, "b", "c"), (4, 1));
    assert_eq!(edge_value(&analysis, "c", "d"), (3, 1));
}

#[test]
fn node_and_edge_betweenness_diamond_splits_evenly() {
    let analysis = analysis("diamond");
    assert_eq!(node_value(&analysis, "b"), (1, 2));
    assert_eq!(node_value(&analysis, "c"), (1, 2));
    assert_eq!(node_value(&analysis, "a"), (0, 1));
    assert_eq!(node_value(&analysis, "d"), (0, 1));
    for (source, target) in [("a", "b"), ("a", "c"), ("b", "d"), ("c", "d")] {
        assert_eq!(edge_value(&analysis, source, target), (3, 2));
    }
}

#[test]
fn node_and_edge_betweenness_only_shortest_paths_count() {
    let analysis = analysis("multi-path");
    assert_eq!(node_value(&analysis, "m"), (0, 1));
    assert_eq!(node_value(&analysis, "p"), (1, 1));
    assert_eq!(node_value(&analysis, "q"), (1, 1));
    assert_eq!(node_value(&analysis, "s"), (0, 1));
    assert_eq!(node_value(&analysis, "t"), (0, 1));
}

#[test]
fn node_and_edge_betweenness_star_has_no_transit() {
    let analysis = analysis("star");
    for name in ["h", "s1", "s2", "s3", "s4", "s5"] {
        assert_eq!(node_value(&analysis, name), (0, 1), "{name}");
    }
}

#[test]
fn node_and_edge_betweenness_bridge_edge_carries_every_cross_cluster_chain() {
    let analysis = analysis("bridge");
    assert_eq!(edge_value(&analysis, "l1", "r1"), (36, 1));
    assert_eq!(node_value(&analysis, "l1"), (30, 1));
    assert_eq!(node_value(&analysis, "r1"), (30, 1));
    assert_eq!(node_value(&analysis, "l2"), (21, 1));
    assert_eq!(node_value(&analysis, "r2"), (21, 1));
    assert_eq!(edge_value(&analysis, "l2", "l1"), (28, 1));
    assert_eq!(edge_value(&analysis, "r1", "r2"), (28, 1));
}

/// `svc → lib → db` adds 1 to each of its two edges. `svc → lib` lies on no other
/// shortest path; `lib → db` also carries `mixed-api → lib → db`.
#[test]
fn node_and_edge_betweenness_masked_node_is_not_an_endpoint() {
    let analysis = analysis("library-pass-through");
    assert_eq!(analysis.n, 9);
    assert!(!analysis.nodes.contains_key(&id("lib")));
    assert_eq!(edge_value(&analysis, "svc", "lib"), (1, 1));
    assert_eq!(edge_value(&analysis, "lib", "db"), (2, 1));
}

// ---------------------------------------------------------------------------------------
// Requirement: Cycles and the cycle member label
// ---------------------------------------------------------------------------------------

#[test]
fn cycles_three_node_cycle() {
    let analysis = analysis("cycle");
    assert_eq!(analysis.cycles.len(), 1);
    // `x`, `y`, `z` in that order.
    let members = vec![id("x"), id("y"), id("z")];
    assert_eq!(analysis.cycles[0].members, members);
    for name in ["x", "y", "z"] {
        let label = node(&analysis, name)
            .labels
            .iter()
            .find(|label| label.id == "cycle-member")
            .unwrap_or_else(|| panic!("{name} carries cycle-member"));
        assert_eq!(label.ids.as_ref(), Some(&members));
    }
    for name in ["in", "out"] {
        assert!(!labels(node(&analysis, name)).contains(&"cycle-member"));
    }
}

#[test]
fn cycles_acyclic_shapes_report_no_cycle() {
    for fixture in ["linear-chain", "diamond", "multi-path", "star"] {
        let analysis = analysis(fixture);
        assert!(analysis.cycles.is_empty(), "{fixture}");
        assert!(
            shape_carriers(&analysis, "cycle-member").is_empty(),
            "{fixture}"
        );
    }
}

#[test]
fn cycles_multi_provider_self_consumption_is_not_a_cycle() {
    let analysis = analysis("self-consumption");
    assert!(analysis.cycles.is_empty());
    assert_eq!(
        analysis.not_reported_as_cycle,
        vec![ids(&["pair-api", "p1"])]
    );
    assert!(!labels(node(&analysis, "p1")).contains(&"cycle-member"));
    assert!(!labels(node(&analysis, "pair-api")).contains(&"cycle-member"));
}

#[test]
fn cycles_sole_provider_self_consumption_is_not_a_cycle() {
    let analysis = analysis("self-consumption");
    let groups = analysis
        .cycles
        .iter()
        .map(|cycle| &cycle.members)
        .chain(&analysis.not_reported_as_cycle);
    for members in groups {
        assert!(!members.contains(&id("svc")) && !members.contains(&id("own-api")));
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Islands
// ---------------------------------------------------------------------------------------

#[test]
fn islands_disconnected() {
    let analysis = analysis("disconnected");
    let islands: Vec<&Vec<String>> = analysis
        .islands
        .iter()
        .map(|island| &island.members)
        .collect();
    // The `extra-api` island of size 3 comes before the `a` island: `api:` sorts before
    // `component:`. Then `b`, then the three islands of size 1 by id.
    assert_eq!(
        islands,
        [
            &ids(&["extra-api", "extra-p1", "extra-p2"]),
            &ids(&["a1", "a2", "a3"]),
            &ids(&["b1", "b2"]),
            &ids(&["extra-lib"]),
            &ids(&["extra-svc"]),
            &ids(&["solo"]),
        ]
    );
    let sizes: Vec<usize> = analysis.islands.iter().map(|island| island.size).collect();
    assert_eq!(sizes, [3, 3, 2, 1, 1, 1]);
    // The last of the two island entities of size 1 is marked as an excluded type.
    assert_eq!(analysis.masked, ids(&["extra-lib"]));
}

#[test]
fn islands_connected_shape_is_one_island() {
    let analysis = analysis("bridge");
    let first = &analysis.islands[0];
    assert_eq!(first.size, 12);
    assert_eq!(
        first.members,
        ids(&[
            "l1", "l2", "l3", "l4", "l5", "l6", "r1", "r2", "r3", "r4", "r5", "r6"
        ])
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Articulation points and bridges
// ---------------------------------------------------------------------------------------

fn cut_node(analysis: &Analysis, name: &str) -> (Vec<usize>, usize) {
    let point = articulation_point(analysis, name)
        .unwrap_or_else(|| panic!("{name} is an articulation point"));
    (point.pieces.clone(), point.separated)
}

fn cut_edge(analysis: &Analysis, a: &str, b: &str) -> (Vec<usize>, usize) {
    let bridge = bridge(analysis, a, b).unwrap_or_else(|| panic!("{a}–{b} is a bridge"));
    (bridge.pieces.clone(), bridge.separated)
}

#[test]
fn articulation_points_and_bridges_linear_chain() {
    let analysis = analysis("linear-chain");
    let (points, bridges) = shape_cuts(&analysis);
    assert_eq!(points, ["b", "c"]);
    assert_eq!(cut_node(&analysis, "b"), (vec![1, 2], 1));
    assert_eq!(cut_node(&analysis, "c"), (vec![1, 2], 1));
    assert_eq!(bridges, [["a", "b"], ["b", "c"], ["c", "d"]]);
    assert_eq!(cut_edge(&analysis, "a", "b").1, 1);
    assert_eq!(cut_edge(&analysis, "b", "c"), (vec![2, 2], 2));
    assert_eq!(cut_edge(&analysis, "c", "d").1, 1);
}

#[test]
fn articulation_points_and_bridges_star() {
    let analysis = analysis("star");
    let (points, bridges) = shape_cuts(&analysis);
    assert_eq!(points, ["h"]);
    assert_eq!(cut_node(&analysis, "h"), (vec![1, 1, 1, 1, 1], 4));
    assert_eq!(bridges.len(), 5);
    for name in ["s1", "s2", "s3", "s4", "s5"] {
        assert_eq!(cut_edge(&analysis, name, "h").1, 1, "{name}");
    }
}

#[test]
fn articulation_points_and_bridges_diamond_and_multi_path_have_none() {
    for fixture in ["diamond", "multi-path"] {
        let analysis = analysis(fixture);
        let (points, bridges) = shape_cuts(&analysis);
        assert!(points.is_empty() && bridges.is_empty(), "{fixture}");
    }
}

#[test]
fn articulation_points_and_bridges_bridge_between_two_clusters() {
    let analysis = analysis("bridge");
    let (points, bridges) = shape_cuts(&analysis);
    assert_eq!(points, ["l1", "r1"]);
    assert_eq!(cut_node(&analysis, "l1"), (vec![5, 6], 5));
    assert_eq!(cut_node(&analysis, "r1"), (vec![5, 6], 5));
    assert_eq!(bridges, [["l1", "r1"]]);
    assert_eq!(cut_edge(&analysis, "l1", "r1"), (vec![6, 6], 6));
    let edge_ids = &bridge(&analysis, "l1", "r1")
        .unwrap_or_else(|| panic!("l1–r1 is a bridge"))
        .edge_ids;
    assert_eq!(
        edge_ids,
        &["component:default/l1 technical component:default/r1"]
    );
}

#[test]
fn articulation_points_and_bridges_another_island_does_not_count() {
    let analysis = analysis("disconnected");
    assert_eq!(cut_node(&analysis, "a2"), (vec![1, 1], 1));
}

// ---------------------------------------------------------------------------------------
// Requirement: Cross-boundary sharing and shared labels
// ---------------------------------------------------------------------------------------

fn refs(kind: &str, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| format!("{kind}:default/{name}"))
        .collect()
}

#[test]
fn cross_boundary_sharing_shared_database() {
    let analysis = analysis("shared-database");
    let sharing = &node(&analysis, "db").sharing;
    assert_eq!(sharing.direct.systems.count, 3);
    assert_eq!(
        sharing.direct.systems.ids,
        refs("system", &["orders", "payments", "shipping"])
    );
    assert_eq!(sharing.direct.owners.count, 3);
    assert_eq!(sharing.transitive.systems.count, 4);
    assert_eq!(
        sharing.transitive.systems.ids,
        refs("system", &["orders", "payments", "shipping", "storefront"])
    );
    assert_eq!(sharing.transitive.owners.count, 4);
    assert_eq!(
        sharing.transitive.owners.ids,
        refs(
            "group",
            &["team-orders", "team-payments", "team-shipping", "team-web"]
        )
    );
}

#[test]
fn cross_boundary_sharing_star_in_one_system() {
    let analysis = analysis("star");
    let sharing = &node(&analysis, "h").sharing;
    for spans in [&sharing.direct, &sharing.transitive] {
        assert_eq!(spans.systems.ids, refs("system", &["star"]));
        assert_eq!(spans.owners.ids, refs("group", &["team-star"]));
    }
}

#[test]
fn cross_boundary_sharing_shared_database_is_a_shared_resource() {
    let analysis = analysis("shared-database");
    let label = node(&analysis, "db")
        .labels
        .iter()
        .find(|label| label.id == "shared-resource")
        .unwrap_or_else(|| panic!("db carries shared-resource"));
    assert_eq!(label.systems.as_ref().map(Vec::len), Some(3));
    assert_eq!(label.owners.as_ref().map(Vec::len), Some(3));
    assert_eq!(label.ids, Some(ids(&["o1", "o2", "p1", "s1"])));
}

#[test]
fn cross_boundary_sharing_resource_used_inside_one_system_is_not_shared() {
    let analysis = analysis("star");
    assert!(!labels(node(&analysis, "h")).contains(&"shared-resource"));
}

#[test]
fn cross_boundary_sharing_api_consumed_from_two_systems() {
    let analysis = analysis("self-consumption");
    let label = node(&analysis, "own-api")
        .labels
        .iter()
        .find(|label| label.id == "shared-api")
        .unwrap_or_else(|| panic!("own-api carries shared-api"));
    assert_eq!(label.systems, Some(refs("system", &["alpha", "beta"])));
    assert_eq!(
        label.owners,
        Some(refs("group", &["team-alpha", "team-beta"]))
    );
    assert_eq!(label.ids, Some(ids(&["c1", "c2"])));
}

#[test]
fn cross_boundary_sharing_api_with_one_consumer_is_not_shared() {
    let analysis = analysis("self-consumption");
    assert!(!labels(node(&analysis, "pair-api")).contains(&"shared-api"));
}

// ---------------------------------------------------------------------------------------
// Requirement: API consumer set
// ---------------------------------------------------------------------------------------

#[test]
fn api_consumer_set_sole_provider_is_not_its_own_consumer() {
    let analysis = analysis("self-consumption");
    let consumers = |name: &str| {
        node(&analysis, name)
            .consumers
            .as_ref()
            .map(|consumers| consumers.ids.clone())
    };
    assert_eq!(consumers("own-api"), Some(ids(&["c1", "c2"])));
    assert_eq!(consumers("dep-api"), Some(Vec::new()));
    assert_eq!(consumers("pair-api"), Some(ids(&["p1"])));
}

// ---------------------------------------------------------------------------------------
// Requirement: Label evidence and thresholds
// ---------------------------------------------------------------------------------------

#[test]
fn label_evidence_evidence_on_a_labelled_target() {
    let analysis = analysis("star");
    assert_eq!(analysis.thresholds.top_percent, 5);
    let label = node(&analysis, "h")
        .labels
        .iter()
        .find(|label| label.id == "fan-in-hub")
        .unwrap_or_else(|| panic!("h carries fan-in-hub"));
    assert_eq!(label.floor, Some(5));
    assert_eq!(label.value, Some(5.into()));
    assert_eq!(label.rank, Some(1));
    assert_eq!(label.population, Some(10));
    assert_eq!(label.ids, Some(ids(&["s1", "s2", "s3", "s4", "s5"])));
}

#[test]
fn label_evidence_defaults() {
    for fixture in ["star", "bridge", "library-pass-through"] {
        let thresholds = analysis(fixture).thresholds;
        assert_eq!(thresholds.top_percent, 5);
        assert_eq!(thresholds.fan_in_floor, 5);
        assert_eq!(thresholds.fan_out_floor, 5);
        assert_eq!(thresholds.transit_floor, 5);
        assert_eq!(thresholds.potential_spof_floor, 5);
        assert_eq!(thresholds.separated_floor, 5);
    }
}

#[test]
fn label_evidence_tied_values_share_a_rank() {
    let analysis = analysis("diamond");
    let b = node(&analysis, "b").betweenness.rank;
    assert_eq!(b, node(&analysis, "c").betweenness.rank);
    assert_eq!(b, Some(1));
}

// ---------------------------------------------------------------------------------------
// Requirement: Hub labels
// ---------------------------------------------------------------------------------------

#[test]
fn hub_labels_star_hub_is_a_fan_in_hub() {
    let analysis = analysis("star");
    // No other fixture entity has a fan-in above 4.
    for (name, node) in &analysis.nodes {
        assert!(*name == id("h") || node.fan_in.direct.count <= 4, "{name}");
    }
    let h = node(&analysis, "h");
    assert_eq!(h.fan_in.direct.count, 5);
    assert_eq!(h.fan_in.rank, 1);
    assert_eq!(shape_carriers(&analysis, "fan-in-hub"), ["h"]);
}

#[test]
fn hub_labels_fan_out_hub_at_the_default_floor() {
    let analysis = analysis("fan-out");
    // No other fixture entity has a fan-out above 2.
    for (name, node) in &analysis.nodes {
        assert!(*name == id("g") || node.fan_out.direct.count <= 2, "{name}");
    }
    let g = node(&analysis, "g");
    assert_eq!(g.fan_out.direct.count, 5);
    assert_eq!(g.fan_out.rank, 1);
    assert_eq!(shape_carriers(&analysis, "fan-out-hub"), ["g"]);
    // `g` carries no other label, and no entity of the fixture carries `fan-in-hub`.
    assert_eq!(labels(g), ["fan-out-hub"]);
    for (name, node) in &analysis.nodes {
        assert!(!labels(node).contains(&"fan-in-hub"), "{name}");
    }
}

#[test]
fn hub_labels_rank_1_below_the_floor_is_not_a_hub() {
    let analysis = analysis("shared-database");
    let db = node(&analysis, "db");
    assert_eq!((db.fan_in.direct.count, db.fan_in.rank), (4, 1));
    assert!(!labels(db).contains(&"fan-in-hub"));
    let w = node(&analysis, "w");
    assert_eq!((w.fan_out.direct.count, w.fan_out.rank), (4, 1));
    assert!(!labels(w).contains(&"fan-out-hub"));
}

// ---------------------------------------------------------------------------------------
// Requirement: Transit point label
// ---------------------------------------------------------------------------------------

#[test]
fn transit_point_bridge_ends_and_bridge_edge() {
    let analysis = analysis("bridge");
    for name in ["l1", "r1"] {
        let end = node(&analysis, name);
        assert_eq!(end.betweenness.rank, Some(1), "{name}");
        assert!(labels(end).contains(&"transit-point"), "{name}");
    }
    let edge = pair(&analysis, "l1", "r1").unwrap_or_else(|| panic!("no l1 → r1"));
    assert_eq!(edge.betweenness.rank, Some(1));
    assert!(pair_labels(&analysis, "l1", "r1").contains(&"transit-point"));
}

/// The scenario sets `p` to 100; a value of 0 cannot reach the floor under the defaults
/// either.
#[test]
fn transit_point_zero_betweenness_is_never_a_transit_point() {
    let analysis = analysis("star");
    assert!(shape_carriers(&analysis, "transit-point").is_empty());
}

// ---------------------------------------------------------------------------------------
// Requirement: Cluster coupling label
// ---------------------------------------------------------------------------------------

#[test]
fn cluster_coupling_bridge_fixture_is_labelled() {
    let analysis = analysis("bridge");
    assert_eq!(analysis.thresholds.separated_floor, 5);
    assert_eq!(
        shape_carriers(&analysis, "cluster-coupling"),
        ["l1", "r1", "l1 → r1"]
    );
}

#[test]
fn cluster_coupling_leaf_neighbors_do_not_make_a_coupling() {
    let star = analysis("star");
    assert_eq!(cut_node(&star, "h").1, 4);
    assert!(shape_carriers(&star, "cluster-coupling").is_empty());

    let chain = analysis("linear-chain");
    let (points, _) = shape_cuts(&chain);
    assert_eq!(points, ["b", "c"]);
    let largest = chain
        .articulation_points
        .iter()
        .map(|point| point.separated)
        .chain(chain.bridges.iter().map(|bridge| bridge.separated))
        .max();
    assert_eq!(largest, Some(2));
    assert!(shape_carriers(&chain, "cluster-coupling").is_empty());
}

// ---------------------------------------------------------------------------------------
// Requirement: Edge labels and edge rank population
// ---------------------------------------------------------------------------------------

/// The scenario sets `p` to 100 and the transit floor to 1 for the label on `app → cache`;
/// the population and the edges that can never carry a label do not depend on them.
#[test]
fn edge_labels_edge_through_a_library_is_never_labelled() {
    let analysis = analysis("library-pass-through");
    for (source, target) in [
        ("svc", "lib"),
        ("lib", "db"),
        ("app", "lib2"),
        ("lib2", "cache"),
        ("mixed-api", "lib"),
    ] {
        let edge =
            pair(&analysis, source, target).unwrap_or_else(|| panic!("no {source} → {target}"));
        assert!(edge.labels.is_empty(), "{source} → {target}");
        assert_eq!(edge.betweenness.rank, None, "{source} → {target}");
    }
    assert_eq!(analysis.rank_populations.edges.size, 4);
    let ranked: Vec<(&str, &str)> = analysis
        .d_simple
        .iter()
        .filter(|pair| pair.betweenness.rank.is_some())
        .map(|pair| (pair.source.as_str(), pair.target.as_str()))
        .collect();
    assert_eq!(
        ranked,
        [
            ("api:default/extra-api", "component:default/extra-p1"),
            ("api:default/extra-api", "component:default/extra-p2"),
            ("api:default/mixed-api", "component:default/svc"),
            ("component:default/app", "component:default/cache"),
        ]
    );
    // What gives `app → cache` the label at `p` 100 and a floor of 1: a value of 1.
    assert_eq!(edge_value(&analysis, "app", "cache"), (1, 1));
}

#[test]
fn edge_labels_population_on_the_bridge_fixture() {
    let analysis = analysis("bridge");
    assert_eq!(analysis.rank_populations.edges.size, 15);
    let shape = analysis
        .d_simple
        .iter()
        .filter(|pair| !is_island_entity(&pair.source))
        .count();
    assert_eq!((shape, analysis.d_simple.len() - shape), (13, 2));
    let edge = pair(&analysis, "l1", "r1").unwrap_or_else(|| panic!("no l1 → r1"));
    assert_eq!(edge.betweenness.rank, Some(1));
}

// ---------------------------------------------------------------------------------------
// Requirement: Potential SPOF label
// ---------------------------------------------------------------------------------------

#[test]
fn potential_spof_shared_database_is_a_potential_spof() {
    let analysis = analysis("shared-database");
    let label = node(&analysis, "db")
        .labels
        .iter()
        .find(|label| label.id == "potential-spof")
        .unwrap_or_else(|| panic!("db carries potential-spof"));
    assert_eq!(label.value, Some(5.into()));
    assert_eq!(label.floor, Some(5));
    assert_eq!(
        label.systems,
        Some(refs(
            "system",
            &["orders", "payments", "shipping", "storefront"]
        ))
    );
    assert_eq!(
        label.owners,
        Some(refs(
            "group",
            &["team-orders", "team-payments", "team-shipping", "team-web"]
        ))
    );
    assert_eq!(shape_carriers(&analysis, "potential-spof"), ["db"]);
}

#[test]
fn potential_spof_hub_inside_one_system_and_team_is_not_a_potential_spof() {
    let analysis = analysis("star");
    let h = node(&analysis, "h");
    assert_eq!(h.blast_radius.count, 5);
    assert_eq!(labels(h), ["fan-in-hub"]);
}

// ---------------------------------------------------------------------------------------
// Requirements: Target ranking and sorting; Label identifiers and display text
// ---------------------------------------------------------------------------------------

/// The blast radius counts behind the default order `d` (3), `c` (2), `b` (1), `a` (0).
#[test]
fn target_ranking_default_order() {
    let analysis = analysis("linear-chain");
    let counts: Vec<usize> = ["d", "c", "b", "a"]
        .iter()
        .map(|name| node(&analysis, name).blast_radius.count)
        .collect();
    assert_eq!(counts, [3, 2, 1, 0]);
}

/// `h` before every `s`, and the five `s` tie at a blast radius of 0.
#[test]
fn target_ranking_ties_by_entity_ref() {
    let analysis = analysis("star");
    assert_eq!(node(&analysis, "h").blast_radius.count, 5);
    for name in ["s1", "s2", "s3", "s4", "s5"] {
        assert_eq!(node(&analysis, name).blast_radius.count, 0, "{name}");
    }
}

/// `w` (4) first and `db` (0) last when sorted by fan-out.
#[test]
fn target_ranking_sort_by_another_dimension() {
    let analysis = analysis("shared-database");
    assert_eq!(node(&analysis, "w").fan_out.direct.count, 4);
    assert_eq!(node(&analysis, "db").fan_out.direct.count, 0);
    for name in ["o1", "o2", "p1", "s1"] {
        assert_eq!(node(&analysis, name).fan_out.direct.count, 1, "{name}");
    }
}

#[test]
fn label_identifiers_identifier_in_json() {
    let analysis = analysis("shared-database");
    assert_eq!(
        labels(node(&analysis, "db")),
        ["potential-spof", "shared-resource"]
    );
}

#[test]
fn label_identifiers_filter_by_identifier() {
    let analysis = analysis("cycle");
    let carriers: Vec<&String> = analysis
        .nodes
        .iter()
        .filter(|(_, node)| labels(node).contains(&"cycle-member"))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(carriers, [&id("x"), &id("y"), &id("z")]);
}

// ---------------------------------------------------------------------------------------
// The fixtures of the change `experiment-proposals`: what its design states of them,
// section "Fixtures"
// ---------------------------------------------------------------------------------------

/// The blast radius of a node and its labels.
fn position<'a>(analysis: &'a Analysis, id: &str) -> (usize, Vec<&'a str>) {
    let node = analysis
        .nodes
        .get(id)
        .unwrap_or_else(|| panic!("no unmasked node {id}"));
    (node.blast_radius.count, labels(node))
}

#[test]
fn workload_hints_every_hub_is_a_potential_spof() {
    let analysis = analysis("workload-hints");
    // Five consumers, and the API it alone provides.
    let selector = node(&analysis, "hub-selector");
    assert_eq!(selector.fan_in.direct.count, 6);
    assert_eq!(
        selector.blast_radius.ids,
        ids(&["hub-api", "u1", "u2", "u3", "u4", "u5"])
    );
    assert_eq!(labels(selector), ["fan-in-hub", "potential-spof"]);
    for hub in [
        "hub-id",
        "hub-both",
        "hub-name",
        "hub-empty",
        "hub-set",
        "hub-multi",
        "hub-invalid",
        "hub-cluster",
    ] {
        assert_eq!(
            position(&analysis, &id(hub)),
            (5, vec!["potential-spof"]),
            "{hub}"
        );
    }
    assert_eq!(position(&analysis, &id("hub-api")), (0, vec![]));
    // The other side of the shape: each consumer requires the nine hubs.
    for consumer in ["u1", "u2", "u3", "u4", "u5"] {
        assert_eq!(
            position(&analysis, &id(consumer)),
            (0, vec!["fan-out-hub"]),
            "{consumer}"
        );
    }
}

#[test]
fn workload_hints_changed_hub_id_lost_its_label() {
    let analysis = analysis("workload-hints-changed");
    assert_eq!(position(&analysis, &id("hub-id")), (4, vec![]));
    assert!(!analysis.nodes.contains_key(&id("hub-both")));
    assert_eq!(
        position(&analysis, &id("hub-selector")),
        (6, vec!["fan-in-hub", "potential-spof"])
    );
}

#[test]
fn proposal_rows_apis_and_resources_carry_the_label_of_their_kind_alone() {
    let analysis = analysis("proposal-rows");
    for name in ["orders-api", "pay-api", "orphan-api"] {
        assert_eq!(
            position(&analysis, &id(name)),
            (2, vec!["shared-api"]),
            "{name}"
        );
    }
    for name in ["cache", "ledger"] {
        assert_eq!(
            position(&analysis, &format!("resource:default/{name}")),
            (2, vec!["shared-resource"]),
            "{name}"
        );
    }
    for name in ["orders", "pay-a", "pay-b"] {
        assert_eq!(position(&analysis, &id(name)), (3, vec![]), "{name}");
    }
}
