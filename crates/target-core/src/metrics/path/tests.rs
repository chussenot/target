//! The properties of the shortest dependency path on generated catalogs, and the corners
//! the fixtures do not hold.
//!
//! The catalogs come from the seeded generator of the projection tests. The path is held to
//! its definition computed the slow way, on the ids and not on the indices: for each
//! length in turn, the smallest sequence of ids among the walks of that length to every
//! node.

use super::*;
use crate::model::EdgeClass;
use crate::projection::tests::{Rng, SEEDS, build, content, edge, generated, node};

/// The shortest path from `from` to `to` that is smallest when its ids are compared in
/// order, as ids.
fn by_definition(projection: &Projection, from: NodeIx, to: NodeIx) -> Option<Vec<String>> {
    let count = projection.node_count();
    let id = |ix: usize| projection.node(NodeIx(ix)).id.clone();
    // smallest[v]: the smallest walk of the current length from `from` to `v`.
    let mut smallest: Vec<Option<Vec<String>>> = vec![None; count];
    smallest[from.0] = Some(vec![id(from.0)]);
    for _ in 0..count {
        if let Some(path) = &smallest[to.0] {
            return Some(path.clone());
        }
        let mut longer: Vec<Option<Vec<String>>> = vec![None; count];
        for pair in projection.pairs() {
            let Some(walk) = &smallest[pair.source.0] else {
                continue;
            };
            let mut candidate = walk.clone();
            candidate.push(id(pair.target.0));
            let slot = &mut longer[pair.target.0];
            if slot.as_ref().is_none_or(|held| candidate < *held) {
                *slot = Some(candidate);
            }
        }
        smallest = longer;
    }
    None
}

fn ids(projection: &Projection, answer: &PathAnswer) -> Option<Vec<String>> {
    answer
        .path()
        .map(|path| path.node_ids(projection).map(str::to_owned).collect())
}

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

fn named(projection: &Projection, from: &str, to: &str) -> Result<PathAnswer, PathError> {
    shortest_path(
        projection,
        &format!("component:default/{from}"),
        &format!("component:default/{to}"),
    )
}

fn names(projection: &Projection, answer: &PathAnswer) -> Vec<String> {
    ids(projection, answer)
        .expect("a path")
        .iter()
        .map(|id| id.trim_start_matches("component:default/").to_owned())
        .collect()
}

#[test]
fn the_path_is_the_one_of_the_definition() {
    for seed in SEEDS {
        let projection = build(&generated(&mut Rng(seed)));
        for from in projection.node_indices() {
            for to in projection.node_indices() {
                let answer = shortest_path(
                    &projection,
                    &projection.node(from).id,
                    &projection.node(to).id,
                );
                if projection.is_masked(from) || projection.is_masked(to) {
                    assert!(
                        matches!(answer, Err(PathError::ExcludedType { .. })),
                        "seed {seed}"
                    );
                    continue;
                }
                let answer = answer.expect("two unmasked nodes");
                assert_eq!(
                    ids(&projection, &answer),
                    by_definition(&projection, from, to),
                    "seed {seed}, {} to {}",
                    projection.node(from).id,
                    projection.node(to).id
                );
            }
        }
    }
}

#[test]
fn a_path_is_a_chain_of_edges_of_d_simple_with_the_arrow() {
    for seed in SEEDS {
        let projection = build(&generated(&mut Rng(seed)));
        for from in projection
            .node_indices()
            .filter(|&ix| !projection.is_masked(ix))
        {
            for to in projection
                .node_indices()
                .filter(|&ix| !projection.is_masked(ix))
            {
                let answer = shortest_path(
                    &projection,
                    &projection.node(from).id,
                    &projection.node(to).id,
                )
                .expect("two unmasked nodes");
                let Some(path) = answer.path() else {
                    assert!(!answer.is_reachable());
                    continue;
                };
                assert!(answer.is_reachable());
                assert_eq!(path.nodes.first().map(|step| step.node), Some(from));
                assert_eq!(path.nodes.last().map(|step| step.node), Some(to));
                assert_eq!(path.nodes.len(), path.hops.len() + 1);
                assert_eq!(path.len(), path.hops.len());
                assert_eq!(path.is_empty(), from == to);
                for (position, &hop) in path.hops.iter().enumerate() {
                    let pair = projection.pair(hop);
                    assert_eq!(pair.source, path.nodes[position].node, "seed {seed}");
                    assert_eq!(pair.target, path.nodes[position + 1].node, "seed {seed}");
                }
                for step in &path.nodes {
                    assert_eq!(step.excluded_type, projection.is_masked(step.node));
                }
            }
        }
    }
}

#[test]
fn the_first_node_that_differs_decides() {
    // a → c → d → z and a → b → y → z are both shortest: b is before c, although y is
    // after d.
    let projection = services(
        &["a", "b", "c", "d", "y", "z"],
        &[
            ("a", "c"),
            ("c", "d"),
            ("d", "z"),
            ("a", "b"),
            ("b", "y"),
            ("y", "z"),
        ],
    );
    let answer = named(&projection, "a", "z").expect("two nodes");
    assert_eq!(names(&projection, &answer), ["a", "b", "y", "z"]);
}

