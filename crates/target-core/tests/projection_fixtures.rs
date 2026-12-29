//! The projection scenarios of spec `graph-analytics` (requirements "Dependency projection
//! D", "Coupling projection U", "Excluded-type mask" and "API consumer set"), on the fixture
//! entity files and on the `analysis` key of their `expected.json`. One test per scenario,
//! named after it.
//!
//! Only what a scenario says about the projections is checked here. What it says about a
//! metric (a blast radius, an exposure, a bridge, an articulation point) is checked with the
//! bead that computes the metric.

mod common;

use std::collections::BTreeSet;

use serde_json::Value;
use target_core::config::AnalysisConfig;
use target_core::model::{Content, EdgeClass};
use target_core::projection::{DropReason, NodeIx, Projection};

use common::{SHAPE_FIXTURES, content, expected};

fn build(content: &Content, config: &AnalysisConfig) -> Projection {
    Projection::build(content, config).unwrap_or_else(|error| panic!("{error}"))
}

/// The projection of a fixture under the default configuration.
fn projection(fixture: &str) -> Projection {
    build(&content(fixture), &AnalysisConfig::default())
}

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

fn api(name: &str) -> String {
    format!("api:default/{name}")
}

fn resource(name: &str) -> String {
    format!("resource:default/{name}")
}

fn ix(projection: &Projection, id: &str) -> NodeIx {
    projection
        .index_of(id)
        .unwrap_or_else(|| panic!("{id} is a node of the projection"))
}

fn id(projection: &Projection, ix: NodeIx) -> &str {
    &projection.node(ix).id
}

fn d_edge_ids(projection: &Projection) -> Vec<&str> {
    projection
        .edges()
        .iter()
        .map(|edge| edge.id.as_str())
        .collect()
}

/// The classes of the D edges from `source` to `target`.
fn classes(projection: &Projection, source: &str, target: &str) -> Vec<EdgeClass> {
    let (source, target) = (ix(projection, source), ix(projection, target));
    projection
        .pair_between(source, target)
        .map(|pair| {
            projection
                .pair(pair)
                .edges
                .iter()
                .map(|&edge| projection.edge(edge).class)
                .collect()
        })
        .unwrap_or_default()
}

fn holds(projection: &Projection, source: &str, target: &str) -> bool {
    !classes(projection, source, target).is_empty()
}

fn consumers(projection: &Projection, api: &str) -> Vec<String> {
    projection
        .consumers(ix(projection, api))
        .into_iter()
        .map(|consumer| id(projection, consumer).to_owned())
        .collect()
}

fn masked(projection: &Projection) -> Vec<&str> {
    projection.masked().map(|ix| id(projection, ix)).collect()
}

/// The pairs of U, as the ids of their two ends in order.
fn links(projection: &Projection) -> Vec<(&str, &str)> {
    projection
        .links()
        .iter()
        .map(|link| (id(projection, link.a), id(projection, link.b)))
        .collect()
}

/// The nodes U joins to `start`, itself included.
fn island_of(projection: &Projection, start: NodeIx) -> BTreeSet<NodeIx> {
    let mut seen = BTreeSet::from([start]);
    let mut queue = vec![start];
    while let Some(node) = queue.pop() {
        for &next in projection.neighbours(node) {
            if seen.insert(next) {
                queue.push(next);
            }
        }
    }
    seen
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("an array: {value}"))
        .iter()
        .map(|item| item.as_str().unwrap_or_else(|| panic!("a string: {item}")))
        .collect()
}

fn without_attribute_edges(content: &Content) -> Content {
    let mut stripped = content.clone();
    stripped
        .edges
        .retain(|edge| !matches!(edge.class, EdgeClass::Containment | EdgeClass::Ownership));
    stripped
}

// ---------------------------------------------------------------------------------------
// Every shape fixture against its hand-computed expectations
// ---------------------------------------------------------------------------------------

