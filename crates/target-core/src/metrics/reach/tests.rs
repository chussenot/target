//! The properties of fan-in, fan-out, blast radius, exposure and sharing on generated
//! catalogs, and the corners the fixtures do not hold.
//!
//! The catalogs come from the seeded generator of the projection tests. Each metric is held
//! to a definition computed the slow way: the transitive closure of D-simple as a matrix.

use std::collections::BTreeSet;

use super::*;
use crate::model::{Content, EdgeClass};
use crate::projection::tests::{
    Rng, SEEDS, attribute_edges, build, content, edge, generated, node,
};

/// A generated catalog whose nodes declare, or not, an owner, a system and a domain.
fn generated_with_attributes(rng: &mut Rng) -> Content {
    let mut content = generated(rng);
    for node in &mut content.nodes {
        if rng.chance(70) {
            node.owner = Some(format!("group:default/g{}", rng.below(2)));
        }
        if rng.chance(70) {
            let system = rng.below(3);
            node.system = Some(format!("system:default/s{system}"));
            if system > 0 {
                node.domain = Some("domain:default/d0".to_owned());
            }
        }
    }
    content
}

/// `closure[u][v]`: a chain of at least one edge of D-simple leads from `u` to `v`.
fn closure(projection: &Projection) -> Vec<Vec<bool>> {
    let count = projection.node_count();
    let mut reaches = vec![vec![false; count]; count];
    for pair in projection.pairs() {
        reaches[pair.source.0][pair.target.0] = true;
    }
    for through in 0..count {
        for from in 0..count {
            if reaches[from][through] {
                for to in 0..count {
                    if reaches[through][to] {
                        reaches[from][to] = true;
                    }
                }
            }
        }
    }
    reaches
}

/// `closure[u][v]`: a chain leads from `u` to `v` whose inner nodes are all masked, at least
/// one of them.
fn masked_closure(projection: &Projection) -> Vec<Vec<bool>> {
    let count = projection.node_count();
    let masked: Vec<usize> = projection.masked().map(|ix| ix.0).collect();
    let mut direct = vec![vec![false; count]; count];
    for pair in projection.pairs() {
        direct[pair.source.0][pair.target.0] = true;
    }
    // `among[a][b]`: from the masked node `a`, the masked node `b` is reached through masked
    // nodes only. Every masked node reaches itself.
    let mut among = vec![vec![false; count]; count];
    for &a in &masked {
        among[a][a] = true;
        for &b in &masked {
            among[a][b] |= direct[a][b];
        }
    }
    for &through in &masked {
        for &from in &masked {
            for &to in &masked {
                if among[from][through] && among[through][to] {
                    among[from][to] = true;
                }
            }
        }
    }
    let mut through_masked = vec![vec![false; count]; count];
    for from in 0..count {
        for &first in masked.iter().filter(|&&first| direct[from][first]) {
            for &last in masked.iter().filter(|&&last| among[first][last]) {
                for to in 0..count {
                    through_masked[from][to] |= direct[last][to];
                }
            }
        }
    }
    through_masked
}

fn targets(projection: &Projection) -> Vec<NodeIx> {
    projection
        .node_indices()
        .filter(|&ix| !projection.is_masked(ix))
        .collect()
}

#[test]
fn blast_radius_contains_the_direct_dependents() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = generated_with_attributes(&mut rng);
        let projection = build(&content);
        let attributes = Attributes::read(&projection, &content);
        let mut reach = Reach::new(&projection, &attributes);
        for v in targets(&projection) {
            let blast = reach.blast_radius(v).expect("an unmasked node").nodes;
            let fan_in = reach.fan_in(v).expect("an unmasked node");
            for dependent in fan_in.direct.iter().chain(&fan_in.via_excluded) {
                assert!(blast.contains(dependent), "seed {seed}: blast radius");
            }
            let exposure = reach.exposure(v).expect("an unmasked node").nodes;
            let fan_out = reach.fan_out(v).expect("an unmasked node");
            for requirement in fan_out.direct.iter().chain(&fan_out.via_excluded) {
                assert!(exposure.contains(requirement), "seed {seed}: exposure");
            }
        }
    }
}

