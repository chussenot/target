//! The properties of the analysis and of the labels on generated catalogs, and the corners
//! the fixtures do not hold. The scenarios of the spec run on the fixtures, in
//! `tests/label_fixtures.rs`.
//!
//! The catalogs come from the seeded generator of the projection tests. Each label is held
//! to its rule read the slow way, from the metrics of `crate::metrics` and the declared
//! attributes as strings.

use std::collections::BTreeSet;

use rayon::ThreadPoolBuilder;

use super::*;
use crate::config::Thresholds;
use crate::dto::targets::{Evidence, Sample};
use crate::model::{EdgeClass, Node};
use crate::projection::NodeKind;
use crate::projection::tests::{Rng, SEEDS, attribute_edges, content, edge, generated, node};

fn analyse(content: &Content, config: &AnalysisConfig) -> Analysis {
    Analysis::compute(content, config).expect("a projection")
}

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

fn service(name: &str) -> Node {
    node(&component(name), Some("service"))
}

fn library(name: &str) -> Node {
    node(&component(name), Some("library"))
}

fn requires(source: &str, target: &str) -> crate::model::Edge {
    edge(&component(source), EdgeClass::Technical, &component(target))
}

fn ids(labels: &[Label]) -> Vec<LabelId> {
    labels.iter().map(|label| label.id).collect()
}

fn labels_of(analysis: &Analysis, name: &str) -> Vec<LabelId> {
    ids(&analysis
        .node_by_id(&component(name))
        .unwrap_or_else(|| panic!("{name} is a target"))
        .labels)
}

fn pair_labels_of<'a>(analysis: &'a Analysis, source: &str, target: &str) -> &'a [Label] {
    let projection = analysis.projection();
    let ix = |name: &str| projection.index_of(&component(name)).expect("a node");
    let pair = projection
        .pair_between(ix(source), ix(target))
        .unwrap_or_else(|| panic!("{source} → {target} is an edge"));
    analysis.pair_labels(pair)
}

/// A generated content with random declared systems and owners on its nodes.
fn with_attributes(rng: &mut Rng) -> Content {
    let mut content = generated(rng);
    for node in &mut content.nodes {
        if rng.chance(70) {
            node.system = Some(format!("system:default/s{}", rng.below(3)));
            node.domain = Some(format!("domain:default/d{}", rng.below(2)));
        }
        if rng.chance(70) {
            node.owner = Some(format!("group:default/g{}", rng.below(3)));
        }
    }
    content
}

/// Random thresholds, low enough for every label to occur on a small catalog.
fn thresholds(rng: &mut Rng) -> Thresholds {
    Thresholds {
        top_percent: [1, 5, 30, 60, 100][rng.below(5)],
        fan_in_floor: rng.below(4) as u64,
        fan_out_floor: rng.below(4) as u64,
        transit_floor: rng.below(4) as u64,
        potential_spof_floor: rng.below(5) as u64,
        separated_floor: 1 + rng.below(3) as u64,
    }
}

#[test]
fn the_analysis_is_the_same_on_any_number_of_threads() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = with_attributes(&mut rng);
        let config = AnalysisConfig::default().with_thresholds(thresholds(&mut rng));
        let alone = analyse(&content, &config);
        for threads in [1, 2, 4] {
            let pool = ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .expect("a pool");
            let pooled = Analysis::compute_in(&content, &config, &pool).expect("a projection");
            assert_eq!(pooled, alone, "seed {seed}, {threads} threads");
        }
    }
}

#[test]
fn ownership_and_containment_edges_change_no_metric_and_no_label() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let bare = with_attributes(&mut rng);
        let config = AnalysisConfig::default().with_thresholds(thresholds(&mut rng));
        let mut with_edges = bare.clone();
        let added = attribute_edges(&mut rng, &bare);
        with_edges.edges.extend(added);
        let (bare, with_edges) = (analyse(&bare, &config), analyse(&with_edges, &config));
        assert_eq!(bare.nodes, with_edges.nodes, "seed {seed}");
        assert_eq!(bare.pair_labels, with_edges.pair_labels, "seed {seed}");
    }
}

