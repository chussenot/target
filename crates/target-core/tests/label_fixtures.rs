//! The scenarios of spec `graph-analytics` on the labels, their evidence and their
//! thresholds, on the fixture entity files and on the `analysis` key of their
//! `expected.json`. One test per scenario, named after it, in a module named after its
//! requirement.
//!
//! The first test holds every fixture to the whole label set of its `expected.json`: every
//! label the oracle records with its evidence, and no label it does not record. The
//! scenarios on `target targets` itself (order, filters, formats, wording) run on the
//! binary, in `crates/target-cli/tests/targets.rs`.

mod common;

use serde_json::{Value, json};
use target_core::analysis::{Analysis, NodeAnalysis};
use target_core::config::{AnalysisConfig, Thresholds};
use target_core::dto::targets::{Evidence, Group, GroupKind, Label, LabelId, Sample};
use target_core::model::EdgeClass;
use target_core::projection::PairIx;

use common::{SHAPE_FIXTURES, api, component, components, content, expected, resource};

const TOLERANCE: f64 = 1e-9;

/// The id of a fixture entity named as the spec names it: a Component unless the name is
/// one of the APIs or Resources of the shapes.
fn id(name: &str) -> String {
    match name {
        "h" | "db" => resource(name),
        _ if name.ends_with("-api") => api(name),
        _ => component(name),
    }
}

fn is_island_entity(id: &str) -> bool {
    id.split_once('/')
        .is_some_and(|(_, name)| name.starts_with("extra-"))
}

fn analyse(fixture: &str, config: &AnalysisConfig) -> Analysis {
    Analysis::compute(&content(fixture), config).unwrap_or_else(|error| panic!("{error}"))
}

/// A fixture under the default configuration.
fn fixture(fixture: &str) -> Analysis {
    analyse(fixture, &AnalysisConfig::default())
}

/// A fixture under the default configuration but for these thresholds.
fn with(fixture: &str, change: impl FnOnce(&mut Thresholds)) -> Analysis {
    let mut thresholds = Thresholds::default();
    change(&mut thresholds);
    analyse(
        fixture,
        &AnalysisConfig::default().with_thresholds(thresholds),
    )
}

fn node<'a>(analysis: &'a Analysis, name: &str) -> &'a NodeAnalysis {
    analysis
        .node_by_id(&id(name))
        .unwrap_or_else(|| panic!("{name} is a target"))
}

fn labels(analysis: &Analysis, name: &str) -> Vec<LabelId> {
    node(analysis, name)
        .labels
        .iter()
        .map(|label| label.id)
        .collect()
}

fn carries(analysis: &Analysis, name: &str, label: LabelId) -> bool {
    labels(analysis, name).contains(&label)
}

fn evidence<'a>(analysis: &'a Analysis, name: &str, label: LabelId) -> &'a Evidence {
    &node(analysis, name)
        .labels
        .iter()
        .find(|found| found.id == label)
        .unwrap_or_else(|| panic!("{name} carries {}", label.id()))
        .evidence
}

fn pair_ix(analysis: &Analysis, source: &str, target: &str) -> PairIx {
    let projection = analysis.projection();
    let ix = |name: &str| {
        projection
            .index_of(&id(name))
            .unwrap_or_else(|| panic!("{name} is a node of the projection"))
    };
    projection
        .pair_between(ix(source), ix(target))
        .unwrap_or_else(|| panic!("{source} → {target} is an edge of D-simple"))
}

fn pair_labels<'a>(analysis: &'a Analysis, source: &str, target: &str) -> &'a [Label] {
    analysis.pair_labels(pair_ix(analysis, source, target))
}

fn pair_carries(analysis: &Analysis, source: &str, target: &str, label: LabelId) -> bool {
    pair_labels(analysis, source, target)
        .iter()
        .any(|found| found.id == label)
}

/// The names of the shape entities that carry `label`, sorted.
fn shape_entities_with(analysis: &Analysis, label: LabelId) -> Vec<String> {
    analysis
        .targets()
        .filter(|(_, node)| node.labels.iter().any(|found| found.id == label))
        .map(|(ix, _)| analysis.projection().node(ix).id.clone())
        .filter(|id| !is_island_entity(id))
        .collect()
}

