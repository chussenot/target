//! The scenarios of spec `graph-analytics` on fan-in and fan-out, blast radius, exposure and
//! cross-boundary sharing, on the fixture entity files and on the `analysis` key of their
//! `expected.json`. One test per scenario, named after it.
//!
//! A scenario of another requirement that states a blast radius or an exposure (those of
//! "Dependency projection D", "Coupling projection U" and "Excluded-type mask") has its
//! metric part here; `projection_fixtures.rs` holds what it says about the projections. The
//! labels of the sharing scenarios, and every wording, arrive with the bead that writes them.

mod common;

use std::collections::BTreeMap;

use serde_json::{Value, json};
use target_core::config::AnalysisConfig;
use target_core::metrics::Attributes;
use target_core::metrics::reach::{BlastRadius, Breakdown, Exposure, Fan, Reach, Sharing, Spread};
use target_core::model::{Content, EdgeClass};
use target_core::projection::{NodeIx, NodeKind, Projection};

use common::{SHAPE_FIXTURES, api, component, components, content, expected, resource};

/// The projection and the attributes of a content: what the metrics read.
struct Analysed {
    projection: Projection,
    attributes: Attributes,
}

impl Analysed {
    fn of(content: &Content, config: &AnalysisConfig) -> Self {
        let projection =
            Projection::build(content, config).unwrap_or_else(|error| panic!("{error}"));
        let attributes = Attributes::read(&projection, content);
        Self {
            projection,
            attributes,
        }
    }

    /// A fixture under the default configuration.
    fn fixture(fixture: &str) -> Self {
        Self::of(&content(fixture), &AnalysisConfig::default())
    }

    fn reach(&self) -> Reach<'_> {
        Reach::new(&self.projection, &self.attributes)
    }

    fn ix(&self, id: &str) -> NodeIx {
        self.projection
            .index_of(id)
            .unwrap_or_else(|| panic!("{id} is a node of the projection"))
    }

    fn ids(&self, nodes: &[NodeIx]) -> Vec<String> {
        nodes
            .iter()
            .map(|&ix| self.projection.node(ix).id.clone())
            .collect()
    }

    fn fan_in(&self, id: &str) -> (Vec<String>, Vec<String>) {
        let fan = self.reach().fan_in(self.ix(id)).expect("an unmasked node");
        (self.ids(&fan.direct), self.ids(&fan.via_excluded))
    }

    fn fan_out(&self, id: &str) -> (Vec<String>, Vec<String>) {
        let fan = self.reach().fan_out(self.ix(id)).expect("an unmasked node");
        (self.ids(&fan.direct), self.ids(&fan.via_excluded))
    }

    fn blast_radius(&self, id: &str) -> BlastRadius {
        self.reach()
            .blast_radius(self.ix(id))
            .expect("an unmasked node")
    }

    fn blast_radius_ids(&self, id: &str) -> Vec<String> {
        self.ids(&self.blast_radius(id).nodes)
    }

    fn exposure_ids(&self, id: &str) -> Vec<String> {
        let exposure = self
            .reach()
            .exposure(self.ix(id))
            .expect("an unmasked node");
        self.ids(&exposure.nodes)
    }

    fn sharing(&self, id: &str) -> Sharing {
        self.reach().sharing(self.ix(id)).expect("an unmasked node")
    }

    // The metrics as `expected.json` writes them.

    fn counted(&self, nodes: &[NodeIx]) -> Value {
        json!({"count": nodes.len(), "ids": self.ids(nodes)})
    }

    fn fan_json(&self, fan: &Fan) -> Value {
        json!({
            "direct": self.counted(&fan.direct),
            "viaExcluded": self.counted(&fan.via_excluded),
        })
    }

    fn blast_radius_json(&self, blast: &BlastRadius) -> Value {
        let mut value = set_json(self.counted(&blast.nodes), &blast.breakdown);
        value["throughMultiProviderApi"] = json!(self.ids(&blast.through_multi_provider_api));
        value
    }

    fn exposure_json(&self, exposure: &Exposure) -> Value {
        set_json(self.counted(&exposure.nodes), &exposure.breakdown)
    }

    /// Every metric of every unmasked node, by node id.
    fn all(&self) -> BTreeMap<String, Value> {
        let mut reach = self.reach();
        self.projection
            .node_indices()
            .filter(|&ix| !self.projection.is_masked(ix))
            .map(|ix| {
                let fan_in = reach.fan_in(ix).expect("an unmasked node");
                let fan_out = reach.fan_out(ix).expect("an unmasked node");
                let blast = reach.blast_radius(ix).expect("an unmasked node");
                let exposure = reach.exposure(ix).expect("an unmasked node");
                let sharing = reach.sharing(ix).expect("an unmasked node");
                let value = json!({
                    "fanIn": self.fan_json(&fan_in),
                    "fanOut": self.fan_json(&fan_out),
                    "blastRadius": self.blast_radius_json(&blast),
                    "exposure": self.exposure_json(&exposure),
                    "sharing": sharing_json(&sharing),
                });
                (self.projection.node(ix).id.clone(), value)
            })
            .collect()
    }
}

