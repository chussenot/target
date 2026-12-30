//! The properties of betweenness on generated catalogs, its bits on any number of threads,
//! and the corners the fixtures do not hold.
//!
//! Two references, neither of which shares code with the traversal under test:
//!
//! - the definition, computed the slow way from the distances and the numbers of shortest
//!   chains between every two nodes. It knows the mask;
//! - `rustworkx-core`, the oracle of `docs/explanation/decisions/0009-deterministic-betweenness.md`. It has
//!   no notion of a mask, so it is read on projections built with no excluded type.

use petgraph::graph::DiGraph;
use rayon::ThreadPoolBuilder;
use rustworkx_core::centrality::{betweenness_centrality, edge_betweenness_centrality};

use super::*;
use crate::config::AnalysisConfig;
use crate::model::{Content, EdgeClass};
use crate::projection::tests::{Rng, SEEDS, build, content, edge, generated, node};

const THREADS: [usize; 4] = [1, 2, 4, 8];

fn pool(threads: usize) -> ThreadPool {
    ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .expect("a thread pool")
}

fn close(value: f64, reference: f64, tolerance: f64) -> bool {
    (value - reference).abs() <= tolerance * reference.abs().max(1.0)
}

/// Every float of a result, as bits, in a fixed order.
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

/// The values before normalization by the definition: for every two different unmasked
/// nodes `s` and `t`, the part of the shortest chains from `s` to `t` that pass inside each
/// node and along each edge. The value of a masked node is `None`.
fn by_definition(projection: &Projection) -> (Vec<Option<f64>>, Vec<f64>) {
    let count = projection.node_count();
    // distance[u][v] and chains[u][v], by one relaxation per length.
    let mut distance = vec![vec![usize::MAX; count]; count];
    let mut chains = vec![vec![0.0_f64; count]; count];
    for from in 0..count {
        distance[from][from] = 0;
        chains[from][from] = 1.0;
        for length in 1..count {
            let mut found = false;
            for pair in projection.pairs() {
                let (through, to) = (pair.source.0, pair.target.0);
                if distance[from][through] == length - 1 && distance[from][to] >= length {
                    distance[from][to] = length;
                    chains[from][to] += chains[from][through];
                    found = true;
                }
            }
            if !found {
                break;
            }
        }
    }
    let unmasked: Vec<usize> = projection
        .node_indices()
        .filter(|&ix| !projection.is_masked(ix))
        .map(|ix| ix.0)
        .collect();
    let mut nodes = vec![0.0; count];
    let mut pairs = vec![0.0; projection.pairs().len()];
    for &from in &unmasked {
        for &to in &unmasked {
            let length = distance[from][to];
            if from == to || length == usize::MAX {
                continue;
            }
            for inner in 0..count {
                if inner != from
                    && inner != to
                    && distance[from][inner] != usize::MAX
                    && distance[inner][to] != usize::MAX
                    && distance[from][inner] + distance[inner][to] == length
                {
                    nodes[inner] += chains[from][inner] * chains[inner][to] / chains[from][to];
                }
            }
            for (position, pair) in projection.pairs().iter().enumerate() {
                let (a, b) = (pair.source.0, pair.target.0);
                if distance[from][a] != usize::MAX
                    && distance[b][to] != usize::MAX
                    && distance[from][a] + 1 + distance[b][to] == length
                {
                    pairs[position] += chains[from][a] * chains[b][to] / chains[from][to];
                }
            }
        }
    }
    let nodes = projection
        .node_indices()
        .map(|ix| (!projection.is_masked(ix)).then_some(nodes[ix.0]))
        .collect();
    (nodes, pairs)
}

/// The values before normalization as `rustworkx-core` computes them on D-simple.
fn by_rustworkx(projection: &Projection) -> (Vec<f64>, Vec<f64>) {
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
    (
        nodes
            .into_iter()
            .map(|value| value.expect("a node"))
            .collect(),
        pairs
            .into_iter()
            .map(|value| value.expect("an edge"))
            .collect(),
    )
}