/// Every label of every node, against its rule read from the metrics and from the declared
/// attributes as the content writes them.
#[test]
#[allow(clippy::too_many_lines)]
fn a_node_carries_a_label_exactly_when_its_rule_holds() {
    let mut seen: BTreeSet<LabelId> = BTreeSet::new();
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = with_attributes(&mut rng);
        let limits = thresholds(&mut rng);
        let config = AnalysisConfig::default().with_thresholds(limits);
        let analysis = analyse(&content, &config);
        let projection = analysis.projection();
        let mut reach = analysis.reach();
        let population = projection.unmasked_count();
        let top_rank = limits.top_rank(population);
        let declared = |ix: NodeIx| {
            content
                .nodes
                .iter()
                .find(|node| node.id == projection.node(ix).id)
                .expect("a node of the content")
        };
        let distinct = |nodes: &[NodeIx], attribute: fn(&Node) -> &Option<String>| {
            nodes
                .iter()
                .filter_map(|&ix| attribute(declared(ix)).clone())
                .collect::<BTreeSet<String>>()
        };
        let spans = |nodes: &[NodeIx]| {
            distinct(nodes, |node| &node.system).len() >= 2
                || distinct(nodes, |node| &node.owner).len() >= 2
        };
        let greater = |value: usize, of: &dyn Fn(&NodeAnalysis) -> usize| {
            1 + analysis
                .targets()
                .filter(|(_, node)| of(node) > value)
                .count()
        };

        for ix in projection.node_indices() {
            let context = format!("seed {seed}, {}", projection.node(ix).id);
            let Some(node) = analysis.node(ix) else {
                assert!(projection.is_masked(ix), "{context}");
                continue;
            };
            assert!(!projection.is_masked(ix), "{context}");
            let blast_radius = reach.blast_radius(ix).expect("an unmasked node");
            let exposure = reach.exposure(ix).expect("an unmasked node");
            let sharing = reach.sharing(ix).expect("an unmasked node");
            assert_eq!(
                node.fan_in,
                reach.fan_in(ix).expect("unmasked"),
                "{context}"
            );
            assert_eq!(
                node.fan_out,
                reach.fan_out(ix).expect("unmasked"),
                "{context}"
            );
            assert_eq!(node.blast_radius, blast_radius.nodes.len(), "{context}");
            assert_eq!(node.exposure, exposure.nodes.len(), "{context}");
            assert_eq!(
                node.through_multi_provider_api, blast_radius.through_multi_provider_api,
                "{context}"
            );
            for (size, spread) in [
                (node.direct, &sharing.direct),
                (node.transitive, &sharing.transitive),
            ] {
                assert_eq!(size.systems, spread.systems.ids.len(), "{context}");
                assert_eq!(size.domains, spread.domains.ids.len(), "{context}");
                assert_eq!(size.owners, spread.owners.ids.len(), "{context}");
            }
            assert_eq!(
                node.fan_in_rank,
                greater(node.fan_in.direct.len(), &|other| other.fan_in.direct.len()),
                "{context}"
            );
            assert_eq!(
                node.fan_out_rank,
                greater(node.fan_out.direct.len(), &|other| other
                    .fan_out
                    .direct
                    .len()),
                "{context}"
            );

            let mut expected: BTreeSet<LabelId> = BTreeSet::new();
            if node.fan_in_rank <= top_rank
                && node.fan_in.direct.len() as u64 >= limits.fan_in_floor
            {
                expected.insert(LabelId::FanInHub);
            }
            if node.fan_out_rank <= top_rank
                && node.fan_out.direct.len() as u64 >= limits.fan_out_floor
            {
                expected.insert(LabelId::FanOutHub);
            }
            #[allow(clippy::cast_precision_loss)]
            let transit_floor = limits.transit_floor as f64;
            if node.betweenness.rank <= top_rank
                && node.betweenness.before_normalization >= transit_floor
                && node.betweenness.before_normalization > 0.0
                && node.fan_in.direct.len() + node.fan_in.via_excluded.len() >= 1
                && node.fan_out.direct.len() + node.fan_out.via_excluded.len() >= 1
            {
                expected.insert(LabelId::TransitPoint);
            }
            if analysis
                .structure()
                .articulation_points()
                .iter()
                .any(|point| point.node == ix && point.separated as u64 >= limits.separated_floor)
            {
                expected.insert(LabelId::ClusterCoupling);
            }
            if analysis
                .structure()
                .cycles()
                .iter()
                .any(|cycle| cycle.members.contains(&ix))
            {
                expected.insert(LabelId::CycleMember);
            }
            let kind = projection.node(ix).kind;
            if kind == NodeKind::Resource && spans(&node.fan_in.direct) {
                expected.insert(LabelId::SharedResource);
            }
            if kind == NodeKind::Api && spans(&projection.consumers(ix)) {
                expected.insert(LabelId::SharedApi);
            }
            if blast_radius.nodes.len() as u64 >= limits.potential_spof_floor
                && spans(&blast_radius.nodes)
            {
                expected.insert(LabelId::PotentialSpof);
            }
            let carried = ids(&node.labels);
            assert_eq!(
                carried,
                expected.iter().copied().collect::<Vec<_>>(),
                "{context}, {limits:?}"
            );
            for label in &node.labels {
                assert_eq!(label.display_text, label.id.display_text(), "{context}");
                assert_eq!(label.rule, label.id.rule(), "{context}");
                if let Evidence::BlastRadius {
                    systems, owners, ..
                }
                | Evidence::Sharing {
                    systems, owners, ..
                } = &label.evidence
                {
                    let among: &[NodeIx] = match label.id {
                        LabelId::PotentialSpof => &blast_radius.nodes,
                        LabelId::SharedApi => &projection.consumers(ix),
                        _ => &node.fan_in.direct,
                    };
                    let names = |set: BTreeSet<String>| set.into_iter().collect::<Vec<_>>();
                    // The exact total and the first ids of the whole sorted list.
                    assert_eq!(
                        *systems,
                        Sample::of(names(distinct(among, |node| &node.system)))
                    );
                    assert_eq!(
                        *owners,
                        Sample::of(names(distinct(among, |node| &node.owner)))
                    );
                }
            }
            seen.extend(carried);
        }

        // The edges: a rank and the floor, or a bridge that separates enough; never with a
        // masked end.
        let edge_top_rank = limits.top_rank(analysis.populations().edges);
        for (position, pair) in projection.pairs().iter().enumerate() {
            let ix = PairIx(position);
            let context = format!("seed {seed}, pair {position}");
            let masked = projection.is_masked(pair.source) || projection.is_masked(pair.target);
            let score = analysis.betweenness().pair(ix).expect("a pair");
            let mut expected: BTreeSet<LabelId> = BTreeSet::new();
            #[allow(clippy::cast_precision_loss)]
            let transit_floor = limits.transit_floor as f64;
            if score.rank.is_some_and(|rank| rank <= edge_top_rank)
                && score.before_normalization >= transit_floor
                && score.before_normalization > 0.0
            {
                expected.insert(LabelId::TransitPoint);
            }
            if !masked
                && analysis.structure().bridges().iter().any(|bridge| {
                    projection.link(bridge.link).pairs.contains(&ix)
                        && bridge.separated as u64 >= limits.separated_floor
                })
            {
                expected.insert(LabelId::ClusterCoupling);
            }
            if masked {
                assert!(analysis.pair_labels(ix).is_empty(), "{context}");
                assert_eq!(score.rank, None, "{context}");
            }
            assert_eq!(
                ids(analysis.pair_labels(ix)),
                expected.iter().copied().collect::<Vec<_>>(),
                "{context}, {limits:?}"
            );
        }
        for label in LabelId::ALL {
            let tally = analysis.tally(label);
            assert_eq!(
                tally.nodes,
                analysis
                    .targets()
                    .filter(|(_, node)| ids(&node.labels).contains(&label))
                    .count()
            );
            assert_eq!(
                tally.pairs,
                analysis
                    .labelled_pairs()
                    .filter(|(_, labels)| ids(labels).contains(&label))
                    .count()
            );
        }
    }
    // The generator and the thresholds reach every label: the property is not vacuous.
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), LabelId::ALL);
}