#[test]
fn projections_are_the_ones_expected_json_records() {
    for fixture in SHAPE_FIXTURES {
        let expected = expected(fixture);
        let analysis = &expected["analysis"];
        let projection = projection(fixture);

        assert_eq!(
            projection.unmasked_count() as u64,
            analysis["n"].as_u64().expect("n"),
            "{fixture}: n"
        );
        assert_eq!(
            masked(&projection),
            strings(&analysis["masked"]),
            "{fixture}: masked"
        );
        assert_eq!(
            projection
                .excluded_types()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            strings(&analysis["thresholds"]["excludedTypes"]),
            "{fixture}: excluded types"
        );
        assert_eq!(
            d_edge_ids(&projection),
            strings(&analysis["d"]["edges"]),
            "{fixture}: the edges of D"
        );
        assert_eq!(
            projection
                .dropped_for(DropReason::SoleProviderSelfConsumption)
                .collect::<Vec<_>>(),
            strings(&analysis["d"]["leftOut"]),
            "{fixture}: the edges left out of D"
        );

        let recorded: Vec<(&str, &str, Vec<&str>)> = analysis["dSimple"]
            .as_array()
            .expect("dSimple")
            .iter()
            .map(|pair| {
                (
                    pair["source"].as_str().expect("source"),
                    pair["target"].as_str().expect("target"),
                    strings(&pair["edgeIds"]),
                )
            })
            .collect();
        let built: Vec<(&str, &str, Vec<&str>)> = projection
            .pairs()
            .iter()
            .enumerate()
            .map(|(position, pair)| {
                (
                    id(&projection, pair.source),
                    id(&projection, pair.target),
                    projection
                        .edge_ids(target_core::projection::PairIx(position))
                        .collect(),
                )
            })
            .collect();
        assert_eq!(built, recorded, "{fixture}: D-simple");

        // U: the recorded D-simple pairs, direction dropped, each once.
        let undirected: BTreeSet<(&str, &str)> = recorded
            .iter()
            .map(|&(source, target, _)| (source.min(target), source.max(target)))
            .collect();
        assert_eq!(
            links(&projection),
            undirected.into_iter().collect::<Vec<_>>(),
            "{fixture}: U"
        );

        // The nodes: every recorded one, and the masked ones.
        let recorded_nodes = analysis["nodes"].as_object().expect("nodes");
        let unmasked: Vec<&str> = projection
            .nodes()
            .iter()
            .filter(|node| !node.masked)
            .map(|node| node.id.as_str())
            .collect();
        assert_eq!(
            unmasked,
            recorded_nodes
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            "{fixture}: the unmasked nodes"
        );
        for (node, record) in recorded_nodes {
            if let Some(recorded) = record.get("consumers") {
                assert_eq!(
                    consumers(&projection, node),
                    strings(&recorded["ids"]),
                    "{fixture}: the consumers of {node}"
                );
            } else {
                assert!(
                    projection.consumers(ix(&projection, node)).is_empty(),
                    "{fixture}: {node} is not an API and has no consumer"
                );
            }
        }
    }
}

