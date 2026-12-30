//! The scenarios of spec `graph-analytics` on node and edge betweenness and on the edge
//! rank population, on the fixture entity files and on the `analysis` key of their
//! `expected.json`. One test per scenario, named after it, in a module named after its
//! requirement.
//!
//! `expected.json` holds every value exactly, as a fraction before normalization. A value is
//! compared with it within `1e-9` relative; the bits are compared between thread counts and
//! between runs. The `transit-point` label of these scenarios arrives with the bead that
//! writes the labels.

mod common;

use petgraph::graph::DiGraph;
use rayon::{ThreadPool, ThreadPoolBuilder};
use rustworkx_core::centrality::{betweenness_centrality, edge_betweenness_centrality};
use serde_json::Value;
use target_core::config::AnalysisConfig;
use target_core::metrics::betweenness::{Betweenness, NodeScore, PairScore};
use target_core::projection::{PairIx, Projection};

use common::{SHAPE_FIXTURES, api, component, content, expected, resource};

const TOLERANCE: f64 = 1e-9;

/// The projection of a fixture and its betweenness.
struct Analysed {
    projection: Projection,
    betweenness: Betweenness,
}

impl Analysed {
    fn fixture(fixture: &str) -> Self {
        let projection = Projection::build(&content(fixture), &AnalysisConfig::default())
            .unwrap_or_else(|error| panic!("{error}"));
        let betweenness = Betweenness::compute(&projection);
        Self {
            projection,
            betweenness,
        }
    }

    /// `n` as a float.
    fn n(&self) -> f64 {
        f64::from(u32::try_from(self.betweenness.population()).expect("a small fixture"))
    }

    fn node(&self, id: &str) -> NodeScore {
        let ix = self
            .projection
            .index_of(id)
            .unwrap_or_else(|| panic!("{id} is a node of the projection"));
        self.betweenness
            .node(ix)
            .unwrap_or_else(|| panic!("{id} is unmasked"))
    }

    fn pair_ix(&self, source: &str, target: &str) -> PairIx {
        let ix = |id: &str| {
            self.projection
                .index_of(id)
                .unwrap_or_else(|| panic!("{id} is a node of the projection"))
        };
        self.projection
            .pair_between(ix(source), ix(target))
            .unwrap_or_else(|| panic!("{source} → {target} is an edge of D-simple"))
    }

    fn pair(&self, source: &str, target: &str) -> PairScore {
        self.betweenness
            .pair(self.pair_ix(source, target))
            .expect("a pair of the projection")
    }

    /// Asserts the value of a node: `before` before normalization, and `before/((n-1)(n-2))`.
    fn assert_node(&self, id: &str, before: f64) {
        let score = self.node(id);
        let n = self.n();
        assert_close(score.before_normalization, before, id);
        assert_close(score.value, before / ((n - 1.0) * (n - 2.0)), id);
    }

    /// Asserts the value of an edge: `before` before normalization, and `before/(n(n-1))`.
    fn assert_pair(&self, source: &str, target: &str, before: f64) {
        let score = self.pair(source, target);
        let n = self.n();
        let context = format!("{source} → {target}");
        assert_close(score.before_normalization, before, &context);
        assert_close(score.value, before / (n * (n - 1.0)), &context);
    }

    /// The pairs of the edge rank population, as `(source, target)` ids.
    fn edge_population(&self) -> Vec<(String, String)> {
        self.projection
            .pairs()
            .iter()
            .enumerate()
            .filter(|&(position, _)| {
                self.betweenness
                    .pair(PairIx(position))
                    .is_some_and(|score| score.rank.is_some())
            })
            .map(|(_, pair)| {
                (
                    self.projection.node(pair.source).id.clone(),
                    self.projection.node(pair.target).id.clone(),
                )
            })
            .collect()
    }

    /// Every float of the result, as bits, in a fixed order.
    fn bits(&self) -> Vec<u64> {
        bits(&self.projection, &self.betweenness)
    }
}

fn bits(projection: &Projection, betweenness: &Betweenness) -> Vec<u64> {
    let mut bits = Vec::new();
    for ix in projection.node_indices() {
        if let Some(score) = betweenness.node(ix) {
            bits.extend([score.before_normalization.to_bits(), score.value.to_bits()]);
        }
    }
    for position in 0..projection.pairs().len() {
        let score = betweenness.pair(PairIx(position)).expect("a pair");
        bits.extend([score.before_normalization.to_bits(), score.value.to_bits()]);
    }
    bits
}

