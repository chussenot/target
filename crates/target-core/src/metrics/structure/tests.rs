//! The properties of depth, cycles, islands, articulation points and bridges on generated
//! catalogs, the cases of `docs/explanation/decisions/0015-coupling-labels.md`, and the corners the fixtures
//! do not hold.
//!
//! The catalogs come from the seeded generator of the projection tests. Each result is held
//! to its definition computed the slow way: a transitive closure for the components, and
//! one removal after the other for the articulation points and the bridges.

use std::collections::BTreeSet;

use super::*;
use crate::model::{Content, EdgeClass};
use crate::projection::tests::{
    Rng, SEEDS, attribute_edges, build, content, edge, generated, node,
};

/// `closure[u][v]`: `u` is `v`, or a chain of D-simple leads from `u` to `v`.
fn closure(projection: &Projection) -> Vec<Vec<bool>> {
    let count = projection.node_count();
    let mut reaches = vec![vec![false; count]; count];
    for (ix, row) in reaches.iter_mut().enumerate() {
        row[ix] = true;
    }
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

/// The classes of mutual reachability, each in order, in the order of their smallest member.
fn classes(projection: &Projection) -> Vec<Vec<NodeIx>> {
    let reaches = closure(projection);
    let mut placed = BTreeSet::new();
    let mut classes = Vec::new();
    for ix in projection.node_indices() {
        if placed.contains(&ix) {
            continue;
        }
        let members: Vec<NodeIx> = projection
            .node_indices()
            .filter(|other| reaches[ix.0][other.0] && reaches[other.0][ix.0])
            .collect();
        placed.extend(members.iter().copied());
        classes.push(members);
    }
    classes
}

/// The sizes, ascending, of the pieces of U that hold the nodes of `members` once a node or
/// an edge is removed.
fn pieces(
    projection: &Projection,
    members: &[NodeIx],
    without_node: Option<NodeIx>,
    without_link: Option<LinkIx>,
) -> Vec<usize> {
    let mut seen: BTreeSet<NodeIx> = without_node.into_iter().collect();
    let mut sizes = Vec::new();
    for &start in members {
        if !seen.insert(start) {
            continue;
        }
        let mut stack = vec![start];
        let mut size = 0;
        while let Some(node) = stack.pop() {
            size += 1;
            for (&next, &link) in projection
                .neighbours(node)
                .iter()
                .zip(projection.incident(node))
            {
                if Some(link) != without_link && seen.insert(next) {
                    stack.push(next);
                }
            }
        }
        sizes.push(size);
    }
    sizes.sort_unstable();
    sizes
}

fn island_members(structure: &Structure, ix: NodeIx) -> &[NodeIx] {
    let position = structure.island_of(ix).expect("a node of the projection");
    &structure.islands()[position].members
}

fn separated(pieces: &[usize]) -> usize {
    pieces.iter().sum::<usize>() - pieces.iter().max().copied().unwrap_or(0)
}

// ---------------------------------------------------------------------------------------
// Properties
// ---------------------------------------------------------------------------------------

#[test]
fn removing_a_reported_bridge_disconnects_its_island() {
    let mut bridges = 0;
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let projection = build(&generated(&mut rng));
        let structure = Structure::compute(&projection);
        for position in 0..projection.links().len() {
            let link = LinkIx(position);
            let members = island_members(&structure, projection.link(link).a);
            let whole = pieces(&projection, members, None, None);
            assert_eq!(
                whole,
                [members.len()],
                "seed {seed}: an island is one piece"
            );
            let left = pieces(&projection, members, None, Some(link));
            let reported = structure
                .bridges()
                .iter()
                .find(|bridge| bridge.link == link);
            match reported {
                Some(bridge) => {
                    bridges += 1;
                    assert_eq!(left.len(), 2, "seed {seed}: the island is disconnected");
                    assert_eq!(bridge.pieces.to_vec(), left, "seed {seed}");
                    assert_eq!(bridge.separated, separated(&left), "seed {seed}");
                }
                None => assert_eq!(left, whole, "seed {seed}: no bridge is missed"),
            }
        }
        assert!(
            structure
                .bridges()
                .windows(2)
                .all(|pair| pair[0].link < pair[1].link),
            "seed {seed}"
        );
    }
    assert!(bridges > 0, "the generator gives bridges");
}