#[test]
fn v_is_in_the_exposure_of_u_exactly_when_u_is_in_the_blast_radius_of_v() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = generated_with_attributes(&mut rng);
        let projection = build(&content);
        let attributes = Attributes::read(&projection, &content);
        let mut reach = Reach::new(&projection, &attributes);
        let targets = targets(&projection);
        let blast: Vec<Vec<NodeIx>> = targets
            .iter()
            .map(|&v| reach.blast_radius(v).expect("an unmasked node").nodes)
            .collect();
        let exposure: Vec<Vec<NodeIx>> = targets
            .iter()
            .map(|&u| reach.exposure(u).expect("an unmasked node").nodes)
            .collect();
        for (v_position, v) in targets.iter().enumerate() {
            for (u_position, u) in targets.iter().enumerate() {
                assert_eq!(
                    blast[v_position].contains(u),
                    exposure[u_position].contains(v),
                    "seed {seed}"
                );
            }
        }
    }
}

#[test]
fn masked_nodes_are_in_no_reported_set_but_paths_pass_through_them() {
    let mut crossed = 0;
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = generated_with_attributes(&mut rng);
        let projection = build(&content);
        let attributes = Attributes::read(&projection, &content);
        let mut reach = Reach::new(&projection, &attributes);
        let reaches = closure(&projection);
        let through_masked = masked_closure(&projection);

        for ix in projection.node_indices() {
            if projection.is_masked(ix) {
                assert_eq!(reach.fan_in(ix), None, "seed {seed}");
                assert_eq!(reach.fan_out(ix), None, "seed {seed}");
                assert_eq!(reach.blast_radius(ix), None, "seed {seed}");
                assert_eq!(reach.exposure(ix), None, "seed {seed}");
                assert_eq!(reach.sharing(ix), None, "seed {seed}");
                continue;
            }
            let unmasked: Vec<NodeIx> = targets(&projection)
                .into_iter()
                .filter(|&other| other != ix)
                .collect();
            let others = || unmasked.iter().copied();

            // The sets are what the closure of the whole of D gives, masked nodes crossed,
            // less the masked nodes.
            let blast = reach.blast_radius(ix).expect("an unmasked node");
            let expected: Vec<NodeIx> = others().filter(|u| reaches[u.0][ix.0]).collect();
            assert_eq!(blast.nodes, expected, "seed {seed}: blast radius");
            let exposure = reach.exposure(ix).expect("an unmasked node");
            let expected: Vec<NodeIx> = others().filter(|v| reaches[ix.0][v.0]).collect();
            assert_eq!(exposure.nodes, expected, "seed {seed}: exposure");

            let fan_in = reach.fan_in(ix).expect("an unmasked node");
            let direct: Vec<NodeIx> = others()
                .filter(|&u| projection.pair_between(u, ix).is_some())
                .collect();
            let via: Vec<NodeIx> = others()
                .filter(|u| through_masked[u.0][ix.0] && !direct.contains(u))
                .collect();
            assert_eq!(fan_in.direct, direct, "seed {seed}: fan-in");
            assert_eq!(fan_in.via_excluded, via, "seed {seed}: fan-in");
            crossed += via.len();

            let fan_out = reach.fan_out(ix).expect("an unmasked node");
            let direct: Vec<NodeIx> = others()
                .filter(|&v| projection.pair_between(ix, v).is_some())
                .collect();
            let via: Vec<NodeIx> = others()
                .filter(|v| through_masked[ix.0][v.0] && !direct.contains(v))
                .collect();
            assert_eq!(fan_out.direct, direct, "seed {seed}: fan-out");
            assert_eq!(fan_out.via_excluded, via, "seed {seed}: fan-out");

            // No masked node anywhere, and no node twice.
            for set in [
                &blast.nodes,
                &blast.through_multi_provider_api,
                &exposure.nodes,
                &fan_in.direct,
                &fan_in.via_excluded,
                &fan_out.direct,
                &fan_out.via_excluded,
            ] {
                assert!(set.iter().all(|&node| !projection.is_masked(node)));
                assert!(set.windows(2).all(|pair| pair[0] < pair[1]), "seed {seed}");
                assert!(!set.contains(&ix), "seed {seed}");
            }
        }
    }
    assert!(crossed > 0, "the generator joins nodes through libraries");
}