fn assert_close(value: f64, reference: f64, context: &str) {
    assert!(
        (value - reference).abs() <= TOLERANCE * reference.abs(),
        "{context}: {value} is not {reference}"
    );
}

fn pool(threads: usize) -> ThreadPool {
    ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .expect("a thread pool")
}

/// A recorded `{"num", "den"}` as a float.
fn fraction(recorded: &Value) -> f64 {
    let part = |key: &str| {
        let value = recorded[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{key} of {recorded}"));
        f64::from(u32::try_from(value).expect("a small fixture"))
    };
    part("num") / part("den")
}

fn usize_of(value: &Value) -> usize {
    usize::try_from(
        value
            .as_u64()
            .unwrap_or_else(|| panic!("{value} is a count")),
    )
    .expect("a small fixture")
}

// ---------------------------------------------------------------------------------------
// Every shape fixture against its hand-computed expectations
// ---------------------------------------------------------------------------------------

#[test]
fn the_betweenness_is_the_one_expected_json_records() {
    for fixture in SHAPE_FIXTURES {
        let expected = expected(fixture);
        let analysis = &expected["analysis"];
        let analysed = Analysed::fixture(fixture);
        let n = analysed.n();

        assert_eq!(
            analysed.betweenness.population(),
            usize_of(&analysis["n"]),
            "{fixture}: n"
        );
        assert_eq!(
            analysed.betweenness.population(),
            usize_of(&analysis["rankPopulations"]["nodes"]["size"]),
            "{fixture}: the node rank population"
        );
        assert_eq!(
            analysed.betweenness.edge_population(),
            usize_of(&analysis["rankPopulations"]["edges"]["size"]),
            "{fixture}: the edge rank population"
        );

        let nodes = analysis["nodes"].as_object().expect("the recorded nodes");
        let unmasked = analysed
            .projection
            .node_indices()
            .filter(|&ix| analysed.betweenness.node(ix).is_some())
            .count();
        assert_eq!(unmasked, nodes.len(), "{fixture}: the nodes with a value");
        for (id, recorded) in nodes {
            let recorded = &recorded["betweenness"];
            let score = analysed.node(id);
            let before = fraction(recorded);
            let context = format!("{fixture}, {id}");
            assert_close(score.before_normalization, before, &context);
            assert_close(score.value, before / ((n - 1.0) * (n - 2.0)), &context);
            assert_eq!(score.rank, usize_of(&recorded["rank"]), "{context}: rank");
        }
        for masked in analysis["masked"].as_array().expect("the masked nodes") {
            let ix = analysed
                .projection
                .index_of(masked.as_str().expect("an id"))
                .expect("a masked node is a node of the projection");
            assert_eq!(analysed.betweenness.node(ix), None, "{fixture}, {masked}");
        }

        let pairs = analysis["dSimple"].as_array().expect("the recorded pairs");
        assert_eq!(analysed.projection.pairs().len(), pairs.len(), "{fixture}");
        for recorded in pairs {
            let source = recorded["source"].as_str().expect("a source");
            let target = recorded["target"].as_str().expect("a target");
            let score = analysed.pair(source, target);
            let before = fraction(&recorded["betweenness"]);
            let context = format!("{fixture}, {source} → {target}");
            assert_close(score.before_normalization, before, &context);
            assert_close(score.value, before / (n * (n - 1.0)), &context);
            let rank = recorded["betweenness"].get("rank").map(usize_of);
            assert_eq!(score.rank, rank, "{context}: rank");
        }
    }
}

#[test]
fn every_fixture_has_the_same_bits_on_1_2_4_and_8_threads_and_on_two_runs() {
    let pools: Vec<ThreadPool> = [1, 2, 4, 8].into_iter().map(pool).collect();
    for fixture in SHAPE_FIXTURES {
        let analysed = Analysed::fixture(fixture);
        let reference = analysed.bits();
        for pool in &pools {
            for run in 0..2 {
                let betweenness = Betweenness::compute_in(&analysed.projection, pool);
                assert_eq!(
                    bits(&analysed.projection, &betweenness),
                    reference,
                    "{fixture}, {} threads, run {run}",
                    pool.current_num_threads()
                );
                assert_eq!(betweenness, analysed.betweenness);
            }
        }
    }
}

/// `rustworkx-core` has no notion of a mask: it is read on the fixtures where no masked node
/// has an edge, so that no masked node is on a chain. A masked node without an edge adds
/// nothing to a value before normalization.
#[test]
fn rustworkx_agrees_on_the_fixtures_where_no_masked_node_is_on_a_chain() {
    let mut compared = Vec::new();
    for fixture in SHAPE_FIXTURES {
        let analysed = Analysed::fixture(fixture);
        let projection = &analysed.projection;
        let on_a_chain = projection
            .masked()
            .any(|ix| !projection.outgoing(ix).is_empty() || !projection.incoming(ix).is_empty());
        if on_a_chain {
            continue;
        }
        compared.push(fixture);

        let mut graph = DiGraph::<(), ()>::new();
        let indices: Vec<_> = projection
            .node_indices()
            .map(|_| graph.add_node(()))
            .collect();
        for pair in projection.pairs() {
            graph.add_edge(indices[pair.source.0], indices[pair.target.0], ());
        }
        let nodes = betweenness_centrality(&graph, false, false, 50);
        let pairs = edge_betweenness_centrality(&graph, false, 50);

        for ix in projection.node_indices() {
            let Some(score) = analysed.betweenness.node(ix) else {
                continue;
            };
            let reference = nodes[ix.0].expect("a node");
            assert!(
                (score.before_normalization - reference).abs() <= 1e-6 * reference.abs().max(1.0),
                "{fixture}, {}: {} is not {reference}",
                projection.node(ix).id,
                score.before_normalization
            );
        }
        for (position, reference) in pairs.iter().enumerate() {
            let reference = reference.expect("an edge");
            let score = analysed.betweenness.pair(PairIx(position)).expect("a pair");
            assert!(
                (score.before_normalization - reference).abs() <= 1e-6 * reference.abs().max(1.0),
                "{fixture}, pair {position}: {} is not {reference}",
                score.before_normalization
            );
        }
    }
    let skipped: Vec<&str> = SHAPE_FIXTURES
        .into_iter()
        .filter(|fixture| !compared.contains(fixture))
        .collect();
    assert_eq!(skipped, ["library-pass-through"]);
}

// ---------------------------------------------------------------------------------------
// Requirement: Node and edge betweenness
// ---------------------------------------------------------------------------------------

mod node_and_edge_betweenness {
    use super::*;

    #[test]
    fn linear_chain() {
        let analysed = Analysed::fixture("linear-chain");
        analysed.assert_node(&component("b"), 2.0);
        analysed.assert_node(&component("c"), 2.0);
        analysed.assert_node(&component("a"), 0.0);
        analysed.assert_node(&component("d"), 0.0);
        analysed.assert_pair(&component("a"), &component("b"), 3.0);
        analysed.assert_pair(&component("b"), &component("c"), 4.0);
        analysed.assert_pair(&component("c"), &component("d"), 3.0);
    }

    #[test]
    fn diamond_splits_evenly() {
        let analysed = Analysed::fixture("diamond");
        analysed.assert_node(&component("b"), 0.5);
        analysed.assert_node(&component("c"), 0.5);
        let (b, c) = (
            analysed.node(&component("b")),
            analysed.node(&component("c")),
        );
        assert_eq!(b.value.to_bits(), c.value.to_bits());
        assert_eq!(b.value.to_string(), c.value.to_string());
        assert_eq!(b.rank, c.rank);
        analysed.assert_node(&component("a"), 0.0);
        analysed.assert_node(&component("d"), 0.0);
        for (source, target) in [("a", "b"), ("a", "c"), ("b", "d"), ("c", "d")] {
            analysed.assert_pair(&component(source), &component(target), 1.5);
        }
    }

    #[test]
    fn only_shortest_paths_count() {
        let analysed = Analysed::fixture("multi-path");
        analysed.assert_node(&component("m"), 0.0);
        analysed.assert_node(&component("p"), 1.0);
        analysed.assert_node(&component("q"), 1.0);
        analysed.assert_node(&component("s"), 0.0);
        analysed.assert_node(&component("t"), 0.0);
    }

    #[test]
    fn star_has_no_transit() {
        let analysed = Analysed::fixture("star");
        analysed.assert_node(&resource("h"), 0.0);
        for name in ["s1", "s2", "s3", "s4", "s5"] {
            analysed.assert_node(&component(name), 0.0);
        }
    }

    #[test]
    fn bridge_edge_carries_every_cross_cluster_chain() {
        let analysed = Analysed::fixture("bridge");
        analysed.assert_pair(&component("l1"), &component("r1"), 36.0);
        analysed.assert_node(&component("l1"), 30.0);
        analysed.assert_node(&component("r1"), 30.0);
        analysed.assert_node(&component("l2"), 21.0);
        analysed.assert_node(&component("r2"), 21.0);
        analysed.assert_pair(&component("l2"), &component("l1"), 28.0);
        analysed.assert_pair(&component("r1"), &component("r2"), 28.0);
    }

    #[test]
    fn masked_node_is_not_an_endpoint() {
        let analysed = Analysed::fixture("library-pass-through");
        let projection = &analysed.projection;
        let lib = projection.index_of(&component("lib")).expect("lib is in D");
        assert!(projection.is_masked(lib));
        // n: the 12 nodes of D without `lib`, `lib2` and `extra-lib`.
        assert_eq!(projection.node_count(), 12);
        assert_eq!(analysed.betweenness.population(), 9);
        assert_eq!(analysed.betweenness.node(lib), None);

        // svc → lib → db is the one chain of the pair (svc, db), and the only counted chain
        // along svc → lib: the edge holds exactly its 1/(n(n-1)).
        analysed.assert_pair(&component("svc"), &component("lib"), 1.0);
        // lib → db also carries the chain mixed-api → lib → db: 1/(n(n-1)) each.
        analysed.assert_pair(&component("lib"), &resource("db"), 2.0);
        analysed.assert_pair(&api("mixed-api"), &component("lib"), 1.0);
        // A chain that only ends at `lib` is not counted: without the mask, svc → lib would
        // hold 2 and mixed-api → lib 2.
        analysed.assert_node(&component("svc"), 0.0);
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Edge labels and edge rank population
// ---------------------------------------------------------------------------------------

mod edge_labels_and_edge_rank_population {
    use super::*;

    /// The population and the ranks of this scenario. That none of the five edges carries a
    /// label, and that `app → cache` carries `transit-point` under `p` 100 and floor 1, is
    /// tested with the labels.
    #[test]
    fn edge_through_a_library_is_never_labelled() {
        let analysed = Analysed::fixture("library-pass-through");
        for (source, target) in [
            (component("svc"), component("lib")),
            (component("lib"), resource("db")),
            (component("app"), component("lib2")),
            (component("lib2"), component("cache")),
            (api("mixed-api"), component("lib")),
        ] {
            assert_eq!(
                analysed.pair(&source, &target).rank,
                None,
                "{source} → {target}"
            );
        }
        assert_eq!(analysed.betweenness.edge_population(), 4);
        assert_eq!(
            analysed.edge_population(),
            [
                (api("extra-api"), component("extra-p1")),
                (api("extra-api"), component("extra-p2")),
                (api("mixed-api"), component("svc")),
                (component("app"), component("cache")),
            ]
        );
        // What the transit floor of 1 is compared with on app → cache.
        let edge = analysed.pair(&component("app"), &component("cache"));
        assert_eq!(edge.before_normalization, 1.0);
        assert_eq!(edge.rank, Some(1));
    }

    #[test]
    fn population_on_the_bridge_fixture() {
        let analysed = Analysed::fixture("bridge");
        assert_eq!(analysed.betweenness.edge_population(), 15);
        let population = analysed.edge_population();
        let island = population
            .iter()
            .filter(|(source, _)| source.contains("/extra-"))
            .count();
        assert_eq!((population.len() - island, island), (13, 2));
        assert_eq!(
            analysed.pair(&component("l1"), &component("r1")).rank,
            Some(1)
        );
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Transit point label, the ranks it reads
// ---------------------------------------------------------------------------------------

mod transit_point_label {
    use super::*;

    /// The ranks of this scenario; the labels arrive with the bead that writes them.
    #[test]
    fn bridge_ends_and_bridge_edge() {
        let analysed = Analysed::fixture("bridge");
        assert_eq!(analysed.node(&component("l1")).rank, 1);
        assert_eq!(analysed.node(&component("r1")).rank, 1);
        assert_eq!(
            analysed.pair(&component("l1"), &component("r1")).rank,
            Some(1)
        );
    }
}