#[test]
fn removing_a_node_that_is_not_an_articulation_point_does_not_disconnect_its_island() {
    let (mut points, mut others) = (0, 0);
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let projection = build(&generated(&mut rng));
        let structure = Structure::compute(&projection);
        for ix in projection.node_indices() {
            let members = island_members(&structure, ix);
            let left = pieces(&projection, members, Some(ix), None);
            let reported = structure
                .articulation_points()
                .iter()
                .find(|point| point.node == ix);
            match reported {
                Some(point) => {
                    points += 1;
                    assert!(left.len() > 1, "seed {seed}: the island is disconnected");
                    assert_eq!(point.pieces, left, "seed {seed}");
                    assert_eq!(point.separated, separated(&left), "seed {seed}");
                }
                None => {
                    others += 1;
                    assert!(
                        left.len() <= 1,
                        "seed {seed}: the island stays in one piece"
                    );
                    assert_eq!(left.iter().sum::<usize>(), members.len() - 1);
                }
            }
        }
        assert!(
            structure
                .articulation_points()
                .windows(2)
                .all(|pair| pair[0].node < pair[1].node),
            "seed {seed}"
        );
    }
    assert!(points > 0 && others > 0, "the generator gives both");
}

#[test]
fn every_node_of_a_cycle_reaches_every_other() {
    let (mut reported, mut kept_out) = (0, 0);
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let projection = build(&generated(&mut rng));
        let structure = Structure::compute(&projection);
        let reaches = closure(&projection);
        for cycle in structure.cycles() {
            reported += 1;
            assert!(cycle.members.len() > 1, "seed {seed}");
            for &one in &cycle.members {
                for &other in &cycle.members {
                    assert!(reaches[one.0][other.0], "seed {seed}");
                }
            }
            assert_eq!(
                cycle.through_multi_provider_api,
                cycle
                    .members
                    .iter()
                    .any(|&member| projection.declared_providers(member).len() > 1),
                "seed {seed}"
            );
        }

        // No pair of mutually reachable nodes is left out: the cycles and the components
        // ADR 0014 keeps out are every class of more than one node, each once.
        let mut found: Vec<Vec<NodeIx>> = structure
            .cycles()
            .iter()
            .map(|cycle| cycle.members.clone())
            .chain(structure.self_consumptions().iter().cloned())
            .collect();
        found.sort_unstable();
        let expected: Vec<Vec<NodeIx>> = classes(&projection)
            .into_iter()
            .filter(|members| members.len() > 1)
            .collect();
        assert_eq!(found, expected, "seed {seed}");
        assert!(
            structure
                .cycles()
                .windows(2)
                .all(|pair| pair[0].members < pair[1].members)
        );

        // What is kept out is one Component and APIs it provides, and nothing else is.
        let is_kept_out = |members: &[NodeIx]| {
            let components: Vec<NodeIx> = members
                .iter()
                .copied()
                .filter(|&member| projection.node(member).kind == NodeKind::Component)
                .collect();
            components.len() == 1
                && members.iter().all(|&member| {
                    member == components[0]
                        || (projection.node(member).kind == NodeKind::Api
                            && projection
                                .declared_providers(member)
                                .contains(&projection.node(components[0]).id))
                })
        };
        for members in structure.self_consumptions() {
            kept_out += 1;
            assert!(is_kept_out(members), "seed {seed}");
        }
        for cycle in structure.cycles() {
            assert!(!is_kept_out(&cycle.members), "seed {seed}");
        }
    }
    assert!(reported > 0 && kept_out > 0, "the generator gives both");
}