#[test]
fn a_shorter_path_wins_over_a_smaller_id() {
    let projection = services(
        &["a", "b", "c", "z"],
        &[("a", "b"), ("b", "c"), ("c", "z"), ("a", "z")],
    );
    let answer = named(&projection, "a", "z").expect("two nodes");
    assert_eq!(names(&projection, &answer), ["a", "z"]);
}

#[test]
fn a_masked_node_is_crossed_and_marked() {
    let projection = services(&["a", "lib", "z"], &[("a", "lib"), ("lib", "z")]);
    let answer = named(&projection, "a", "z").expect("two unmasked nodes");
    let path = answer.path().expect("a path");
    assert_eq!(names(&projection, &answer), ["a", "lib", "z"]);
    let marks: Vec<bool> = path.nodes.iter().map(|step| step.excluded_type).collect();
    assert_eq!(marks, [false, true, false]);
    assert_eq!(path.len(), 2);
}

#[test]
fn a_masked_end_is_an_error() {
    let projection = services(&["a", "lib", "z"], &[("a", "lib"), ("lib", "z")]);
    let lib = "component:default/lib".to_owned();
    assert_eq!(
        named(&projection, "a", "lib"),
        Err(PathError::ExcludedType { id: lib.clone() })
    );
    assert_eq!(
        named(&projection, "lib", "z"),
        Err(PathError::ExcludedType { id: lib })
    );
}

#[test]
fn an_id_outside_the_projection_is_an_error() {
    let mut catalog = content(
        vec![
            node("component:default/a", Some("service")),
            node("group:default/team", None),
        ],
        Vec::new(),
    );
    catalog.edges.push(edge(
        "component:default/a",
        EdgeClass::Ownership,
        "group:default/team",
    ));
    let projection = build(&catalog);
    let a = "component:default/a";
    for outside in ["component:default/missing", "group:default/team", ""] {
        let error = PathError::NotInProjection {
            id: outside.to_owned(),
        };
        assert_eq!(shortest_path(&projection, a, outside), Err(error.clone()));
        assert_eq!(shortest_path(&projection, outside, a), Err(error));
    }
    // The first end is the one reported.
    assert_eq!(
        shortest_path(&projection, "x", "y"),
        Err(PathError::NotInProjection { id: "x".to_owned() })
    );
}

#[test]
fn a_node_reaches_itself_by_no_edge() {
    let projection = services(&["a", "b"], &[("a", "b"), ("b", "a")]);
    let answer = named(&projection, "a", "a").expect("a node");
    let path = answer.path().expect("a path");
    assert_eq!(names(&projection, &answer), ["a"]);
    assert!(path.is_empty());
    assert_eq!(path.edge_ids(&projection).count(), 0);
}

#[test]
fn a_hop_gives_every_class_edge_it_merges() {
    let id = |name: &str| format!("component:default/{name}");
    let projection = build(&content(
        vec![
            node(&id("a"), Some("service")),
            node(&id("b"), Some("service")),
        ],
        vec![
            edge(&id("a"), EdgeClass::Technical, &id("b")),
            edge(&id("a"), EdgeClass::Infrastructure, &id("b")),
        ],
    ));
    let answer = named(&projection, "a", "b").expect("two nodes");
    let path = answer.path().expect("a path");
    assert_eq!(path.hops.len(), 1);
    let edges: Vec<&str> = path.edge_ids(&projection).collect();
    assert_eq!(
        edges,
        [
            "component:default/a infrastructure component:default/b",
            "component:default/a technical component:default/b",
        ]
    );
}

#[test]
fn a_chain_of_100_000_nodes_is_walked_without_recursion() {
    let count = 100_000;
    let id = |position: usize| format!("component:default/n{position:06}");
    let projection = build(&content(
        (0..count)
            .map(|position| node(&id(position), Some("service")))
            .collect(),
        (1..count)
            .map(|position| edge(&id(position - 1), EdgeClass::Technical, &id(position)))
            .collect(),
    ));
    let answer = shortest_path(&projection, &id(0), &id(count - 1)).expect("two nodes");
    assert_eq!(answer.path().expect("a path").len(), count - 1);
    let against = shortest_path(&projection, &id(count - 1), &id(0)).expect("two nodes");
    assert_eq!(against, PathAnswer::NoDeclaredPath);
}

#[test]
fn the_wording_says_declared_and_names_no_other_chain() {
    let texts = [
        NO_DECLARED_PATH.to_owned(),
        PathError::NotInProjection { id: "x".to_owned() }.to_string(),
        PathError::ExcludedType { id: "x".to_owned() }.to_string(),
    ];
    assert_eq!(NO_DECLARED_PATH, "no declared dependency path");
    for text in texts {
        for forbidden in ["redundant", "redundancy", "alternative path", "fallback"] {
            assert!(!text.contains(forbidden), "{text}");
        }
    }
}