/// `a → lib → b → a`: a cycle with a member of an excluded type.
#[test]
fn a_masked_member_of_a_cycle_is_marked_and_carries_no_label() {
    let content = content(
        vec![service("a"), library("lib"), service("b")],
        vec![
            requires("a", "lib"),
            requires("lib", "b"),
            requires("b", "a"),
        ],
    );
    let analysis = analyse(&content, &AnalysisConfig::default());
    assert!(analysis.node_by_id(&component("lib")).is_none());
    for name in ["a", "b"] {
        let node = analysis.node_by_id(&component(name)).expect("a target");
        assert_eq!(ids(&node.labels), [LabelId::CycleMember]);
        assert_eq!(
            node.labels[0].evidence,
            Evidence::Cycle {
                group: "cycle:component:default/a".to_owned(),
                size: 3,
                excluded_type_members: 1,
                through_multi_provider_api: false,
            }
        );
    }
    // The members are those of the cycle the evidence names by its smallest member.
    let projection = analysis.projection();
    let cycles = analysis.structure().cycles();
    assert_eq!(cycles.len(), 1);
    let members: Vec<&str> = cycles[0]
        .members
        .iter()
        .map(|&member| projection.node(member).id.as_str())
        .collect();
    assert_eq!(members, [component("a"), component("b"), component("lib")]);
    assert!(projection.is_masked(cycles[0].members[2]));
    assert_eq!(
        analysis.tally(LabelId::CycleMember),
        LabelTally { nodes: 2, pairs: 0 }
    );
}

/// Two stars of six leaves, `l` and `r`, whose hubs require each other: the bridge `l–r`
/// joins two pairs of D-simple.
fn two_stars(left_hub: Node, right_hub: Node) -> Content {
    let mut nodes = vec![left_hub, right_hub];
    let mut edges = vec![requires("l", "r"), requires("r", "l")];
    for position in 0..6 {
        for hub in ["l", "r"] {
            let leaf = format!("{hub}{position}");
            nodes.push(service(&leaf));
            edges.push(requires(&leaf, hub));
        }
    }
    content(nodes, edges)
}