#[test]
fn depth_is_the_longest_chain_of_the_condensation() {
    let mut deepest = 0;
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let projection = build(&generated(&mut rng));
        let structure = Structure::compute(&projection);
        let classes = classes(&projection);
        let mut home = vec![0; projection.node_count()];
        for (position, members) in classes.iter().enumerate() {
            for member in members {
                home[member.0] = position;
            }
        }
        // The longest chains by relaxation until nothing moves: no order is assumed.
        let mut above = vec![0_usize; classes.len()];
        let mut below = vec![0_usize; classes.len()];
        loop {
            let mut moved = false;
            for pair in projection.pairs() {
                let (source, target) = (home[pair.source.0], home[pair.target.0]);
                if source == target {
                    continue;
                }
                if below[source] < below[target] + 1 {
                    below[source] = below[target] + 1;
                    moved = true;
                }
                if above[target] < above[source] + 1 {
                    above[target] = above[source] + 1;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        for ix in projection.node_indices() {
            let expected = Depth {
                above: above[home[ix.0]],
                below: below[home[ix.0]],
            };
            if projection.is_masked(ix) {
                assert_eq!(structure.depth(ix), None, "seed {seed}");
            } else {
                assert_eq!(structure.depth(ix), Some(expected), "seed {seed}");
                deepest = deepest.max(expected.below);
            }
        }
    }
    assert!(deepest > 2, "the generator gives chains");
}

#[test]
fn islands_are_the_parts_u_joins_by_size_then_smallest_member() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let projection = build(&generated(&mut rng));
        let structure = Structure::compute(&projection);
        let mut seen = BTreeSet::new();
        for (position, island) in structure.islands().iter().enumerate() {
            assert!(!island.members.is_empty());
            assert!(island.members.windows(2).all(|pair| pair[0] < pair[1]));
            assert_eq!(
                pieces(&projection, &island.members, None, None),
                [island.members.len()],
                "seed {seed}: one piece"
            );
            for &member in &island.members {
                assert!(seen.insert(member), "seed {seed}: in one island only");
                assert_eq!(structure.island_of(member), Some(position));
                for &next in projection.neighbours(member) {
                    assert!(island.members.contains(&next), "seed {seed}: closed");
                }
            }
        }
        assert_eq!(seen.len(), projection.node_count(), "seed {seed}");
        assert!(
            structure.islands().windows(2).all(|pair| {
                let key =
                    |island: &Island| (std::cmp::Reverse(island.members.len()), island.members[0]);
                key(&pair[0]) < key(&pair[1])
            }),
            "seed {seed}"
        );
    }
}

#[test]
fn ownership_and_containment_edges_and_the_order_of_the_content_change_nothing() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let bare = generated(&mut rng);
        let expected = Structure::compute(&build(&bare));
        let mut with = bare.clone();
        with.edges.extend(attribute_edges(&mut rng, &bare));
        rng.shuffle(&mut with.nodes);
        rng.shuffle(&mut with.edges);
        assert_eq!(Structure::compute(&build(&with)), expected, "seed {seed}");
    }
}

// ---------------------------------------------------------------------------------------
// The cases of ADR 0015
// ---------------------------------------------------------------------------------------

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

/// Services joined by the given `dependsOn` pairs.
fn services(edges: &[(String, String)]) -> Content {
    let names: BTreeSet<&String> = edges.iter().flat_map(|(a, b)| [a, b]).collect();
    content(
        names
            .into_iter()
            .map(|id| node(id, Some("service")))
            .collect(),
        edges
            .iter()
            .map(|(source, target)| edge(source, EdgeClass::Technical, target))
            .collect(),
    )
}

fn point<'a>(structure: &'a Structure, projection: &Projection, id: &str) -> &'a ArticulationPoint {
    let ix = projection.index_of(id).expect("a node");
    structure
        .articulation_points()
        .iter()
        .find(|point| point.node == ix)
        .unwrap_or_else(|| panic!("{id} is an articulation point"))
}

#[test]
fn a_node_with_one_leaf_neighbor_separates_one() {
    // A triangle with a leaf on `a`.
    let [a, b, c, leaf] = ["a", "b", "c", "leaf"].map(component);
    let projection = build(&services(&[
        (a.clone(), b.clone()),
        (b, c.clone()),
        (c, a.clone()),
        (leaf, a.clone()),
    ]));
    let structure = Structure::compute(&projection);
    assert_eq!(structure.articulation_points().len(), 1);
    let found = point(&structure, &projection, &a);
    assert_eq!(
        (found.pieces.as_slice(), found.separated),
        ([1, 2].as_slice(), 1)
    );
    assert_eq!(structure.bridges().len(), 1);
    assert_eq!(structure.bridges()[0].pieces, [1, 3]);
    assert_eq!(structure.bridges()[0].separated, 1);
}

#[test]
fn the_middle_of_a_seven_node_chain_separates_three() {
    let id = |position: usize| component(&format!("n{position}"));
    let edges: Vec<_> = (1..7)
        .map(|position| (id(position - 1), id(position)))
        .collect();
    let projection = build(&services(&edges));
    let structure = Structure::compute(&projection);
    let middle = point(&structure, &projection, &id(3));
    assert_eq!(
        (middle.pieces.as_slice(), middle.separated),
        ([3, 3].as_slice(), 3)
    );
    assert_eq!(structure.articulation_points().len(), 5);
    assert_eq!(structure.bridges().len(), 6);
}

