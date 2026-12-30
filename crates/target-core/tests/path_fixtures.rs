//! The scenarios of spec `graph-analytics` on reachability and the shortest dependency
//! path, on the fixture entity files. One test per scenario, named after it, in a module
//! named after its requirement.
//!
//! The wording of an output arrives with the commands that print a path; what is held here
//! is the answer they print.

mod common;

use target_core::config::AnalysisConfig;
use target_core::metrics::path::{NO_DECLARED_PATH, PathAnswer, PathError, shortest_path};
use target_core::projection::Projection;

use common::{SHAPE_FIXTURES, api, component, components, content, resource};

fn projection(fixture: &str) -> Projection {
    Projection::build(&content(fixture), &AnalysisConfig::default())
        .unwrap_or_else(|error| panic!("{error}"))
}

fn answer(projection: &Projection, from: &str, to: &str) -> PathAnswer {
    shortest_path(projection, from, to).unwrap_or_else(|error| panic!("{error}"))
}

/// The node ids of the path from `from` to `to`, and its edge ids.
fn path(projection: &Projection, from: &str, to: &str) -> (Vec<String>, Vec<String>) {
    let answer = answer(projection, from, to);
    let path = answer
        .path()
        .unwrap_or_else(|| panic!("a path from {from} to {to}"));
    (
        path.node_ids(projection).map(str::to_owned).collect(),
        path.edge_ids(projection).map(str::to_owned).collect(),
    )
}

/// The node ids of the path between two Components, by name.
fn names(projection: &Projection, from: &str, to: &str) -> Vec<String> {
    path(projection, &component(from), &component(to)).0
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| component(name)).collect()
}

fn technical(source: &str, target: &str) -> String {
    format!("{} technical {}", component(source), component(target))
}

mod reachability_and_shortest_dependency_path {
    use super::*;

    #[test]
    fn linear_chain() {
        let projection = projection("linear-chain");
        let (nodes, edges) = path(&projection, &component("a"), &component("d"));
        assert_eq!(nodes, ids(&["a", "b", "c", "d"]));
        assert_eq!(
            edges,
            [
                technical("a", "b"),
                technical("b", "c"),
                technical("c", "d")
            ]
        );

        let against = answer(&projection, &component("d"), &component("a"));
        assert_eq!(against, PathAnswer::NoDeclaredPath);
        assert!(!against.is_reachable());
        assert_eq!(NO_DECLARED_PATH, "no declared dependency path");
    }

    #[test]
    fn tie_broken_by_id() {
        let projection = projection("diamond");
        let (nodes, edges) = path(&projection, &component("a"), &component("d"));
        assert_eq!(nodes, ids(&["a", "b", "d"]));
        assert_eq!(edges, [technical("a", "b"), technical("b", "d")]);
        // One path is answered, and `a`, `c`, `d` is not in the answer under any name.
        assert!(!nodes.contains(&component("c")));
    }

    #[test]
    fn shortest_among_several() {
        let projection = projection("multi-path");
        let (nodes, edges) = path(&projection, &component("s"), &component("t"));
        assert_eq!(nodes, ids(&["s", "t"]));
        assert_eq!(edges, [technical("s", "t")]);
    }

    #[test]
    fn different_islands() {
        let projection = projection("disconnected");
        for id in [component("a1"), component("b2")] {
            assert!(
                projection.index_of(&id).is_some(),
                "{id} is in the snapshot"
            );
        }
        assert_eq!(
            answer(&projection, &component("a1"), &component("b2")),
            PathAnswer::NoDeclaredPath
        );
    }

    #[test]
    fn path_through_a_library() {
        let projection = projection("library-pass-through");
        let answer = answer(&projection, &component("svc"), &resource("db"));
        let path = answer.path().expect("a path from svc to db");
        let nodes: Vec<(&str, bool)> = path
            .node_ids(&projection)
            .zip(path.nodes.iter().map(|step| step.excluded_type))
            .collect();
        assert_eq!(
            nodes,
            [
                (component("svc").as_str(), false),
                (component("lib").as_str(), true),
                (resource("db").as_str(), false),
            ]
        );
        let edges: Vec<&str> = path.edge_ids(&projection).collect();
        assert_eq!(
            edges,
            [
                technical("svc", "lib"),
                format!("{} infrastructure {}", component("lib"), resource("db")),
            ]
        );
    }
}

// ---------------------------------------------------------------------------------------
// The two fixtures of the bead, pair by pair
// ---------------------------------------------------------------------------------------