#[test]
fn counts_and_sharing_are_those_of_the_attributes_of_the_set() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = generated_with_attributes(&mut rng);
        let projection = build(&content);
        let attributes = Attributes::read(&projection, &content);
        let mut reach = Reach::new(&projection, &attributes);
        let declared = |ix: NodeIx| {
            content
                .nodes
                .iter()
                .find(|node| node.id == projection.node(ix).id)
                .expect("a node of the content")
        };
        for ix in targets(&projection) {
            let blast = reach.blast_radius(ix).expect("an unmasked node");
            let breakdown = &blast.breakdown;
            assert_eq!(breakdown.by_kind.values().sum::<usize>(), blast.nodes.len());
            let with_system = blast
                .nodes
                .iter()
                .filter(|&&node| declared(node).system.is_some())
                .count();
            assert_eq!(breakdown.by_system.values().sum::<usize>(), with_system);
            for (system, &count) in &breakdown.by_system {
                let members = blast
                    .nodes
                    .iter()
                    .filter(|&&node| declared(node).system.as_ref() == Some(system))
                    .count();
                assert_eq!(count, members, "seed {seed}");
            }
            for &api in &blast.through_multi_provider_api {
                assert!(projection.declared_providers(api).len() > 1);
            }
            let multi = blast
                .nodes
                .iter()
                .filter(|&&node| projection.is_multi_provider_api(node))
                .count();
            assert_eq!(blast.through_multi_provider_api.len(), multi, "seed {seed}");

            let sharing = reach.sharing(ix).expect("an unmasked node");
            let fan_in = reach.fan_in(ix).expect("an unmasked node");
            for (spread, dependents) in [
                (&sharing.direct, &fan_in.direct),
                (&sharing.transitive, &blast.nodes),
            ] {
                let owners: BTreeSet<&String> = dependents
                    .iter()
                    .filter_map(|&node| declared(node).owner.as_ref())
                    .collect();
                assert_eq!(spread.owners.ids.iter().collect::<BTreeSet<_>>(), owners);
                assert_eq!(
                    spread.owners.undeclared,
                    dependents
                        .iter()
                        .filter(|&&node| declared(node).owner.is_none())
                        .count()
                );
                let systems: BTreeSet<&String> = dependents
                    .iter()
                    .filter_map(|&node| declared(node).system.as_ref())
                    .collect();
                assert_eq!(spread.systems.ids.iter().collect::<BTreeSet<_>>(), systems);
                let domains: BTreeSet<&String> = dependents
                    .iter()
                    .filter_map(|&node| declared(node).domain.as_ref())
                    .collect();
                assert_eq!(spread.domains.ids.iter().collect::<BTreeSet<_>>(), domains);
            }
        }
    }
}

#[test]
fn ownership_and_containment_edges_and_the_order_of_the_content_change_no_metric() {
    fn all(content: &Content) -> Vec<(String, Fan, Fan, BlastRadius, Exposure, Sharing)> {
        let projection = build(content);
        let attributes = Attributes::read(&projection, content);
        let mut reach = Reach::new(&projection, &attributes);
        targets(&projection)
            .into_iter()
            .map(|ix| {
                (
                    projection.node(ix).id.clone(),
                    reach.fan_in(ix).expect("an unmasked node"),
                    reach.fan_out(ix).expect("an unmasked node"),
                    reach.blast_radius(ix).expect("an unmasked node"),
                    reach.exposure(ix).expect("an unmasked node"),
                    reach.sharing(ix).expect("an unmasked node"),
                )
            })
            .collect()
    }
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let bare = generated_with_attributes(&mut rng);
        let expected = all(&bare);
        let mut with = bare.clone();
        with.edges.extend(attribute_edges(&mut rng, &bare));
        rng.shuffle(&mut with.nodes);
        rng.shuffle(&mut with.edges);
        assert_eq!(all(&with), expected, "seed {seed}");
    }
}