#[test]
fn the_link_between_clusters_of_six_and_forty_separates_six() {
    // Two rings, joined by one edge.
    let ring = |prefix: &str, size: usize| -> Vec<(String, String)> {
        let id = |position: usize| component(&format!("{prefix}{:02}", position % size));
        (0..size)
            .map(|position| (id(position), id(position + 1)))
            .collect()
    };
    let mut edges = ring("small", 6);
    edges.extend(ring("wide", 40));
    edges.push((component("small00"), component("wide00")));
    let projection = build(&services(&edges));
    let structure = Structure::compute(&projection);

    assert_eq!(structure.bridges().len(), 1);
    let bridge = &structure.bridges()[0];
    assert_eq!((bridge.pieces, bridge.separated), ([6, 40], 6));
    let link = projection.link(bridge.link);
    assert_eq!(
        [&projection.node(link.a).id, &projection.node(link.b).id],
        [&component("small00"), &component("wide00")]
    );
    assert_eq!(structure.articulation_points().len(), 2);
    let small = point(&structure, &projection, &component("small00"));
    assert_eq!(
        (small.pieces.as_slice(), small.separated),
        ([5, 40].as_slice(), 5)
    );
    let wide = point(&structure, &projection, &component("wide00"));
    assert_eq!(
        (wide.pieces.as_slice(), wide.separated),
        ([6, 39].as_slice(), 6)
    );
}

#[test]
fn a_database_shared_by_fifty_two_node_groups_separates_ninety_eight() {
    let db = "resource:default/db".to_owned();
    let mut nodes = vec![node(&db, Some("database"))];
    let mut edges = Vec::new();
    for group in 0..50 {
        let (front, back) = (
            component(&format!("front{group:02}")),
            component(&format!("back{group:02}")),
        );
        nodes.push(node(&front, None));
        nodes.push(node(&back, None));
        edges.push(edge(&front, EdgeClass::Technical, &back));
        edges.push(edge(&back, EdgeClass::Infrastructure, &db));
    }
    // Another island, which never counts.
    nodes.push(node(&component("far1"), None));
    nodes.push(node(&component("far2"), None));
    edges.push(edge(
        &component("far1"),
        EdgeClass::Technical,
        &component("far2"),
    ));
    let projection = build(&content(nodes, edges));
    let structure = Structure::compute(&projection);

    let found = point(&structure, &projection, &db);
    assert_eq!(found.pieces, vec![2; 50]);
    assert_eq!(found.separated, 98);
    assert_eq!(structure.islands()[0].members.len(), 101);
    assert_eq!(structure.islands()[1].members.len(), 2);
}

// ---------------------------------------------------------------------------------------
// Corners
// ---------------------------------------------------------------------------------------

#[test]
fn opposite_edges_are_one_bridge_with_both_d_edges() {
    let [a, b] = ["a", "b"].map(component);
    let projection = build(&services(&[(a.clone(), b.clone()), (b.clone(), a.clone())]));
    let structure = Structure::compute(&projection);
    assert_eq!(structure.bridges().len(), 1);
    let bridge = &structure.bridges()[0];
    assert_eq!((bridge.pieces, bridge.separated), ([1, 1], 1));
    assert_eq!(
        projection.link_edge_ids(bridge.link),
        [format!("{a} technical {b}"), format!("{b} technical {a}")]
    );
    assert!(structure.articulation_points().is_empty());
    // And the two are a cycle: two Components.
    assert_eq!(structure.cycles().len(), 1);
    assert!(!structure.cycles()[0].through_multi_provider_api);
    assert!(structure.self_consumptions().is_empty());
}

#[test]
fn a_cycle_through_a_multi_provider_api_and_two_components_is_reported_with_the_note() {
    // api → p1, api → p2, p1 → api, p2 → api: two Components in one component.
    let (api, p1, p2) = ("api:default/a", component("p1"), component("p2"));
    let projection = build(&content(
        vec![node(api, None), node(&p1, None), node(&p2, None)],
        vec![
            edge(api, EdgeClass::ApiProvision, &p1),
            edge(api, EdgeClass::ApiProvision, &p2),
            edge(&p1, EdgeClass::ApiConsumption, api),
            edge(&p2, EdgeClass::Technical, api),
        ],
    ));
    let structure = Structure::compute(&projection);
    assert_eq!(structure.cycles().len(), 1);
    assert_eq!(structure.cycles()[0].members.len(), 3);
    assert!(structure.cycles()[0].through_multi_provider_api);
    assert!(structure.self_consumptions().is_empty());
}