/// Every path of `multi-path` between two nodes of the shape: with the arrow only, and the
/// direct edge `s → t` although two longer chains are declared.
#[test]
fn multi_path_pair_by_pair() {
    let projection = projection("multi-path");
    let shape = ["m", "p", "q", "s", "t"];
    let expected: [(&str, &str, &[&str]); 8] = [
        ("s", "t", &["s", "t"]),
        ("s", "m", &["s", "m"]),
        ("s", "p", &["s", "p"]),
        ("s", "q", &["s", "p", "q"]),
        ("m", "t", &["m", "t"]),
        ("p", "q", &["p", "q"]),
        ("p", "t", &["p", "q", "t"]),
        ("q", "t", &["q", "t"]),
    ];
    for from in shape {
        for to in shape {
            let answer = answer(&projection, &component(from), &component(to));
            let recorded = expected
                .iter()
                .find(|(a, b, _)| (*a, *b) == (from, to))
                .map(|(_, _, nodes)| ids(nodes));
            let nodes = answer
                .path()
                .map(|path| path.node_ids(&projection).map(str::to_owned).collect());
            if from == to {
                assert_eq!(nodes, Some(ids(&[from])), "{from} to {to}");
            } else {
                assert_eq!(nodes, recorded, "{from} to {to}");
            }
        }
    }
}

/// Every path of `disconnected` between two nodes of the shape: none leaves its island, and
/// none goes against the arrow.
#[test]
fn disconnected_pair_by_pair() {
    let projection = projection("disconnected");
    let shape = ["a1", "a2", "a3", "b1", "b2", "solo"];
    let expected: [(&str, &str, &[&str]); 4] = [
        ("a1", "a2", &["a1", "a2"]),
        ("a1", "a3", &["a1", "a2", "a3"]),
        ("a2", "a3", &["a2", "a3"]),
        ("b1", "b2", &["b1", "b2"]),
    ];
    for from in shape {
        for to in shape {
            if from == to {
                continue;
            }
            let answer = answer(&projection, &component(from), &component(to));
            let recorded = expected
                .iter()
                .find(|(a, b, _)| (*a, *b) == (from, to))
                .map(|(_, _, nodes)| ids(nodes));
            let nodes = answer
                .path()
                .map(|path| path.node_ids(&projection).map(str::to_owned).collect());
            assert_eq!(nodes, recorded, "{from} to {to}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// What the requirement forbids, and the ends that cannot be asked for
// ---------------------------------------------------------------------------------------

/// `b` and `c` of `diamond` are joined in U, through `a` and through `d`, and neither
/// requires the other.
#[test]
fn a_path_of_u_is_not_a_dependency_path() {
    let projection = projection("diamond");
    for (from, to) in [("b", "c"), ("c", "b"), ("d", "a")] {
        assert_eq!(
            answer(&projection, &component(from), &component(to)),
            PathAnswer::NoDeclaredPath,
            "{from} to {to}"
        );
    }
    assert_eq!(names(&projection, "a", "d"), ids(&["a", "b", "d"]));
}

/// A path is found exactly where the recorded blast radius says the node is reached.
#[test]
fn a_path_exists_exactly_where_expected_json_records_a_dependent() {
    for fixture in SHAPE_FIXTURES {
        let expected = common::expected(fixture);
        let nodes = expected["analysis"]["nodes"]
            .as_object()
            .expect("the recorded nodes");
        let projection = projection(fixture);
        for (to, recorded) in nodes {
            let dependents: Vec<&str> = recorded["blastRadius"]["ids"]
                .as_array()
                .expect("the recorded blast radius")
                .iter()
                .map(|id| id.as_str().expect("an id"))
                .collect();
            for from in nodes.keys() {
                let answer = answer(&projection, from, to);
                assert_eq!(
                    answer.is_reachable(),
                    from == to || dependents.contains(&from.as_str()),
                    "{fixture}: {from} to {to}"
                );
            }
        }
    }
}

#[test]
fn an_end_outside_the_projection_or_of_an_excluded_type_is_an_error() {
    let projection = projection("library-pass-through");
    let svc = component("svc");
    for outside in [
        component("extra-missing"),
        "group:default/team-library-pass-through".to_owned(),
        api("no-such-api"),
    ] {
        let error = PathError::NotInProjection {
            id: outside.clone(),
        };
        assert_eq!(
            shortest_path(&projection, &svc, &outside),
            Err(error.clone())
        );
        assert_eq!(shortest_path(&projection, &outside, &svc), Err(error));
    }
    for masked in components(&["extra-lib", "lib", "lib2"]) {
        let error = PathError::ExcludedType { id: masked.clone() };
        assert_eq!(
            shortest_path(&projection, &svc, &masked),
            Err(error.clone())
        );
        assert_eq!(shortest_path(&projection, &masked, &svc), Err(error));
    }
}