/// The `(source, target)` pairs that carry `label`, as ids, in the order of the pairs.
fn pairs_with(analysis: &Analysis, label: LabelId) -> Vec<(String, String)> {
    analysis
        .labelled_pairs()
        .filter(|(_, labels)| labels.iter().any(|found| found.id == label))
        .map(|(ix, _)| {
            let pair = analysis.projection().pair(ix);
            (
                analysis.projection().node(pair.source).id.clone(),
                analysis.projection().node(pair.target).id.clone(),
            )
        })
        .collect()
}

/// The whole list a sample stands for. The lists of the fixtures are shorter than a sample
/// holds: the sample must say so, and is then every id.
fn whole(sample: &Sample) -> &[String] {
    assert!(sample.is_complete(), "{sample:?}");
    &sample.sample
}

/// A list of ids as the evidence holds it when nothing is left out.
fn sample(ids: Vec<String>) -> Sample {
    let sample = Sample::of(ids.clone());
    assert_eq!(sample.sample, ids, "the list fits in a sample");
    sample
}

/// Every member of the cycle an evidence names: the cycle of the analysis whose group id,
/// derived from its smallest member, is `group`.
fn cycle_members(analysis: &Analysis, group: &str) -> Vec<String> {
    let projection = analysis.projection();
    let mut found = analysis.structure().cycles().iter().filter(|cycle| {
        Group::id_of(GroupKind::Cycle, &projection.node(cycle.members[0]).id) == group
    });
    let cycle = found
        .next()
        .unwrap_or_else(|| panic!("{group} is a cycle of the analysis"));
    assert!(found.next().is_none(), "{group} names one cycle");
    cycle
        .members
        .iter()
        .map(|&member| projection.node(member).id.clone())
        .collect()
}

/// A label as `expected.json` records it: the identifier and the evidence its rule needs.
/// A betweenness is given apart: the file holds it as an exact fraction. The ids the file
/// records are read where the evidence says they are: in its samples, which must be whole,
/// and for a cycle in the group it names.
fn recorded(analysis: &Analysis, label: &Label) -> (Value, Option<f64>) {
    let id = label.id.id();
    match &label.evidence {
        Evidence::Rank {
            value,
            floor,
            rank,
            population,
            ids,
            ..
        } => (
            json!({"id": id, "value": value, "floor": floor, "rank": rank,
                   "population": population, "ids": whole(ids)}),
            None,
        ),
        Evidence::Transit {
            before_normalization,
            floor,
            rank,
            population,
            ..
        } => (
            json!({"id": id, "floor": floor, "rank": rank, "population": population}),
            Some(*before_normalization),
        ),
        Evidence::Separation {
            separated,
            pieces,
            floor,
            edge_ids,
            ..
        } => {
            let mut value = json!({"id": id, "separated": separated, "pieces": pieces,
                                   "floor": floor});
            if !edge_ids.is_empty() {
                value["edgeIds"] = json!(edge_ids);
            }
            (value, None)
        }
        Evidence::Cycle { group, size, .. } => {
            let ids = cycle_members(analysis, group);
            assert_eq!(*size, ids.len() as u64, "{group}");
            (json!({"id": id, "ids": ids}), None)
        }
        Evidence::Sharing {
            systems,
            owners,
            ids,
        } => (
            json!({"id": id, "systems": whole(systems), "owners": whole(owners),
                   "ids": whole(ids)}),
            None,
        ),
        Evidence::BlastRadius {
            value,
            floor,
            systems,
            owners,
            through_multi_provider_api,
            ..
        } => (
            json!({"id": id, "value": value, "floor": floor, "systems": whole(systems),
                   "owners": whole(owners),
                   "throughMultiProviderApi": whole(through_multi_provider_api)}),
            None,
        ),
    }
}