#[test]
fn one_component_and_an_api_it_does_not_provide_are_a_cycle() {
    // svc → a by a consumption, and a → svc by a `dependsOn` of the API: nothing says that
    // `svc` provides `a`.
    let (api, svc) = ("api:default/a", component("svc"));
    let projection = build(&content(
        vec![node(api, None), node(&svc, None)],
        vec![
            edge(&svc, EdgeClass::ApiConsumption, api),
            edge(api, EdgeClass::Technical, &svc),
        ],
    ));
    let structure = Structure::compute(&projection);
    assert_eq!(structure.cycles().len(), 1);
    assert!(structure.self_consumptions().is_empty());
}

#[test]
fn a_masked_node_is_a_member_of_a_cycle_and_has_no_depth() {
    let [a, lib, top] = ["a", "lib", "top"].map(component);
    let projection = build(&content(
        vec![
            node(&a, None),
            node(&lib, Some("library")),
            node(&top, None),
        ],
        vec![
            edge(&top, EdgeClass::Technical, &a),
            edge(&a, EdgeClass::Technical, &lib),
            edge(&lib, EdgeClass::Technical, &a),
        ],
    ));
    let structure = Structure::compute(&projection);
    let ix = |id: &str| projection.index_of(id).expect("a node");
    assert_eq!(structure.cycles().len(), 1);
    assert_eq!(structure.cycles()[0].members, [ix(&a), ix(&lib)]);
    assert!(projection.is_masked(ix(&lib)));
    assert_eq!(structure.depth(ix(&lib)), None);
    assert_eq!(structure.depth(ix(&a)), Some(Depth { above: 1, below: 0 }));
    assert_eq!(
        structure.depth(ix(&top)),
        Some(Depth { above: 0, below: 1 })
    );
    assert_eq!(structure.depth(NodeIx(9)), None);
    assert_eq!(structure.island_of(NodeIx(9)), None);
}

#[test]
fn an_empty_projection_has_no_structure() {
    let structure = Structure::compute(&build(&content(Vec::new(), Vec::new())));
    assert!(structure.cycles().is_empty());
    assert!(structure.islands().is_empty());
    assert!(structure.articulation_points().is_empty());
    assert!(structure.bridges().is_empty());
}

// ---------------------------------------------------------------------------------------
// Depth of the graph: no pass is a recursion
// ---------------------------------------------------------------------------------------

const DEEP: usize = 100_000;

fn deep(closed: bool) -> Projection {
    let id = |position: usize| format!("component:default/n{position:06}");
    let nodes = (0..DEEP)
        .map(|position| node(&id(position), None))
        .collect();
    let mut edges: Vec<_> = (1..DEEP)
        .map(|position| edge(&id(position - 1), EdgeClass::Technical, &id(position)))
        .collect();
    if closed {
        edges.push(edge(&id(DEEP - 1), EdgeClass::Technical, &id(0)));
    }
    build(&content(nodes, edges))
}

#[test]
fn a_deep_chain_is_walked_without_recursion() {
    let structure = Structure::compute(&deep(false));
    assert_eq!(
        structure.depth(NodeIx(0)),
        Some(Depth {
            above: 0,
            below: DEEP - 1
        })
    );
    assert_eq!(
        structure.depth(NodeIx(DEEP - 1)),
        Some(Depth {
            above: DEEP - 1,
            below: 0
        })
    );
    assert!(structure.cycles().is_empty());
    assert_eq!(structure.islands().len(), 1);
    assert_eq!(structure.islands()[0].members.len(), DEEP);
    // Every inner node is an articulation point and every edge a bridge.
    assert_eq!(structure.articulation_points().len(), DEEP - 2);
    assert_eq!(structure.bridges().len(), DEEP - 1);
    let middle = &structure.articulation_points()[DEEP / 2 - 1];
    assert_eq!(middle.node, NodeIx(DEEP / 2));
    assert_eq!(middle.pieces, [DEEP / 2 - 1, DEEP / 2]);
    assert_eq!(middle.separated, DEEP / 2 - 1);
    assert_eq!(structure.bridges()[0].pieces, [1, DEEP - 1]);
}

#[test]
fn a_deep_ring_is_one_cycle_walked_without_recursion() {
    let structure = Structure::compute(&deep(true));
    assert_eq!(structure.cycles().len(), 1);
    assert_eq!(structure.cycles()[0].members.len(), DEEP);
    assert_eq!(structure.depth(NodeIx(DEEP / 2)), Some(Depth::default()));
    assert!(structure.articulation_points().is_empty());
    assert!(structure.bridges().is_empty());
}