#[test]
fn a_bridge_labels_every_pair_it_joins_with_every_edge_between_its_nodes() {
    let analysis = analyse(
        &two_stars(service("l"), service("r")),
        &AnalysisConfig::default(),
    );
    let both = vec![
        "component:default/l technical component:default/r".to_owned(),
        "component:default/r technical component:default/l".to_owned(),
    ];
    for (source, target) in [("l", "r"), ("r", "l")] {
        let coupling = pair_labels_of(&analysis, source, target)
            .iter()
            .find(|label| label.id == LabelId::ClusterCoupling)
            .unwrap_or_else(|| panic!("{source} → {target} carries cluster-coupling"));
        assert_eq!(
            coupling.evidence,
            Evidence::Separation {
                separated: 7,
                pieces: vec![7, 7],
                floor: 5,
                island: "island:component:default/l".to_owned(),
                island_size: 14,
                edge_ids: both.clone(),
            }
        );
    }
    // A leaf edge is a bridge that separates one node: reported, not labelled.
    assert!(
        !ids(pair_labels_of(&analysis, "l0", "l")).contains(&LabelId::ClusterCoupling),
        "separated 1 is below s"
    );
    assert!(labels_of(&analysis, "l").contains(&LabelId::ClusterCoupling));
    assert_eq!(
        analysis.tally(LabelId::ClusterCoupling),
        LabelTally { nodes: 2, pairs: 2 }
    );
}

#[test]
fn a_masked_articulation_point_and_an_edge_with_a_masked_end_carry_no_label() {
    let analysis = analyse(
        &two_stars(library("l"), service("r")),
        &AnalysisConfig::default().with_thresholds(Thresholds {
            top_percent: 100,
            transit_floor: 1,
            ..Thresholds::default()
        }),
    );
    // `l` is still an articulation point of U, and `l–r` still a bridge.
    let l = analysis.projection().index_of(&component("l")).expect("l");
    assert!(
        analysis
            .structure()
            .articulation_points()
            .iter()
            .any(|point| point.node == l && point.separated >= 5)
    );
    assert!(analysis.node(l).is_none());
    for (source, target) in [("l", "r"), ("r", "l"), ("l0", "l")] {
        assert!(
            pair_labels_of(&analysis, source, target).is_empty(),
            "{source} → {target}"
        );
    }
    assert!(labels_of(&analysis, "r").contains(&LabelId::ClusterCoupling));
}

/// `a → b → c` with a transit floor of zero: `b` transits one chain, `a` and `c` none.
#[test]
fn zero_betweenness_is_never_a_transit_point_whatever_the_floor() {
    let content = content(
        vec![service("a"), service("b"), service("c"), service("d")],
        vec![requires("a", "b"), requires("b", "c"), requires("d", "a")],
    );
    let analysis = analyse(
        &content,
        &AnalysisConfig::default().with_thresholds(Thresholds {
            top_percent: 100,
            transit_floor: 0,
            ..Thresholds::default()
        }),
    );
    assert!(labels_of(&analysis, "a").contains(&LabelId::TransitPoint));
    assert!(labels_of(&analysis, "b").contains(&LabelId::TransitPoint));
    for name in ["c", "d"] {
        assert!(
            !labels_of(&analysis, name).contains(&LabelId::TransitPoint),
            "{name} has betweenness 0"
        );
    }
}

/// Rank alone or floor alone never gives a hub label.
#[test]
fn a_hub_needs_the_rank_and_the_floor() {
    // `h` is required by three nodes and `g` by two: ranks 1 and 2 of 7.
    let content = content(
        vec![
            service("h"),
            service("g"),
            service("a"),
            service("b"),
            service("c"),
            service("d"),
            service("e"),
        ],
        vec![
            requires("a", "h"),
            requires("b", "h"),
            requires("c", "h"),
            requires("d", "g"),
            requires("e", "g"),
        ],
    );
    let with = |top_percent: u32, fan_in_floor: u64| {
        analyse(
            &content,
            &AnalysisConfig::default().with_thresholds(Thresholds {
                top_percent,
                fan_in_floor,
                ..Thresholds::default()
            }),
        )
    };
    // The floor alone: `g` reaches 2 and has rank 2, outside the top rank of 1.
    let analysis = with(5, 2);
    assert!(labels_of(&analysis, "h").contains(&LabelId::FanInHub));
    assert!(!labels_of(&analysis, "g").contains(&LabelId::FanInHub));
    // The rank alone: `h` has rank 1 and does not reach 4.
    assert!(!labels_of(&with(5, 4), "h").contains(&LabelId::FanInHub));
    // Both, once the top percent holds rank 2.
    assert!(labels_of(&with(30, 2), "g").contains(&LabelId::FanInHub));
}