#[test]
fn the_island_adds_what_the_conventions_say() {
    for fixture in SHAPE_FIXTURES {
        let projection = projection(fixture);
        for name in ["extra-svc", "extra-p1", "extra-p2"] {
            assert!(
                !projection.is_masked(ix(&projection, &component(name))),
                "{fixture}"
            );
        }
        assert!(
            !projection.is_masked(ix(&projection, &api("extra-api"))),
            "{fixture}"
        );
        assert!(
            projection.is_masked(ix(&projection, &component("extra-lib"))),
            "{fixture}"
        );
        assert!(
            holds(&projection, &api("extra-api"), &component("extra-p1")),
            "{fixture}"
        );
        assert!(
            holds(&projection, &api("extra-api"), &component("extra-p2")),
            "{fixture}"
        );
        // No Group, System or Domain is a node, and the dangling target is not one either.
        assert!(
            projection.nodes().iter().all(|node| {
                ["api:", "component:", "resource:"]
                    .iter()
                    .any(|kind| node.id.starts_with(kind))
            }),
            "{fixture}"
        );
        assert_eq!(
            projection.index_of("component:default/extra-missing"),
            None,
            "{fixture}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Dependency projection D
// ---------------------------------------------------------------------------------------

#[test]
fn ownership_and_containment_create_no_path() {
    for fixture in SHAPE_FIXTURES
        .into_iter()
        .chain(["relation-edge-cases", "api-definitions"])
    {
        let content = content(fixture);
        let attribute_edges = content
            .edges
            .iter()
            .filter(|edge| matches!(edge.class, EdgeClass::Containment | EdgeClass::Ownership))
            .count();
        assert!(
            attribute_edges > 0,
            "{fixture} declares ownership or containment"
        );

        let config = AnalysisConfig::default();
        let with = build(&content, &config);
        let without = build(&without_attribute_edges(&content), &config);
        assert_eq!(with.nodes(), without.nodes(), "{fixture}: nodes");
        assert_eq!(with.edges(), without.edges(), "{fixture}: D");
        assert_eq!(with.pairs(), without.pairs(), "{fixture}: D-simple");
        assert_eq!(with.links(), without.links(), "{fixture}: U");

        // Every attribute edge is listed as left out, as what it is.
        assert_eq!(
            with.dropped_for(DropReason::Containment).count()
                + with.dropped_for(DropReason::Ownership).count(),
            attribute_edges,
            "{fixture}"
        );
        assert!(
            with.edges().iter().all(|edge| !matches!(
                edge.class,
                EdgeClass::Containment | EdgeClass::Ownership | EdgeClass::Unknown
            )),
            "{fixture}"
        );

        // Two entities that share an owner or a system and that no dependency joins are
        // joined by nothing: the owner is not a node, and U keeps them apart.
        for a in &content.nodes {
            for b in &content.nodes {
                let (Some(ia), Some(ib)) = (with.index_of(&a.id), with.index_of(&b.id)) else {
                    continue;
                };
                let share = (a.owner.is_some() && a.owner == b.owner)
                    || (a.system.is_some() && a.system == b.system);
                let joined_without = island_of(&without, ia).contains(&ib);
                if share && !joined_without {
                    assert!(
                        !island_of(&with, ia).contains(&ib),
                        "{fixture}: {} and {} are joined through an owner or a system",
                        a.id,
                        b.id
                    );
                }
            }
        }
    }
}

#[test]
fn ownership_joins_two_entities_that_no_dependency_joins() {
    // The GIVEN of "Ownership and containment create no path", on one named pair: `solo`
    // and `a1` of `disconnected` have the same owner and the same system.
    let content = content("disconnected");
    let owner_of = |id: &str| {
        content
            .nodes
            .iter()
            .find(|node| node.id == id)
            .and_then(|node| node.owner.clone())
    };
    assert!(owner_of(&component("solo")).is_some());
    assert_eq!(owner_of(&component("solo")), owner_of(&component("a1")));

    let projection = projection("disconnected");
    let solo = ix(&projection, &component("solo"));
    assert_eq!(island_of(&projection, solo), BTreeSet::from([solo]));
    assert!(projection.outgoing(solo).is_empty());
    assert!(projection.incoming(solo).is_empty());
}

#[test]
fn sole_provider_consuming_its_own_api() {
    let projection = projection("self-consumption");
    let (svc, own_api) = (component("svc"), api("own-api"));
    assert_eq!(
        projection.declared_providers(ix(&projection, &own_api)),
        std::slice::from_ref(&svc)
    );
    assert_eq!(
        classes(&projection, &own_api, &svc),
        [EdgeClass::ApiProvision]
    );
    assert_eq!(
        classes(&projection, &component("c1"), &own_api),
        [EdgeClass::ApiConsumption]
    );
    assert_eq!(
        classes(&projection, &component("c2"), &own_api),
        [EdgeClass::ApiConsumption]
    );
    assert!(!holds(&projection, &svc, &own_api));
    assert!(
        projection
            .dropped_for(DropReason::SoleProviderSelfConsumption)
            .any(|edge| edge == format!("{svc} api-consumption {own_api}"))
    );
}

#[test]
fn sole_provider_requiring_its_own_api_through_depends_on() {
    let projection = projection("self-consumption");
    let (dep_svc, dep_api) = (component("dep-svc"), api("dep-api"));
    assert_eq!(
        classes(&projection, &dep_api, &dep_svc),
        [EdgeClass::ApiProvision]
    );
    assert!(!holds(&projection, &dep_svc, &dep_api));
    assert!(
        projection
            .dropped_for(DropReason::SoleProviderSelfConsumption)
            .any(|edge| edge == format!("{dep_svc} technical {dep_api}"))
    );

    // With several providers the edge is kept (ADR 0014, rule 2).
    let (p1, pair_api) = (component("p1"), api("pair-api"));
    assert_eq!(
        classes(&projection, &p1, &pair_api),
        [EdgeClass::ApiConsumption]
    );
    assert!(holds(&projection, &pair_api, &p1));
    assert!(holds(&projection, &pair_api, &component("p2")));
    assert!(projection.is_multi_provider_api(ix(&projection, &pair_api)));
}

#[test]
fn provider_set_is_read_before_the_mask() {
    let projection = projection("library-pass-through");
    let (mixed_api, svc, lib) = (api("mixed-api"), component("svc"), component("lib"));
    assert!(projection.is_masked(ix(&projection, &lib)));
    assert_eq!(
        projection.declared_providers(ix(&projection, &mixed_api)),
        [lib.clone(), svc.clone()]
    );
    assert!(projection.is_multi_provider_api(ix(&projection, &mixed_api)));
    assert_eq!(
        classes(&projection, &mixed_api, &svc),
        [EdgeClass::ApiProvision]
    );
    assert_eq!(
        classes(&projection, &mixed_api, &lib),
        [EdgeClass::ApiProvision]
    );
}

#[test]
fn parallel_classes_stay_distinct_in_d() {
    let projection = projection("relation-edge-cases");
    let (checkout, payments_api) = (component("checkout"), api("payments-api"));
    let between: Vec<&str> = projection
        .edges()
        .iter()
        .filter(|edge| {
            id(&projection, edge.source) == checkout && id(&projection, edge.target) == payments_api
        })
        .map(|edge| edge.id.as_str())
        .collect();
    assert_eq!(
        between,
        [
            format!("{checkout} api-consumption {payments_api}"),
            format!("{checkout} technical {payments_api}"),
        ]
    );
    // D-simple merges the two and keeps both as evidence.
    assert_eq!(
        classes(&projection, &checkout, &payments_api),
        [EdgeClass::ApiConsumption, EdgeClass::Technical]
    );
}

#[test]
fn self_relations_and_non_dependency_relations_stay_out_of_d() {
    // The rest of the order of operations, on `relation-edge-cases`.
    let projection = projection("relation-edge-cases");
    let looped = component("loop");
    assert_eq!(
        projection
            .dropped_for(DropReason::SelfRelation)
            .collect::<Vec<_>>(),
        [format!("{looped} technical {looped}")]
    );
    assert!(
        projection
            .edges()
            .iter()
            .all(|edge| edge.source != edge.target)
    );
    assert!(projection.links().iter().all(|link| link.a != link.b));
    // The custom relation `observes` is no dependency.
    assert!(!holds(
        &projection,
        &component("watcher"),
        &component("checkout")
    ));
    assert_eq!(
        projection.dropped_for(DropReason::UnknownRelation).count(),
        1
    );
    // `ui-kit` has the type `web-library`: the mask takes exact type names.
    assert!(!projection.is_masked(ix(&projection, &component("ui-kit"))));
    assert_eq!(projection.masked_count(), 0);
}

// ---------------------------------------------------------------------------------------
// Requirement: Coupling projection U
// ---------------------------------------------------------------------------------------

#[test]
fn parallel_edges_merge_in_u() {
    let projection = projection("relation-edge-cases");
    let (checkout, payments_api) = (component("checkout"), api("payments-api"));
    let (a, b) = (ix(&projection, &payments_api), ix(&projection, &checkout));
    let joining: Vec<_> = projection
        .links()
        .iter()
        .enumerate()
        .filter(|(_, link)| (link.a, link.b) == (a.min(b), a.max(b)))
        .collect();
    assert_eq!(joining.len(), 1);
    let (position, link) = joining[0];
    assert_eq!(link.pairs.len(), 1);
    assert_eq!(
        projection.link_edge_ids(target_core::projection::LinkIx(position)),
        [
            format!("{checkout} api-consumption {payments_api}"),
            format!("{checkout} technical {payments_api}"),
        ]
    );
    // The pair has no other connection: `payments-api` has this one neighbour.
    assert_eq!(projection.neighbours(a), [b]);
}

#[test]
fn u_drops_direction_and_keeps_every_node_of_d() {
    // Not a scenario: the definition of U, on the fixture whose D has a cycle.
    let projection = projection("cycle");
    for node in projection.node_indices() {
        let expected: BTreeSet<NodeIx> = projection
            .requirements(node)
            .chain(projection.dependents(node))
            .collect();
        assert_eq!(
            projection.neighbours(node),
            expected.into_iter().collect::<Vec<_>>()
        );
        let through: Vec<NodeIx> = projection
            .incident(node)
            .iter()
            .map(|&link| {
                let link = projection.link(link);
                if link.a == node { link.b } else { link.a }
            })
            .collect();
        assert_eq!(through, projection.neighbours(node));
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Excluded-type mask
// ---------------------------------------------------------------------------------------

#[test]
fn chain_through_a_library_is_kept() {
    let projection = projection("library-pass-through");
    let (svc, lib, db) = (component("svc"), component("lib"), resource("db"));
    // The masked node keeps its declared edges: the chain crosses it.
    assert_eq!(classes(&projection, &svc, &lib), [EdgeClass::Technical]);
    assert_eq!(classes(&projection, &lib, &db), [EdgeClass::Infrastructure]);
    assert!(holds(&projection, &api("mixed-api"), &svc));
    assert!(holds(&projection, &api("mixed-api"), &lib));
    // No synthetic edge joins the ends of the chain (ADR 0010).
    assert!(!holds(&projection, &svc, &db));
    assert!(!projection.is_masked(ix(&projection, &svc)));
    assert!(!projection.is_masked(ix(&projection, &db)));

    assert_eq!(
        projection.excluded_types().iter().collect::<Vec<_>>(),
        ["library"]
    );
    assert_eq!(projection.masked_count(), 3);
    assert_eq!(
        masked(&projection),
        [component("extra-lib"), component("lib"), component("lib2")]
    );
}

#[test]
fn excluded_list_is_configurable() {
    let content = content("library-pass-through");
    let default = build(&content, &AnalysisConfig::default());
    let none = build(&content, &AnalysisConfig::excluding(Vec::<String>::new()));

    assert!(none.excluded_types().is_empty());
    assert_eq!(none.masked_count(), 0);
    assert!(!none.is_masked(ix(&none, &component("lib"))));
    assert_eq!(none.unmasked_count(), default.unmasked_count() + 3);

    // The mask removes nothing: the same edges with and without it.
    assert_eq!(none.edges(), default.edges());
    assert_eq!(none.pairs(), default.pairs());
    assert_eq!(none.links(), default.links());

    // Another list masks other types, by exact name.
    let services = build(&content, &AnalysisConfig::excluding(["service"]));
    assert!(services.is_masked(ix(&services, &component("svc"))));
    assert!(!services.is_masked(ix(&services, &component("lib"))));
    assert_eq!(services.edges(), default.edges());
}

// ---------------------------------------------------------------------------------------
// Requirement: API consumer set
// ---------------------------------------------------------------------------------------

#[test]
fn sole_provider_is_not_its_own_consumer() {
    let projection = projection("self-consumption");
    assert_eq!(
        consumers(&projection, &api("own-api")),
        [component("c1"), component("c2")]
    );
    assert!(consumers(&projection, &api("dep-api")).is_empty());
    assert_eq!(consumers(&projection, &api("pair-api")), [component("p1")]);
}

#[test]
fn consumer_through_depends_on_and_consumes_api_counts_once() {
    let projection = projection("relation-edge-cases");
    assert_eq!(
        consumers(&projection, &api("payments-api")),
        [component("checkout")]
    );
}