/// `count` services, the first `masked` of every hundred a library, and about `edges`
/// declared dependencies between them, one in a hundred of them against the order of the
/// ids: long chains, several shortest chains per pair, and a few cycles.
fn large(seed: u64, count: usize, edges: usize, masked: usize) -> Content {
    let mut rng = Rng(seed);
    let ids: Vec<String> = (0..count)
        .map(|position| format!("component:default/n{position:05}"))
        .collect();
    let nodes = ids
        .iter()
        .enumerate()
        .map(|(position, id)| {
            let entity_type = if position % 100 < masked {
                "library"
            } else {
                "service"
            };
            node(id, Some(entity_type))
        })
        .collect();
    let mut declared = std::collections::BTreeMap::new();
    for _ in 0..edges {
        let near = rng.below(count - 41);
        // Near neighbours in the order: chains are long and reach sets stay moderate.
        let far = near + 1 + rng.below(40);
        let (from, to) = if rng.chance(1) {
            (far, near)
        } else {
            (near, far)
        };
        let edge = edge(&ids[from], EdgeClass::Technical, &ids[to]);
        declared.insert(edge.id.clone(), edge);
    }
    content(nodes, declared.into_values().collect())
}

// ---------------------------------------------------------------------------------------
// The definition
// ---------------------------------------------------------------------------------------

#[test]
fn the_values_are_those_of_the_definition() {
    for seed in SEEDS {
        let projection = build(&generated(&mut Rng(seed)));
        let betweenness = Betweenness::compute(&projection);
        let (nodes, pairs) = by_definition(&projection);
        for ix in projection.node_indices() {
            match (betweenness.node(ix), nodes[ix.0]) {
                (Some(score), Some(reference)) => assert!(
                    close(score.before_normalization, reference, 1e-9),
                    "seed {seed}, {}: {} is not {reference}",
                    projection.node(ix).id,
                    score.before_normalization
                ),
                (None, None) => {}
                (score, reference) => panic!("seed {seed}: {score:?} against {reference:?}"),
            }
        }
        for (position, &reference) in pairs.iter().enumerate() {
            let score = betweenness.pair(PairIx(position)).expect("a pair");
            assert!(
                close(score.before_normalization, reference, 1e-9),
                "seed {seed}, pair {position}: {} is not {reference}",
                score.before_normalization
            );
        }
    }
}

#[test]
fn a_masked_node_has_no_value_and_is_not_in_the_population() {
    for seed in SEEDS {
        let projection = build(&generated(&mut Rng(seed)));
        let betweenness = Betweenness::compute(&projection);
        assert_eq!(betweenness.population(), projection.unmasked_count());
        let mut population = 0;
        for (position, pair) in projection.pairs().iter().enumerate() {
            let score = betweenness.pair(PairIx(position)).expect("a pair");
            let masked = projection.is_masked(pair.source) || projection.is_masked(pair.target);
            assert_eq!(score.rank.is_none(), masked, "seed {seed}, pair {position}");
            population += usize::from(!masked);
        }
        assert_eq!(betweenness.edge_population(), population, "seed {seed}");
        for ix in projection.node_indices() {
            assert_eq!(
                betweenness.node(ix).is_none(),
                projection.is_masked(ix),
                "seed {seed}"
            );
        }
    }
}