#[test]
fn a_reused_buffer_gives_what_a_new_one_gives() {
    for seed in SEEDS.take(40) {
        let mut rng = Rng(seed);
        let content = generated_with_attributes(&mut rng);
        let projection = build(&content);
        let attributes = Attributes::read(&projection, &content);
        let mut reused = Reach::new(&projection, &attributes);
        // The marks are about to wrap: the buffer is cleared and the answers are the same.
        reused.round = u32::MAX - 3;
        for ix in targets(&projection) {
            let mut fresh = Reach::new(&projection, &attributes);
            assert_eq!(reused.blast_radius(ix), fresh.blast_radius(ix));
            assert_eq!(reused.fan_in(ix), fresh.fan_in(ix), "seed {seed}");
            assert_eq!(reused.exposure(ix), fresh.exposure(ix), "seed {seed}");
            assert_eq!(reused.fan_out(ix), fresh.fan_out(ix), "seed {seed}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// Corners
// ---------------------------------------------------------------------------------------

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

#[test]
fn a_chain_of_two_libraries_is_crossed_and_reported_once() {
    // a → l1 → l2 → b, a → l2, and l2 → a: `a` is not its own neighbour.
    let [a, b, l1, l2] = ["a", "b", "l1", "l2"].map(component);
    let content = content(
        vec![
            node(&a, Some("service")),
            node(&b, Some("service")),
            node(&l1, Some("library")),
            node(&l2, Some("library")),
        ],
        vec![
            edge(&a, EdgeClass::Technical, &l1),
            edge(&l1, EdgeClass::Technical, &l2),
            edge(&a, EdgeClass::Technical, &l2),
            edge(&l2, EdgeClass::Technical, &b),
            edge(&l2, EdgeClass::Technical, &a),
        ],
    );
    let projection = build(&content);
    let attributes = Attributes::read(&projection, &content);
    let mut reach = Reach::new(&projection, &attributes);
    let ix = |id: &str| projection.index_of(id).expect("a node");

    let fan_out = reach.fan_out(ix(&a)).expect("an unmasked node");
    assert!(fan_out.direct.is_empty());
    assert_eq!(fan_out.via_excluded, [ix(&b)]);
    let fan_in = reach.fan_in(ix(&b)).expect("an unmasked node");
    assert!(fan_in.direct.is_empty());
    assert_eq!(fan_in.via_excluded, [ix(&a)]);
    assert_eq!(reach.fan_in(ix(&a)), Some(Fan::default()));

    assert_eq!(
        reach.exposure(ix(&a)).expect("an unmasked node").nodes,
        [ix(&b)]
    );
    assert_eq!(
        reach.blast_radius(ix(&b)).expect("an unmasked node").nodes,
        [ix(&a)]
    );
    assert!(
        reach
            .blast_radius(ix(&a))
            .expect("an unmasked node")
            .nodes
            .is_empty()
    );
}

#[test]
fn a_chain_through_an_unmasked_node_is_not_via_excluded() {
    // a → lib → mid → lib2 → b: `b` is two masked chains away, with `mid` between them.
    let [a, b, lib, lib2, mid] = ["a", "b", "lib", "lib2", "mid"].map(component);
    let content = content(
        vec![
            node(&a, None),
            node(&b, None),
            node(&lib, Some("library")),
            node(&lib2, Some("library")),
            node(&mid, None),
        ],
        vec![
            edge(&a, EdgeClass::Technical, &lib),
            edge(&lib, EdgeClass::Technical, &mid),
            edge(&mid, EdgeClass::Technical, &lib2),
            edge(&lib2, EdgeClass::Technical, &b),
        ],
    );
    let projection = build(&content);
    let attributes = Attributes::read(&projection, &content);
    let mut reach = Reach::new(&projection, &attributes);
    let ix = |id: &str| projection.index_of(id).expect("a node");
    assert_eq!(
        reach
            .fan_out(ix(&a))
            .expect("an unmasked node")
            .via_excluded,
        [ix(&mid)]
    );
    assert_eq!(
        reach.exposure(ix(&a)).expect("an unmasked node").nodes,
        [ix(&b), ix(&mid)]
    );
}

#[test]
fn a_node_of_a_cycle_is_not_in_its_own_sets() {
    let [a, b] = ["a", "b"].map(component);
    let content = content(
        vec![node(&a, None), node(&b, None)],
        vec![
            edge(&a, EdgeClass::Technical, &b),
            edge(&b, EdgeClass::Technical, &a),
        ],
    );
    let projection = build(&content);
    let attributes = Attributes::read(&projection, &content);
    let mut reach = Reach::new(&projection, &attributes);
    let ix = |id: &str| projection.index_of(id).expect("a node");
    assert_eq!(
        reach.blast_radius(ix(&a)).expect("an unmasked node").nodes,
        [ix(&b)]
    );
    assert_eq!(
        reach.exposure(ix(&a)).expect("an unmasked node").nodes,
        [ix(&b)]
    );
}

#[test]
fn an_index_outside_the_projection_has_no_metric() {
    let content = content(vec![node(&component("a"), None)], Vec::new());
    let projection = build(&content);
    let attributes = Attributes::read(&projection, &content);
    let mut reach = Reach::new(&projection, &attributes);
    assert_eq!(reach.fan_in(NodeIx(1)), None);
    assert_eq!(reach.blast_radius(NodeIx(7)), None);
    assert_eq!(reach.exposure(NodeIx(7)), None);
    assert_eq!(reach.sharing(NodeIx(7)), None);
    assert_eq!(attributes.owner(NodeIx(7)), None);
    assert_eq!(reach.blast_radius(NodeIx(0)), Some(BlastRadius::default()));
}

/// A chain far deeper than a recursion could follow: every traversal is a loop.
#[test]
fn a_deep_chain_is_walked_without_recursion() {
    const DEPTH: usize = 100_000;
    let id = |position: usize| format!("component:default/n{position:06}");
    let nodes = (0..DEPTH)
        .map(|position| node(&id(position), None))
        .collect();
    let edges = (1..DEPTH)
        .map(|position| edge(&id(position - 1), EdgeClass::Technical, &id(position)))
        .collect();
    let content = content(nodes, edges);
    let projection = build(&content);
    let attributes = Attributes::read(&projection, &content);
    let mut reach = Reach::new(&projection, &attributes);

    let (first, last) = (NodeIx(0), NodeIx(DEPTH - 1));
    let blast = reach.blast_radius(last).expect("an unmasked node");
    assert_eq!(blast.nodes.len(), DEPTH - 1);
    assert_eq!(blast.breakdown.by_kind[&NodeKind::Component], DEPTH - 1);
    let exposure = reach.exposure(first).expect("an unmasked node");
    assert_eq!(exposure.nodes.len(), DEPTH - 1);
    assert!(
        reach
            .blast_radius(first)
            .expect("an unmasked node")
            .nodes
            .is_empty()
    );
    let middle = NodeIx(DEPTH / 2);
    assert_eq!(
        reach
            .blast_radius(middle)
            .expect("an unmasked node")
            .nodes
            .len(),
        DEPTH / 2
    );
    assert_eq!(
        reach.fan_in(middle).expect("an unmasked node").direct,
        [NodeIx(DEPTH / 2 - 1)]
    );
}