fn kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Api => "API",
        NodeKind::Component => "Component",
        NodeKind::Resource => "Resource",
    }
}

fn set_json(mut counted: Value, breakdown: &Breakdown) -> Value {
    let by_kind: BTreeMap<&str, usize> = breakdown
        .by_kind
        .iter()
        .map(|(&kind, &count)| (kind_name(kind), count))
        .collect();
    counted["byKind"] = json!(by_kind);
    counted["bySystem"] = json!(breakdown.by_system);
    counted["byDomain"] = json!(breakdown.by_domain);
    counted["byOwner"] = json!(breakdown.by_owner);
    counted
}

fn spread_json(spread: &Spread) -> Value {
    let distinct = |ids: &[String]| json!({"count": ids.len(), "ids": ids});
    json!({
        "systems": distinct(&spread.systems.ids),
        "domains": distinct(&spread.domains.ids),
        "owners": distinct(&spread.owners.ids),
    })
}

fn sharing_json(sharing: &Sharing) -> Value {
    json!({
        "direct": spread_json(&sharing.direct),
        "transitive": spread_json(&sharing.transitive),
    })
}

fn system(name: &str) -> String {
    format!("system:default/{name}")
}

fn group(name: &str) -> String {
    format!("group:default/{name}")
}

fn counts(pairs: &[(String, usize)]) -> BTreeMap<String, usize> {
    pairs.iter().cloned().collect()
}

fn none() -> Vec<String> {
    Vec::new()
}

// ---------------------------------------------------------------------------------------
// Every shape fixture against its hand-computed expectations
// ---------------------------------------------------------------------------------------

#[test]
fn metrics_are_the_ones_expected_json_records() {
    for fixture in SHAPE_FIXTURES {
        let expected = expected(fixture);
        let recorded = expected["analysis"]["nodes"]
            .as_object()
            .unwrap_or_else(|| panic!("{fixture}: analysis.nodes"));
        let analysed = Analysed::fixture(fixture);
        let computed = analysed.all();

        assert_eq!(
            computed.keys().collect::<Vec<_>>(),
            recorded.keys().collect::<Vec<_>>(),
            "{fixture}: the unmasked nodes"
        );
        for (id, node) in &computed {
            let recorded = &recorded[id];
            // `rank` belongs to the labels: the two parts of a fan are compared.
            for fan in ["fanIn", "fanOut"] {
                for part in ["direct", "viaExcluded"] {
                    assert_eq!(
                        node[fan][part], recorded[fan][part],
                        "{fixture}: {fan}.{part} of {id}"
                    );
                }
            }
            for metric in ["blastRadius", "exposure", "sharing"] {
                assert_eq!(
                    node[metric], recorded[metric],
                    "{fixture}: {metric} of {id}"
                );
            }
        }
    }
}