#[test]
fn a_rank_is_one_plus_the_number_of_greater_values() {
    for seed in SEEDS {
        let projection = build(&generated(&mut Rng(seed)));
        let betweenness = Betweenness::compute(&projection);
        let nodes: Vec<NodeScore> = projection
            .node_indices()
            .filter_map(|ix| betweenness.node(ix))
            .collect();
        for score in &nodes {
            let greater = nodes
                .iter()
                .filter(|other| other.value > score.value)
                .count();
            assert_eq!(score.rank, 1 + greater, "seed {seed}");
        }
        let pairs: Vec<(f64, usize)> = (0..projection.pairs().len())
            .filter_map(|position| betweenness.pair(PairIx(position)))
            .filter_map(|score| score.rank.map(|rank| (score.value, rank)))
            .collect();
        for &(value, rank) in &pairs {
            let greater = pairs.iter().filter(|&&(other, _)| other > value).count();
            assert_eq!(rank, 1 + greater, "seed {seed}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// rustworkx-core, where no node is masked
// ---------------------------------------------------------------------------------------

fn assert_agrees_with_rustworkx(projection: &Projection, context: &str) {
    assert_eq!(projection.masked_count(), 0, "{context}: no masked node");
    let betweenness = Betweenness::compute(projection);
    let (nodes, pairs) = by_rustworkx(projection);
    for ix in projection.node_indices() {
        let score = betweenness.node(ix).expect("an unmasked node");
        assert!(
            close(score.before_normalization, nodes[ix.0], 1e-6),
            "{context}, {}: {} is not {}",
            projection.node(ix).id,
            score.before_normalization,
            nodes[ix.0]
        );
    }
    for (position, &reference) in pairs.iter().enumerate() {
        let score = betweenness.pair(PairIx(position)).expect("a pair");
        assert!(
            close(score.before_normalization, reference, 1e-6),
            "{context}, pair {position}: {} is not {reference}",
            score.before_normalization
        );
    }
}

#[test]
fn rustworkx_agrees_on_generated_catalogs_without_masked_nodes() {
    let nothing_excluded = AnalysisConfig::excluding(Vec::<String>::new());
    for seed in SEEDS {
        let projection =
            Projection::build(&generated(&mut Rng(seed)), &nothing_excluded).expect("a projection");
        assert_agrees_with_rustworkx(&projection, &format!("seed {seed}"));
    }
}

#[test]
fn rustworkx_agrees_on_a_graph_of_300_nodes() {
    let projection = build(&large(7, 300, 1_200, 0));
    assert_agrees_with_rustworkx(&projection, "300 nodes");
}

// ---------------------------------------------------------------------------------------
// The same bits on any number of threads
// ---------------------------------------------------------------------------------------

#[test]
fn generated_catalogs_have_the_same_bits_on_1_2_4_and_8_threads() {
    let pools: Vec<ThreadPool> = THREADS.iter().map(|&threads| pool(threads)).collect();
    for seed in SEEDS {
        let projection = build(&generated(&mut Rng(seed)));
        let sequential = Betweenness::compute(&projection);
        for pool in &pools {
            let parallel = Betweenness::compute_in(&projection, pool);
            assert_eq!(
                bits(&projection, &parallel),
                bits(&projection, &sequential),
                "seed {seed}, {} threads",
                pool.current_num_threads()
            );
            assert_eq!(parallel, sequential);
        }
    }
}

#[test]
fn two_thousand_nodes_have_the_same_bits_on_1_2_4_and_8_threads_and_on_two_runs() {
    let projection = build(&large(2_000, 2_000, 8_000, 3));
    assert_eq!(projection.node_count(), 2_000);
    assert!(projection.masked_count() > 0);
    let reference = bits(&projection, &Betweenness::compute(&projection));
    // The graph is not a trivial one: values that are no integers, on many nodes.
    let sequential = Betweenness::compute(&projection);
    let fractional = projection
        .node_indices()
        .filter_map(|ix| sequential.node(ix))
        .filter(|score| score.before_normalization.fract() != 0.0)
        .count();
    assert!(fractional > 100, "{fractional} fractional values");
    for threads in THREADS {
        let pool = pool(threads);
        for run in 0..2 {
            let betweenness = Betweenness::compute_in(&projection, &pool);
            assert_eq!(
                bits(&projection, &betweenness),
                reference,
                "{threads} threads, run {run}"
            );
        }
    }
}

/// The time of betweenness at 10,000 nodes and 40,000 edges, on 1, 4 and 8 threads. Run it
/// with `cargo test --release -p target-core -- --ignored --nocapture ten_thousand`.
#[test]
#[ignore = "a timing, not a property: run it in release"]
#[allow(clippy::disallowed_methods)] // A timing reads the clock; the crate itself never does.
fn ten_thousand_nodes_and_forty_thousand_edges_finish_in_seconds() {
    for (seed, count, edges) in [(2_000, 2_000, 8_000), (10_000, 10_000, 40_000)] {
        let projection = build(&large(seed, count, edges, 3));
        let mut reference = None;
        for threads in [1, 4, 8] {
            let pool = pool(threads);
            let start = std::time::Instant::now();
            let betweenness = Betweenness::compute_in(&projection, &pool);
            let elapsed = start.elapsed();
            println!(
                "{} nodes, {} pairs, {threads} threads: {elapsed:?}",
                projection.node_count(),
                projection.pairs().len()
            );
            let bits = bits(&projection, &betweenness);
            assert_eq!(*reference.get_or_insert_with(|| bits.clone()), bits);
            if count == 10_000 {
                assert!(elapsed.as_secs() < 30, "{elapsed:?}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Corners
// ---------------------------------------------------------------------------------------

fn services(names: &[&str], edges: &[(&str, &str)]) -> Projection {
    let id = |name: &str| format!("component:default/{name}");
    build(&content(
        names
            .iter()
            .map(|name| {
                let entity_type = if name.starts_with("lib") {
                    "library"
                } else {
                    "service"
                };
                node(&id(name), Some(entity_type))
            })
            .collect(),
        edges
            .iter()
            .map(|(source, target)| edge(&id(source), EdgeClass::Technical, &id(target)))
            .collect(),
    ))
}

fn node_score(projection: &Projection, betweenness: &Betweenness, name: &str) -> NodeScore {
    let ix = projection
        .index_of(&format!("component:default/{name}"))
        .expect("a node");
    betweenness.node(ix).expect("an unmasked node")
}

fn pair_score(
    projection: &Projection,
    betweenness: &Betweenness,
    source: &str,
    target: &str,
) -> PairScore {
    let ix = |name: &str| {
        projection
            .index_of(&format!("component:default/{name}"))
            .expect("a node")
    };
    let pair = projection
        .pair_between(ix(source), ix(target))
        .expect("a pair");
    betweenness.pair(pair).expect("a pair")
}

#[test]
fn nothing_is_normalized_when_n_is_at_most_two() {
    // Two unmasked nodes joined through a library: n is 2.
    let projection = services(&["a", "lib", "b"], &[("a", "lib"), ("lib", "b")]);
    let betweenness = Betweenness::compute(&projection);
    assert_eq!(betweenness.population(), 2);
    for (source, target) in [("a", "lib"), ("lib", "b")] {
        let score = pair_score(&projection, &betweenness, source, target);
        assert_eq!((score.before_normalization, score.value), (1.0, 1.0));
        assert_eq!(score.rank, None);
    }
    assert_eq!(betweenness.edge_population(), 0);
    assert_eq!(node_score(&projection, &betweenness, "a").value, 0.0);
}

#[test]
fn a_chain_of_three_is_normalized() {
    let projection = services(&["a", "b", "c"], &[("a", "b"), ("b", "c")]);
    let betweenness = Betweenness::compute(&projection);
    let b = node_score(&projection, &betweenness, "b");
    assert_eq!((b.before_normalization, b.value, b.rank), (1.0, 0.5, 1));
    assert_eq!(node_score(&projection, &betweenness, "a").rank, 2);
    let edge = pair_score(&projection, &betweenness, "a", "b");
    assert_eq!(edge.before_normalization, 2.0);
    assert_eq!(edge.value, round(2.0 / 6.0));
    assert_eq!(edge.rank, Some(1));
}

#[test]
fn a_masked_node_is_crossed_and_its_hop_counts() {
    // a → lib → c is as long as a → b → c: each carries half of the pair (a, c).
    let projection = services(
        &["a", "b", "c", "lib"],
        &[("a", "lib"), ("lib", "c"), ("a", "b"), ("b", "c")],
    );
    let betweenness = Betweenness::compute(&projection);
    assert_eq!(betweenness.population(), 3);
    assert_eq!(
        node_score(&projection, &betweenness, "b").before_normalization,
        0.5
    );
    // a → b carries the pair (a, b) and half of (a, c); a → lib only half of (a, c).
    assert_eq!(
        pair_score(&projection, &betweenness, "a", "b").before_normalization,
        1.5
    );
    assert_eq!(
        pair_score(&projection, &betweenness, "a", "lib").before_normalization,
        0.5
    );
    assert_eq!(
        pair_score(&projection, &betweenness, "lib", "c").before_normalization,
        0.5
    );
    assert_eq!(betweenness.edge_population(), 2);
}

#[test]
fn class_edges_between_the_same_two_nodes_count_once() {
    let id = |name: &str| format!("component:default/{name}");
    let nodes = || {
        ["a", "b", "c", "d"]
            .map(|name| node(&id(name), Some("service")))
            .to_vec()
    };
    let edges = |doubled: bool| {
        let mut edges = vec![
            edge(&id("a"), EdgeClass::Technical, &id("b")),
            edge(&id("a"), EdgeClass::Technical, &id("c")),
            edge(&id("b"), EdgeClass::Technical, &id("d")),
            edge(&id("c"), EdgeClass::Technical, &id("d")),
        ];
        if doubled {
            edges.push(edge(&id("a"), EdgeClass::Infrastructure, &id("b")));
        }
        edges
    };
    let single = build(&content(nodes(), edges(false)));
    let doubled = build(&content(nodes(), edges(true)));
    assert_eq!(doubled.edges().len(), single.edges().len() + 1);
    // A second class between a and b is no second chain: b and c still split evenly.
    assert_eq!(
        bits(&doubled, &Betweenness::compute(&doubled)),
        bits(&single, &Betweenness::compute(&single))
    );
    let betweenness = Betweenness::compute(&doubled);
    assert_eq!(
        node_score(&doubled, &betweenness, "b").before_normalization,
        0.5
    );
}

#[test]
fn an_empty_projection_has_no_value() {
    let projection = build(&content(Vec::new(), Vec::new()));
    let betweenness = Betweenness::compute(&projection);
    assert_eq!(betweenness.population(), 0);
    assert_eq!(betweenness.edge_population(), 0);
    assert_eq!(betweenness.node(NodeIx(0)), None);
    assert_eq!(betweenness.pair(PairIx(0)), None);
    assert_eq!(Betweenness::compute_in(&projection, &pool(4)), betweenness);
}

#[test]
fn a_value_is_rounded_to_twelve_significant_digits() {
    assert_eq!(round(1.0 / 3.0), 0.333_333_333_333);
    assert_eq!(round(2.0 / 3.0), 0.666_666_666_667);
    assert_eq!(round(123_456_789_012_345.0), 123_456_789_012_000.0);
    assert_eq!(round(0.1 + 0.2), 0.3);
    assert_eq!(round(0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(round(1.5), 1.5);
    assert_eq!(round(4.2e-17), 4.2e-17);
}

#[test]
fn values_that_differ_in_the_last_bits_tie() {
    let ranks = ranks(
        [
            Some(round(0.1 + 0.2)),
            None,
            Some(round(0.3)),
            Some(0.5),
            Some(0.0),
        ]
        .into_iter(),
    );
    assert_eq!(ranks, [Some(2), None, Some(2), Some(1), Some(4)]);
}