/// Holds the labels of one node or pair to those `expected.json` records for it.
fn assert_recorded(analysis: &Analysis, found: &[Label], expected: &Value, context: &str) {
    let expected = expected.as_array().expect("`labels` is a list");
    assert_eq!(
        found.iter().map(|label| label.id.id()).collect::<Vec<_>>(),
        expected
            .iter()
            .map(|label| label["id"].as_str().expect("an id"))
            .collect::<Vec<_>>(),
        "{context}"
    );
    for (label, expected) in found.iter().zip(expected) {
        let (recorded, betweenness) = recorded(analysis, label);
        let mut expected = expected.clone();
        if let Some(betweenness) = betweenness {
            let fraction = expected
                .as_object_mut()
                .and_then(|label| label.remove("value"))
                .unwrap_or_else(|| panic!("{context}: a transit point records its value"));
            let exact =
                fraction["num"].as_f64().expect("num") / fraction["den"].as_f64().expect("den");
            assert!(
                (betweenness - exact).abs() <= TOLERANCE * exact.abs(),
                "{context}: {betweenness} is not {exact}"
            );
        }
        assert_eq!(recorded, expected, "{context}");
        assert_eq!(label.display_text, label.id.display_text(), "{context}");
        assert!(!label.rule.is_empty(), "{context}");
    }
}

/// Every fixture carries exactly the labels of its `expected.json`: each recorded label with
/// its evidence, on nodes and on edges, and no other.
#[test]
fn every_fixture_carries_exactly_the_labels_of_its_expected_json() {
    for name in SHAPE_FIXTURES {
        let analysis = fixture(name);
        let expected = expected(name);
        let expected = &expected["analysis"];
        let projection = analysis.projection();

        let thresholds = analysis.config().thresholds;
        assert_eq!(
            json!({
                "excludedTypes": analysis.config().excluded_types,
                "topPercent": thresholds.top_percent,
                "fanInFloor": thresholds.fan_in_floor,
                "fanOutFloor": thresholds.fan_out_floor,
                "transitFloor": thresholds.transit_floor,
                "potentialSpofFloor": thresholds.potential_spof_floor,
                "separatedFloor": thresholds.separated_floor,
            }),
            expected["thresholds"],
            "{name}"
        );
        let populations = analysis.populations();
        assert_eq!(
            json!({
                "nodes": {"size": populations.nodes, "topRank": thresholds.top_rank(populations.nodes)},
                "edges": {"size": populations.edges, "topRank": thresholds.top_rank(populations.edges)},
            }),
            expected["rankPopulations"],
            "{name}"
        );

        let nodes = expected["nodes"].as_object().expect("`nodes` is a map");
        assert_eq!(
            analysis
                .targets()
                .map(|(ix, _)| projection.node(ix).id.as_str())
                .collect::<Vec<_>>(),
            nodes.keys().map(String::as_str).collect::<Vec<_>>(),
            "{name}: the targets are the unmasked nodes"
        );
        for (ix, node) in analysis.targets() {
            let id = &projection.node(ix).id;
            let recorded = &nodes[id];
            let context = format!("{name}: {id}");
            assert_recorded(&analysis, &node.labels, &recorded["labels"], &context);
            assert_eq!(
                json!(node.fan_in_rank),
                recorded["fanIn"]["rank"],
                "{context}"
            );
            assert_eq!(
                json!(node.fan_out_rank),
                recorded["fanOut"]["rank"],
                "{context}"
            );
            assert_eq!(
                json!(node.betweenness.rank),
                recorded["betweenness"]["rank"],
                "{context}"
            );
            assert_eq!(
                json!(node.blast_radius),
                recorded["blastRadius"]["count"],
                "{context}"
            );
            assert_eq!(
                json!(node.exposure),
                recorded["exposure"]["count"],
                "{context}"
            );
        }
        for masked in expected["masked"].as_array().expect("`masked` is a list") {
            let id = masked.as_str().expect("an id");
            assert!(analysis.node_by_id(id).is_none(), "{name}: {id} is masked");
        }

        let pairs = expected["dSimple"].as_array().expect("`dSimple` is a list");
        assert_eq!(pairs.len(), projection.pairs().len(), "{name}");
        for recorded in pairs {
            let source = recorded["source"].as_str().expect("a source");
            let target = recorded["target"].as_str().expect("a target");
            let ix = projection
                .pair_between(
                    projection.index_of(source).expect("a node"),
                    projection.index_of(target).expect("a node"),
                )
                .unwrap_or_else(|| panic!("{name}: {source} → {target} is an edge of D-simple"));
            assert_recorded(
                &analysis,
                analysis.pair_labels(ix),
                &recorded["labels"],
                &format!("{name}: {source} → {target}"),
            );
        }
    }
}

mod dependency_projection_d {
    use super::*;