#[test]
fn a_masked_node_has_no_metric_and_is_in_no_set() {
    for fixture in SHAPE_FIXTURES {
        let analysed = Analysed::fixture(fixture);
        let mut reach = analysed.reach();
        let masked: Vec<NodeIx> = analysed.projection.masked().collect();
        assert!(
            !masked.is_empty(),
            "{fixture}: every fixture holds a library"
        );
        for &ix in &masked {
            assert_eq!(reach.fan_in(ix), None, "{fixture}");
            assert_eq!(reach.fan_out(ix), None, "{fixture}");
            assert_eq!(reach.blast_radius(ix), None, "{fixture}");
            assert_eq!(reach.exposure(ix), None, "{fixture}");
            assert_eq!(reach.sharing(ix), None, "{fixture}");
        }
        let masked_ids = analysed.ids(&masked);
        for (id, node) in analysed.all() {
            let text = node.to_string();
            for masked in &masked_ids {
                assert!(
                    !text.contains(masked.as_str()),
                    "{fixture}: {masked} in {id}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Dependency projection D (what its scenarios say about the metrics)
// ---------------------------------------------------------------------------------------

#[test]
fn ownership_and_containment_create_no_path() {
    for fixture in SHAPE_FIXTURES
        .into_iter()
        .chain(["relation-edge-cases", "api-definitions"])
    {
        let content = content(fixture);
        let mut stripped = content.clone();
        stripped
            .edges
            .retain(|edge| !matches!(edge.class, EdgeClass::Containment | EdgeClass::Ownership));
        assert!(stripped.edges.len() < content.edges.len(), "{fixture}");

        let config = AnalysisConfig::default();
        let with = Analysed::of(&content, &config);
        let without = Analysed::of(&stripped, &config);
        assert_eq!(with.all(), without.all(), "{fixture}");
    }

    // On one named pair: `solo` and `a1` of `disconnected` have the same owner and the same
    // system, and no dependency path. Neither is in a set of the other.
    let analysed = Analysed::fixture("disconnected");
    let (solo, a1) = (component("solo"), component("a1"));
    assert_eq!(
        analysed.attributes.owner(analysed.ix(&solo)),
        analysed.attributes.owner(analysed.ix(&a1))
    );
    assert!(analysed.attributes.owner(analysed.ix(&solo)).is_some());
    for (one, other) in [(&solo, &a1), (&a1, &solo)] {
        assert!(!analysed.blast_radius_ids(one).contains(other));
        assert!(!analysed.exposure_ids(one).contains(other));
    }
    assert_eq!(analysed.blast_radius_ids(&solo), none());
    assert_eq!(analysed.exposure_ids(&solo), none());
}

#[test]
fn sole_provider_consuming_its_own_api() {
    let analysed = Analysed::fixture("self-consumption");
    assert_eq!(
        analysed.blast_radius_ids(&component("svc")),
        [api("own-api"), component("c1"), component("c2")]
    );
}

#[test]
fn provider_set_is_read_before_the_mask() {
    let analysed = Analysed::fixture("library-pass-through");
    let blast = analysed.blast_radius(&component("svc"));
    assert_eq!(analysed.ids(&blast.nodes), [api("mixed-api")]);
    assert_eq!(
        analysed.ids(&blast.through_multi_provider_api),
        [api("mixed-api")]
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Coupling projection U (what its scenario says about the blast radius)
// ---------------------------------------------------------------------------------------

#[test]
fn shared_database_is_not_an_articulation_point() {
    // The blast radius of `db` is computed on D. That `db` is no articulation point of U is
    // checked with the articulation points.
    let analysed = Analysed::fixture("shared-database");
    assert_eq!(analysed.blast_radius(&resource("db")).nodes.len(), 5);
}

// ---------------------------------------------------------------------------------------
// Requirement: Excluded-type mask
// ---------------------------------------------------------------------------------------

#[test]
fn chain_through_a_library_is_kept() {
    let analysed = Analysed::fixture("library-pass-through");
    assert_eq!(
        analysed.blast_radius_ids(&resource("db")),
        [api("mixed-api"), component("svc")]
    );
    assert_eq!(analysed.blast_radius(&resource("db")).nodes.len(), 2);
    assert_eq!(analysed.exposure_ids(&component("svc")), [resource("db")]);

    // `lib` is no target and is in no count.
    let lib = component("lib");
    assert_eq!(analysed.reach().blast_radius(analysed.ix(&lib)), None);
    for (id, node) in analysed.all() {
        assert_ne!(id, lib);
        assert!(!node.to_string().contains(lib.as_str()), "{lib} in {id}");
    }
    assert_eq!(analysed.projection.masked_count(), 3);
}

#[test]
fn excluded_list_is_configurable() {
    let analysed = Analysed::of(
        &content("library-pass-through"),
        &AnalysisConfig::excluding(Vec::<String>::new()),
    );
    // `lib` is a target.
    assert!(analysed.all().contains_key(&component("lib")));
    assert_eq!(
        analysed.blast_radius_ids(&resource("db")),
        [api("mixed-api"), component("lib"), component("svc")]
    );
    assert_eq!(analysed.blast_radius(&resource("db")).nodes.len(), 3);
    assert_eq!(analysed.projection.masked_count(), 0);
    // Nothing is reached "through an excluded type" when no type is excluded.
    assert_eq!(
        analysed.fan_in(&resource("db")),
        (vec![component("lib")], none())
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Fan-in and fan-out
// ---------------------------------------------------------------------------------------

#[test]
fn star() {
    let analysed = Analysed::fixture("star");
    let spokes = components(&["s1", "s2", "s3", "s4", "s5"]);
    assert_eq!(analysed.fan_in(&resource("h")), (spokes.clone(), none()));
    assert_eq!(analysed.fan_out(&resource("h")), (none(), none()));
    for spoke in &spokes {
        assert_eq!(analysed.fan_in(spoke), (none(), none()), "{spoke}");
        assert_eq!(
            analysed.fan_out(spoke),
            (vec![resource("h")], none()),
            "{spoke}"
        );
    }
}

#[test]
fn neighbor_reached_only_through_a_library() {
    let analysed = Analysed::fixture("library-pass-through");
    assert_eq!(
        analysed.fan_in(&resource("db")),
        (none(), vec![api("mixed-api"), component("svc")])
    );
    assert_eq!(
        analysed.fan_out(&component("svc")),
        (none(), vec![resource("db")])
    );
    assert_eq!(
        analysed.fan_in(&component("svc")),
        (vec![api("mixed-api")], none())
    );
}

#[test]
fn pair_joined_directly_and_through_a_library() {
    let analysed = Analysed::fixture("library-pass-through");
    assert_eq!(
        analysed.fan_in(&component("cache")),
        (vec![component("app")], none())
    );
    assert_eq!(
        analysed.blast_radius_ids(&component("cache")),
        [component("app")]
    );
}

#[test]
fn two_classes_to_one_neighbor_count_once() {
    let analysed = Analysed::fixture("relation-edge-cases");
    let (checkout, payments) = (component("checkout"), api("payments-api"));
    // Two D edges join the pair.
    let pair = analysed
        .projection
        .pair_between(analysed.ix(&checkout), analysed.ix(&payments))
        .expect("the pair is in D-simple");
    assert_eq!(analysed.projection.pair(pair).edges.len(), 2);

    assert_eq!(analysed.fan_in(&payments), (vec![checkout.clone()], none()));
    let (direct, via_excluded) = analysed.fan_out(&checkout);
    assert_eq!(direct.iter().filter(|id| **id == payments).count(), 1);
    assert!(!via_excluded.contains(&payments));
}

// ---------------------------------------------------------------------------------------
// Requirement: Blast radius and exposure
// ---------------------------------------------------------------------------------------

#[test]
fn linear_chain() {
    let analysed = Analysed::fixture("linear-chain");
    let [a, b, c, d] = ["a", "b", "c", "d"].map(component);
    assert_eq!(
        analysed.blast_radius_ids(&d),
        [a.clone(), b.clone(), c.clone()]
    );
    assert_eq!(analysed.blast_radius_ids(&c), [a.clone(), b.clone()]);
    assert_eq!(analysed.blast_radius_ids(&a), none());
    assert_eq!(analysed.exposure_ids(&a), [b, c, d.clone()]);
    assert_eq!(analysed.exposure_ids(&d), none());
}

#[test]
fn diamond_counts_each_dependent_once() {
    let analysed = Analysed::fixture("diamond");
    let blast = analysed.blast_radius(&component("d"));
    assert_eq!(analysed.ids(&blast.nodes), components(&["a", "b", "c"]));
    assert_eq!(blast.nodes.len(), 3);
    assert_eq!(
        blast
            .nodes
            .iter()
            .filter(|&&ix| ix == analysed.ix(&component("a")))
            .count(),
        1
    );
}

#[test]
fn shared_database_by_system_and_owner() {
    let analysed = Analysed::fixture("shared-database");
    let blast = analysed.blast_radius(&resource("db"));
    assert_eq!(
        analysed.ids(&blast.nodes),
        components(&["o1", "o2", "p1", "s1", "w"])
    );
    assert_eq!(blast.nodes.len(), 5);
    assert_eq!(
        blast.breakdown.by_system,
        counts(&[
            (system("orders"), 2),
            (system("payments"), 1),
            (system("shipping"), 1),
            (system("storefront"), 1),
        ])
    );
    assert_eq!(
        blast.breakdown.by_owner,
        counts(&[
            (group("team-orders"), 2),
            (group("team-payments"), 1),
            (group("team-shipping"), 1),
            (group("team-web"), 1),
        ])
    );
    assert_eq!(
        blast.breakdown.by_domain,
        counts(&[("domain:default/retail".to_owned(), 5)])
    );
    assert_eq!(
        blast.breakdown.by_kind,
        BTreeMap::from([(NodeKind::Component, 5)])
    );
}

#[test]
fn blast_radius_through_a_multi_provider_api() {
    let analysed = Analysed::fixture("self-consumption");
    let (pair_api, p1, p2) = (api("pair-api"), component("p1"), component("p2"));
    let holds = |source: &str, target: &str| {
        analysed
            .projection
            .pair_between(analysed.ix(source), analysed.ix(target))
            .is_some()
    };
    assert!(holds(&pair_api, &p1) && holds(&pair_api, &p2) && holds(&p1, &pair_api));

    let blast = analysed.blast_radius(&p2);
    assert_eq!(analysed.ids(&blast.nodes), [pair_api.clone(), p1.clone()]);
    assert_eq!(
        analysed.ids(&blast.through_multi_provider_api),
        std::slice::from_ref(&pair_api)
    );
    // The API itself is not a member of its own blast radius (reading 1 of fixtures/README.md).
    let of_api = analysed.blast_radius(&pair_api);
    assert_eq!(analysed.ids(&of_api.nodes), [p1]);
    assert!(of_api.through_multi_provider_api.is_empty());
}

/// The scenario names `generated-large`: it is held on it in
/// `crates/target-cli/tests/generated_large.rs`. The same property is held here on every
/// fixture, and on generated catalogs by the property tests of `metrics::reach`.
#[test]
fn blast_radius_contains_the_direct_dependents() {
    for fixture in SHAPE_FIXTURES
        .into_iter()
        .chain(["relation-edge-cases", "api-definitions"])
    {
        let analysed = Analysed::fixture(fixture);
        let mut reach = analysed.reach();
        let targets: Vec<NodeIx> = analysed
            .projection
            .node_indices()
            .filter(|&ix| !analysed.projection.is_masked(ix))
            .collect();
        for &v in &targets {
            let blast = reach.blast_radius(v).expect("an unmasked node").nodes;
            let fan_in = reach.fan_in(v).expect("an unmasked node");
            for dependent in fan_in.direct.iter().chain(&fan_in.via_excluded) {
                assert!(blast.contains(dependent), "{fixture}");
            }
            for &u in &targets {
                let exposure = reach.exposure(u).expect("an unmasked node").nodes;
                assert_eq!(blast.contains(&u), exposure.contains(&v), "{fixture}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Cross-boundary sharing and shared labels (the metric; the labels arrive later)
// ---------------------------------------------------------------------------------------

#[test]
fn shared_database() {
    let analysed = Analysed::fixture("shared-database");
    let sharing = analysed.sharing(&resource("db"));
    let systems = ["orders", "payments", "shipping"].map(system);
    let owners = ["team-orders", "team-payments", "team-shipping"].map(group);
    assert_eq!(sharing.direct.systems.ids, systems);
    assert_eq!(sharing.direct.owners.ids, owners);
    assert_eq!(
        sharing.transitive.systems.ids,
        ["orders", "payments", "shipping", "storefront"].map(system)
    );
    assert_eq!(
        sharing.transitive.owners.ids,
        ["team-orders", "team-payments", "team-shipping", "team-web"].map(group)
    );
    assert_eq!(sharing.transitive.domains.ids, ["domain:default/retail"]);
    assert_eq!(sharing.transitive.systems.undeclared, 0);
}

#[test]
fn star_in_one_system() {
    let analysed = Analysed::fixture("star");
    let sharing = analysed.sharing(&resource("h"));
    for spread in [&sharing.direct, &sharing.transitive] {
        assert_eq!(spread.systems.ids, [system("star")]);
        assert_eq!(spread.owners.ids, [group("team-star")]);
    }
}

#[test]
fn a_dependent_that_declares_none_is_grouped_apart() {
    // `extra-api` declares no system and no owner: it is a dependent of `extra-p1` that adds
    // no distinct value.
    let analysed = Analysed::fixture("star");
    let sharing = analysed.sharing(&component("extra-p1"));
    for spread in [&sharing.direct, &sharing.transitive] {
        assert!(spread.systems.ids.is_empty());
        assert_eq!(spread.systems.undeclared, 1);
        assert!(spread.owners.ids.is_empty());
        assert_eq!(spread.owners.undeclared, 1);
    }
}