    /// Scenario: Ownership and containment create no path. The labels: with and without
    /// the containment and ownership edges of the snapshot, every label is the same.
    #[test]
    fn ownership_and_containment_create_no_path() {
        for name in SHAPE_FIXTURES {
            let with_edges = content(name);
            let mut without = with_edges.clone();
            without.edges.retain(|edge| {
                !matches!(edge.class, EdgeClass::Ownership | EdgeClass::Containment)
            });
            assert!(without.edges.len() < with_edges.edges.len(), "{name}");
            let config = AnalysisConfig::default();
            let with_edges = Analysis::compute(&with_edges, &config).expect("a projection");
            let without = Analysis::compute(&without, &config).expect("a projection");
            assert_eq!(
                with_edges.targets().collect::<Vec<_>>(),
                without.targets().collect::<Vec<_>>(),
                "{name}"
            );
            assert_eq!(
                with_edges.labelled_pairs().collect::<Vec<_>>(),
                without.labelled_pairs().collect::<Vec<_>>(),
                "{name}"
            );
        }
    }
}

mod excluded_type_mask {
    use super::*;

    /// Scenario: Chain through a library is kept. The labels: `lib` appears in no target
    /// list and no label.
    #[test]
    fn chain_through_a_library_is_kept() {
        let analysis = fixture("library-pass-through");
        for masked in ["lib", "lib2", "extra-lib"] {
            assert!(
                analysis.node_by_id(&component(masked)).is_none(),
                "{masked}"
            );
        }
        assert_eq!(analysis.projection().masked_count(), 3);
        assert_eq!(node(&analysis, "db").blast_radius, 2);
        assert_eq!(node(&analysis, "svc").exposure, 1);
        let masked = [component("lib"), component("lib2"), component("extra-lib")];
        for (ix, labels) in analysis.labelled_pairs() {
            let pair = analysis.projection().pair(ix);
            for end in [pair.source, pair.target] {
                assert!(!masked.contains(&analysis.projection().node(end).id));
            }
            assert!(!labels.is_empty());
        }
    }

    /// Scenario: Excluded list is configurable. The labels: with an empty list `lib` is a
    /// target.
    #[test]
    fn excluded_list_is_configurable() {
        let analysis = analyse(
            "library-pass-through",
            &AnalysisConfig::excluding(Vec::<String>::new()),
        );
        assert_eq!(analysis.projection().masked_count(), 0);
        assert!(analysis.node_by_id(&component("lib")).is_some());
        assert_eq!(node(&analysis, "db").blast_radius, 3);
    }
}

mod label_evidence_and_thresholds {
    use super::*;

    /// Scenario: Evidence on a labelled target.
    #[test]
    fn evidence_on_a_labelled_target() {
        let analysis = fixture("star");
        let label = node(&analysis, "h")
            .labels
            .iter()
            .find(|label| label.id == LabelId::FanInHub)
            .expect("h carries fan-in-hub");
        assert!(label.rule.contains("top p percent"));
        assert!(label.rule.contains("fan-in floor"));
        assert_eq!(
            label.evidence,
            Evidence::Rank {
                metric: "direct fan-in".to_owned(),
                value: 5,
                floor: 5,
                top_percent: 5,
                top_rank: 1,
                rank: 1,
                population: 10,
                ids: sample(components(&["s1", "s2", "s3", "s4", "s5"])),
            }
        );
    }

    /// Scenario: Thresholds are configuration. That the output states the floor is held on
    /// the binary.
    #[test]
    fn thresholds_are_configuration() {
        let analysis = with("star", |thresholds| thresholds.fan_in_floor = 6);
        assert!(!carries(&analysis, "h", LabelId::FanInHub));
        assert_eq!(analysis.config().thresholds.fan_in_floor, 6);
        assert!(carries(&fixture("star"), "h", LabelId::FanInHub));
    }

    /// Scenario: Tied values share a rank.
    #[test]
    fn tied_values_share_a_rank() {
        let analysis = fixture("diamond");
        let (b, c) = (node(&analysis, "b"), node(&analysis, "c"));
        assert_eq!(b.betweenness.value.to_bits(), c.betweenness.value.to_bits());
        assert_eq!(b.betweenness.rank, 1);
        assert_eq!(c.betweenness.rank, 1);
        // The next rank is 1 plus the number of nodes with a strictly greater value.
        assert_eq!(node(&analysis, "a").betweenness.rank, 3);
        assert_eq!(b.fan_in_rank, c.fan_in_rank);
    }
}

mod hub_labels {
    use super::*;

    /// Scenario: Star hub is a fan-in hub.
    #[test]
    fn star_hub_is_a_fan_in_hub() {
        let analysis = fixture("star");
        // No other fixture entity has a fan-in above 4.
        for (ix, other) in analysis.targets() {
            if analysis.projection().node(ix).id != resource("h") {
                assert!(other.fan_in.direct.len() <= 4);
            }
        }
        match evidence(&analysis, "h", LabelId::FanInHub) {
            Evidence::Rank { value, rank, .. } => {
                assert_eq!((*value, *rank), (5, 1));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            shape_entities_with(&analysis, LabelId::FanInHub),
            [resource("h")]
        );
    }

    /// Scenario: Fan-out hub at the default floor.
    #[test]
    fn fan_out_hub_at_the_default_floor() {
        let analysis = fixture("fan-out");
        assert_eq!(analysis.config().thresholds.fan_out_floor, 5);
        // No other fixture entity has a fan-out above 2.
        for (ix, other) in analysis.targets() {
            if analysis.projection().node(ix).id != component("g") {
                assert!(other.fan_out.direct.len() <= 2);
            }
        }
        match evidence(&analysis, "g", LabelId::FanOutHub) {
            Evidence::Rank {
                value,
                rank,
                floor,
                ids,
                ..
            } => {
                assert_eq!((*value, *rank, *floor), (5, 1, 5));
                assert_eq!(*ids, sample(components(&["d1", "d2", "d3", "d4", "d5"])));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            shape_entities_with(&analysis, LabelId::FanOutHub),
            [component("g")]
        );
        assert_eq!(labels(&analysis, "g"), [LabelId::FanOutHub]);
        // High connectivity alone: nothing requires g, so it is no fan-in hub and no
        // Potential SPOF, and nobody else is a hub of either kind.
        assert!(analysis.targets().all(|(_, node)| {
            node.labels
                .iter()
                .all(|label| label.id != LabelId::FanInHub)
        }));
    }

    /// Scenario: Rank 1 below the floor is not a hub.
    #[test]
    fn rank_1_below_the_floor_is_not_a_hub() {
        let analysis = fixture("shared-database");
        let (db, w) = (node(&analysis, "db"), node(&analysis, "w"));
        assert_eq!((db.fan_in.direct.len(), db.fan_in_rank), (4, 1));
        assert_eq!((w.fan_out.direct.len(), w.fan_out_rank), (4, 1));
        assert!(!carries(&analysis, "db", LabelId::FanInHub));
        assert!(!carries(&analysis, "w", LabelId::FanOutHub));
    }

    /// Scenario: Fan-out hub at a lower floor.
    #[test]
    fn fan_out_hub_at_a_lower_floor() {
        let analysis = with("shared-database", |thresholds| thresholds.fan_out_floor = 4);
        match evidence(&analysis, "w", LabelId::FanOutHub) {
            Evidence::Rank {
                value,
                rank,
                floor,
                ids,
                ..
            } => {
                assert_eq!((*value, *rank, *floor), (4, 1, 4));
                assert_eq!(*ids, sample(components(&["o1", "o2", "p1", "s1"])));
            }
            other => panic!("{other:?}"),
        }
        assert!(!carries(&analysis, "o1", LabelId::FanOutHub));
    }
}

mod transit_point_label {
    use super::*;

    /// Scenario: Bridge ends and bridge edge.
    #[test]
    fn bridge_ends_and_bridge_edge() {
        let analysis = fixture("bridge");
        for end in ["l1", "r1"] {
            assert_eq!(node(&analysis, end).betweenness.rank, 1, "{end}");
            match evidence(&analysis, end, LabelId::TransitPoint) {
                Evidence::Transit {
                    before_normalization,
                    rank,
                    population,
                    floor,
                    ..
                } => {
                    assert!((before_normalization - 30.0).abs() <= TOLERANCE);
                    assert_eq!((*rank, *population, *floor), (1, 16, 5));
                }
                other => panic!("{other:?}"),
            }
        }
        let edge = pair_ix(&analysis, "l1", "r1");
        assert_eq!(
            analysis.betweenness().pair(edge).expect("a pair").rank,
            Some(1)
        );
        assert!(pair_carries(&analysis, "l1", "r1", LabelId::TransitPoint));
        // The wording says transit of declared dependency chains, not impact.
        let rule = LabelId::TransitPoint.rule();
        assert!(rule.contains("Transit of declared dependency chains"));
        assert!(!rule.to_lowercase().contains("impact"));
    }

    /// Scenario: Zero betweenness is never a transit point.
    #[test]
    fn zero_betweenness_is_never_a_transit_point() {
        let analysis = with("star", |thresholds| thresholds.top_percent = 100);
        for name in ["h", "s1", "s2", "s3", "s4", "s5"] {
            assert_eq!(node(&analysis, name).betweenness.value, 0.0, "{name}");
        }
        assert!(shape_entities_with(&analysis, LabelId::TransitPoint).is_empty());
        assert!(
            pairs_with(&analysis, LabelId::TransitPoint)
                .iter()
                .all(|(source, target)| is_island_entity(source) && is_island_entity(target))
        );
    }
}

mod cluster_coupling_label {
    use super::*;

    /// Scenario: Bridge fixture is labelled.
    #[test]
    fn bridge_fixture_is_labelled() {
        let analysis = with("bridge", |thresholds| thresholds.separated_floor = 5);
        assert_eq!(
            shape_entities_with(&analysis, LabelId::ClusterCoupling),
            components(&["l1", "r1"])
        );
        assert_eq!(
            pairs_with(&analysis, LabelId::ClusterCoupling),
            [(component("l1"), component("r1"))]
        );
        for end in ["l1", "r1"] {
            assert_eq!(
                *evidence(&analysis, end, LabelId::ClusterCoupling),
                Evidence::Separation {
                    separated: 5,
                    pieces: vec![5, 6],
                    floor: 5,
                    island: "island:component:default/l1".to_owned(),
                    island_size: 12,
                    edge_ids: Vec::new(),
                }
            );
        }
        let label = pair_labels(&analysis, "l1", "r1")
            .iter()
            .find(|label| label.id == LabelId::ClusterCoupling)
            .expect("the edge carries cluster-coupling");
        assert_eq!(
            label.evidence,
            Evidence::Separation {
                separated: 6,
                pieces: vec![6, 6],
                floor: 5,
                island: "island:component:default/l1".to_owned(),
                island_size: 12,
                edge_ids: vec!["component:default/l1 technical component:default/r1".to_owned()],
            }
        );
        // Connectivity of the declared graph: never worded as a Potential SPOF or as impact.
        let rule = LabelId::ClusterCoupling.rule().to_lowercase();
        for word in ["spof", "impact", "blast radius"] {
            assert!(!rule.contains(word), "{word}");
        }
        // Spec "Islands", masked nodes marked: an evidence names the island by its id and
        // its size, without its members. The rule says what the sizes count.
        assert!(
            rule.contains("nodes of an excluded type included"),
            "{rule}"
        );
    }

    /// Scenario: Leaf neighbors do not make a coupling.
    #[test]
    fn leaf_neighbors_do_not_make_a_coupling() {
        for (name, points) in [("star", vec!["h"]), ("linear-chain", vec!["b", "c"])] {
            let analysis = with(name, |thresholds| thresholds.separated_floor = 5);
            assert!(
                shape_entities_with(&analysis, LabelId::ClusterCoupling).is_empty(),
                "{name}"
            );
            assert!(
                pairs_with(&analysis, LabelId::ClusterCoupling).is_empty(),
                "{name}"
            );
            let reported: Vec<&str> = analysis
                .structure()
                .articulation_points()
                .iter()
                .map(|point| analysis.projection().node(point.node).id.as_str())
                .filter(|id| !is_island_entity(id))
                .collect();
            let expected: Vec<String> = points.iter().map(|point| id(point)).collect();
            assert_eq!(reported, expected, "{name}");
        }
    }
}

mod edge_labels_and_edge_rank_population {
    use super::*;

    /// Scenario: Edge through a library is never labelled.
    #[test]
    fn edge_through_a_library_is_never_labelled() {
        let analysis = with("library-pass-through", |thresholds| {
            thresholds.top_percent = 100;
            thresholds.transit_floor = 1;
        });
        for (source, target) in [
            ("svc", "lib"),
            ("lib", "db"),
            ("app", "lib2"),
            ("lib2", "cache"),
            ("mixed-api", "lib"),
        ] {
            assert!(
                pair_labels(&analysis, source, target).is_empty(),
                "{source} → {target}"
            );
        }
        assert!(pair_carries(
            &analysis,
            "app",
            "cache",
            LabelId::TransitPoint
        ));

        let population: Vec<(String, String)> = (0..analysis.projection().pairs().len())
            .map(PairIx)
            .filter(|&ix| {
                analysis
                    .betweenness()
                    .pair(ix)
                    .is_some_and(|score| score.rank.is_some())
            })
            .map(|ix| {
                let pair = analysis.projection().pair(ix);
                (
                    analysis.projection().node(pair.source).id.clone(),
                    analysis.projection().node(pair.target).id.clone(),
                )
            })
            .collect();
        assert_eq!(analysis.populations().edges, 4);
        assert_eq!(
            population,
            [
                (api("extra-api"), component("extra-p1")),
                (api("extra-api"), component("extra-p2")),
                (api("mixed-api"), component("svc")),
                (component("app"), component("cache")),
            ]
        );
        // An edge carries no label other than `transit-point` and `cluster-coupling`.
        for (_, labels) in analysis.labelled_pairs() {
            for label in labels {
                assert!(matches!(
                    label.id,
                    LabelId::TransitPoint | LabelId::ClusterCoupling
                ));
            }
        }
    }

    /// Scenario: Population on the bridge fixture.
    #[test]
    fn population_on_the_bridge_fixture() {
        let analysis = fixture("bridge");
        assert_eq!(analysis.populations().edges, 15);
        match &pair_labels(&analysis, "l1", "r1")
            .iter()
            .find(|label| label.id == LabelId::TransitPoint)
            .expect("the edge carries transit-point")
            .evidence
        {
            Evidence::Transit {
                rank,
                population,
                edge_ids,
                ..
            } => {
                assert_eq!((*rank, *population), (1, 15));
                assert_eq!(
                    *edge_ids,
                    ["component:default/l1 technical component:default/r1"]
                );
            }
            other => panic!("{other:?}"),
        }
    }
}

mod potential_spof_label {
    use super::*;

    /// Scenario: Shared database is a potential SPOF.
    #[test]
    fn shared_database_is_a_potential_spof() {
        let analysis = fixture("shared-database");
        assert_eq!(
            *evidence(&analysis, "db", LabelId::PotentialSpof),
            Evidence::BlastRadius {
                value: 5,
                qualifier: "upper bound over declared dependencies".to_owned(),
                floor: 5,
                systems: sample(
                    ["orders", "payments", "shipping", "storefront"]
                        .map(|system| format!("system:default/{system}"))
                        .to_vec()
                ),
                owners: sample(
                    ["team-orders", "team-payments", "team-shipping", "team-web"]
                        .map(|owner| format!("group:default/{owner}"))
                        .to_vec()
                ),
                through_multi_provider_api: sample(Vec::new()),
            }
        );
        assert_eq!(LabelId::PotentialSpof.display_text(), "Potential SPOF");
        assert_eq!(
            shape_entities_with(&analysis, LabelId::PotentialSpof),
            [resource("db")]
        );
    }

    /// Scenario: Hub inside one system and team is not a potential SPOF.
    #[test]
    fn hub_inside_one_system_and_team_is_not_a_potential_spof() {
        let analysis = fixture("star");
        let h = node(&analysis, "h");
        assert_eq!(h.blast_radius, 5);
        assert_eq!((h.transitive.systems, h.transitive.owners), (1, 1));
        assert_eq!(labels(&analysis, "h"), [LabelId::FanInHub]);
    }

    /// Scenario: Below the floor.
    #[test]
    fn below_the_floor() {
        let analysis = with("shared-database", |thresholds| {
            thresholds.potential_spof_floor = 6;
        });
        assert!(!carries(&analysis, "db", LabelId::PotentialSpof));
        assert!(carries(&analysis, "db", LabelId::SharedResource));
    }
}

mod cross_boundary_sharing_and_shared_labels {
    use super::*;

    /// Scenario: Shared database is a shared resource.
    #[test]
    fn shared_database_is_a_shared_resource() {
        let analysis = fixture("shared-database");
        assert_eq!(
            *evidence(&analysis, "db", LabelId::SharedResource),
            Evidence::Sharing {
                systems: sample(
                    ["orders", "payments", "shipping"]
                        .map(|system| format!("system:default/{system}"))
                        .to_vec()
                ),
                owners: sample(
                    ["team-orders", "team-payments", "team-shipping"]
                        .map(|owner| format!("group:default/{owner}"))
                        .to_vec()
                ),
                ids: sample(components(&["o1", "o2", "p1", "s1"])),
            }
        );
    }

    /// Scenario: Resource used inside one system is not shared.
    #[test]
    fn resource_used_inside_one_system_is_not_shared() {
        let analysis = fixture("star");
        let h = node(&analysis, "h");
        assert_eq!((h.direct.systems, h.direct.owners), (1, 1));
        assert!(!carries(&analysis, "h", LabelId::SharedResource));
    }

    /// Scenario: API consumed from two systems.
    #[test]
    fn api_consumed_from_two_systems() {
        let analysis = fixture("self-consumption");
        assert_eq!(
            *evidence(&analysis, "own-api", LabelId::SharedApi),
            Evidence::Sharing {
                systems: sample(vec![
                    "system:default/alpha".to_owned(),
                    "system:default/beta".to_owned()
                ]),
                owners: sample(vec![
                    "group:default/team-alpha".to_owned(),
                    "group:default/team-beta".to_owned()
                ]),
                ids: sample(components(&["c1", "c2"])),
            }
        );
    }

    /// Scenario: API with one consumer is not shared.
    #[test]
    fn api_with_one_consumer_is_not_shared() {
        let analysis = fixture("self-consumption");
        assert!(!carries(&analysis, "pair-api", LabelId::SharedApi));
        // A shared label is the one of the kind: no Component and no Resource is a shared API.
        assert_eq!(
            shape_entities_with(&analysis, LabelId::SharedApi),
            [api("own-api")]
        );
    }
}

mod cycles_and_the_cycle_member_label {
    use super::*;

    /// Scenario: Three-node cycle.
    #[test]
    fn three_node_cycle() {
        let analysis = fixture("cycle");
        let members = components(&["x", "y", "z"]);
        for member in ["x", "y", "z"] {
            assert_eq!(
                *evidence(&analysis, member, LabelId::CycleMember),
                Evidence::Cycle {
                    group: "cycle:component:default/x".to_owned(),
                    size: 3,
                    excluded_type_members: 0,
                    through_multi_provider_api: false,
                },
                "{member}"
            );
            assert_eq!(
                cycle_members(&analysis, "cycle:component:default/x"),
                members,
                "{member}"
            );
        }
        for outside in ["in", "out"] {
            assert!(
                !carries(&analysis, outside, LabelId::CycleMember),
                "{outside}"
            );
        }
        assert_eq!(analysis.tally(LabelId::CycleMember).nodes, 3);
    }

    /// Scenario: Acyclic shapes report no cycle.
    #[test]
    fn acyclic_shapes_report_no_cycle() {
        for name in ["linear-chain", "diamond", "multi-path", "star"] {
            let analysis = fixture(name);
            assert!(
                shape_entities_with(&analysis, LabelId::CycleMember).is_empty(),
                "{name}"
            );
        }
    }

    /// Scenario: Multi-provider self-consumption is not a cycle.
    #[test]
    fn multi_provider_self_consumption_is_not_a_cycle() {
        let analysis = fixture("self-consumption");
        for name in ["p1", "pair-api"] {
            assert!(!carries(&analysis, name, LabelId::CycleMember), "{name}");
        }
    }

    /// Scenario: Sole-provider self-consumption is not a cycle.
    #[test]
    fn sole_provider_self_consumption_is_not_a_cycle() {
        let analysis = fixture("self-consumption");
        for name in ["svc", "own-api", "dep-svc", "dep-api"] {
            assert!(!carries(&analysis, name, LabelId::CycleMember), "{name}");
        }
        assert_eq!(analysis.tally(LabelId::CycleMember).nodes, 0);
    }
}
