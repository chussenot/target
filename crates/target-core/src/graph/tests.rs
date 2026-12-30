//! The graph queries on small hand-made snapshots and on generated ones: what is returned,
//! what is said of what is not, and what a neighbourhood costs. The scenarios of the spec
//! run on the service, in `crates/target-cli/tests/serve_graph.rs`.

use super::*;
use crate::TOOL_VERSION;
use crate::config::AnalysisConfig;
use crate::model::{CATALOG_URL_FILE, Content, Meta};
use crate::projection::tests::{Rng, SEEDS, content, edge, generated, node};

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

fn snapshot(content: Content) -> Snapshot {
    let meta = Meta {
        catalog_url: CATALOG_URL_FILE.to_owned(),
        ingested_at: "2026-01-01T00:00:00.000Z".to_owned(),
        tool_version: TOOL_VERSION.to_owned(),
        kinds_ingested: vec!["component".to_owned()],
        drift: false,
    };
    Snapshot::new(content, BTreeMap::new(), meta).expect("a valid content")
}

/// Components named `names`, joined by technical edges.
fn services(names: &[&str], edges: &[(&str, &str)]) -> Snapshot {
    snapshot(content(
        names
            .iter()
            .map(|name| node(&component(name), Some("service")))
            .collect(),
        edges
            .iter()
            .map(|(source, target)| {
                edge(&component(source), EdgeClass::Technical, &component(target))
            })
            .collect(),
    ))
}

fn analyse(snapshot: &Snapshot) -> Analysis {
    Analysis::compute(&snapshot.content, &AnalysisConfig::default()).expect("a projection")
}

fn request(center: &str, depth: u32, direction: Direction) -> NeighborhoodRequest {
    NeighborhoodRequest {
        center: component(center),
        depth,
        direction,
        classes: BTreeSet::new(),
        limit: MAX_ELEMENTS,
    }
}

fn around(snapshot: &Snapshot, request: &NeighborhoodRequest) -> Neighborhood {
    neighborhood(snapshot, &analyse(snapshot), request)
        .expect("a neighbourhood")
        .0
}

fn names(neighborhood: &Neighborhood) -> Vec<&str> {
    neighborhood
        .nodes
        .iter()
        .map(|node| node.name.as_str())
        .collect()
}

fn hidden(neighborhood: &Neighborhood) -> Vec<(&str, u64)> {
    neighborhood
        .nodes
        .iter()
        .filter(|node| node.hidden_neighbors > 0)
        .map(|node| (node.name.as_str(), node.hidden_neighbors))
        .collect()
}

/// `a → b → c → d`.
fn chain() -> Snapshot {
    services(&["a", "b", "c", "d"], &[("a", "b"), ("b", "c"), ("c", "d")])
}

#[test]
fn a_neighbourhood_follows_the_direction_and_stops_at_the_depth() {
    let chain = chain();
    let both = around(&chain, &request("b", 1, Direction::Both));
    assert_eq!(names(&both), ["a", "b", "c"]);
    assert_eq!(both.edges.len(), 2);
    assert_eq!(both.returned, ElementCount { nodes: 3, edges: 2 });
    // `c` requires `d`, which is one edge too far: said, not hidden.
    assert_eq!(hidden(&both), [("c", 1)]);
    assert!(both.truncated);
    assert_eq!(both.truncated_by, [TruncatedBy::Depth]);
    assert_eq!(
        both.nodes
            .iter()
            .map(|node| node.distance)
            .collect::<Vec<_>>(),
        [1, 0, 1]
    );

    let dependents = around(&chain, &request("b", 3, Direction::Dependents));
    assert_eq!(names(&dependents), ["a", "b"]);
    assert!(!dependents.truncated && dependents.truncated_by.is_empty());
    assert_eq!(hidden(&dependents), []);
    assert_eq!(dependents.edges[0].source, component("a"));
    assert_eq!(dependents.edges[0].target, component("b"));

    let dependencies = around(&chain, &request("b", 1, Direction::Dependencies));
    assert_eq!(names(&dependencies), ["b", "c"]);
    assert_eq!(hidden(&dependencies), [("c", 1)]);
    let whole = around(&chain, &request("b", 2, Direction::Dependencies));
    assert_eq!(names(&whole), ["b", "c", "d"]);
    assert!(!whole.truncated);
    assert_eq!(whole.hidden_edges, 0);
    // The ref is read as a person writes it.
    let written = NeighborhoodRequest {
        center: " Component:B ".to_owned(),
        ..request("b", 1, Direction::Both)
    };
    assert_eq!(around(&chain, &written), both);
}

#[test]
fn an_edge_between_two_nodes_of_the_last_level_is_returned() {
    // `a` and `b` both require `hub`, and `a` requires `b`.
    let triangle = services(
        &["a", "b", "hub"],
        &[("a", "hub"), ("b", "hub"), ("a", "b")],
    );
    let found = around(&triangle, &request("hub", 1, Direction::Dependents));
    assert_eq!(names(&found), ["a", "b", "hub"]);
    assert_eq!(found.edges.len(), 3);
    assert!(!found.truncated);
    // With room for the two nodes and their edges only, the third edge is counted.
    let tight = NeighborhoodRequest {
        limit: 5,
        ..request("hub", 1, Direction::Dependents)
    };
    let found = around(&triangle, &tight);
    assert_eq!(found.returned, ElementCount { nodes: 3, edges: 2 });
    assert_eq!(found.hidden_edges, 1);
    assert!(found.truncated);
    assert_eq!(found.truncated_by, [TruncatedBy::Limit]);
    assert_eq!(hidden(&found), []);
}

#[test]
fn only_the_asked_classes_are_followed_and_returned() {
    let database = "resource:default/db";
    let snapshot = snapshot(content(
        vec![
            node(&component("svc"), Some("service")),
            node(&component("peer"), Some("service")),
            node(database, Some("database")),
        ],
        vec![
            edge(&component("svc"), EdgeClass::Infrastructure, database),
            edge(&component("svc"), EdgeClass::Technical, &component("peer")),
            edge(&component("peer"), EdgeClass::Technical, database),
            edge(&component("peer"), EdgeClass::Infrastructure, database),
        ],
    ));
    let asked = |classes: &[EdgeClass]| {
        around(
            &snapshot,
            &NeighborhoodRequest {
                classes: classes.iter().copied().collect(),
                ..request("svc", 1, Direction::Both)
            },
        )
    };
    let all = asked(&[]);
    assert_eq!(all.nodes.len(), 3);
    assert_eq!(all.edges.len(), 4);
    assert_eq!(all.query.classes.len(), 4);
    let technical = asked(&[EdgeClass::Technical]);
    assert_eq!(names(&technical), ["peer", "svc"]);
    assert!(
        technical
            .edges
            .iter()
            .all(|edge| edge.class == EdgeClass::Technical)
    );
    // `peer` requires the database by a technical edge too: one hidden neighbour.
    assert_eq!(hidden(&technical), [("peer", 1)]);
    let infrastructure = asked(&[EdgeClass::Infrastructure]);
    assert_eq!(names(&infrastructure), ["svc", "db"]);
    assert_eq!(infrastructure.edges.len(), 1);
    // `peer` is joined to the database by an infrastructure edge: hidden at depth 1.
    assert_eq!(hidden(&infrastructure), [("db", 1)]);
    // Ownership is an attribute, never a class of the graph.
    let refused = neighborhood(
        &snapshot,
        &analyse(&snapshot),
        &NeighborhoodRequest {
            classes: BTreeSet::from([EdgeClass::Ownership]),
            ..request("svc", 1, Direction::Both)
        },
    );
    assert_eq!(refused, Err(GraphError::Class(EdgeClass::Ownership)));
}

/// A hub that `dependents` components require, beside `others` components that no edge
/// joins to it.
fn hub(dependents: usize, others: usize) -> Snapshot {
    let mut nodes = vec![node(&component("hub"), Some("service"))];
    let mut edges = Vec::new();
    for dependent in 0..dependents {
        let name = component(&format!("d{dependent:05}"));
        edges.push(edge(&name, EdgeClass::Technical, &component("hub")));
        nodes.push(node(&name, Some("service")));
    }
    for other in 0..others {
        let name = component(&format!("o{other:05}"));
        // In pairs: the size of the graph grows, the length of its chains does not.
        if other % 2 == 1 {
            edges.push(edge(
                &name,
                EdgeClass::Technical,
                &component(&format!("o{:05}", other - 1)),
            ));
        }
        nodes.push(node(&name, Some("service")));
    }
    snapshot(content(nodes, edges))
}

#[test]
fn a_neighbourhood_beyond_the_limit_is_cut_and_says_so() {
    let snapshot = hub(600, 0);
    let analysis = analyse(&snapshot);
    let asked = request("hub", 3, Direction::Both);
    let (found, _) = neighborhood(&snapshot, &analysis, &asked).expect("a neighbourhood");
    assert_eq!(found.returned.nodes + found.returned.edges, 499);
    assert_eq!(
        found.returned,
        ElementCount {
            nodes: 250,
            edges: 249
        }
    );
    assert!(found.truncated);
    assert_eq!(found.truncated_by, [TruncatedBy::Limit]);
    // The dependents in the order of their ids, and the hub says how many are not there.
    assert_eq!(found.nodes[0].name, "d00000");
    assert_eq!(found.nodes[248].name, "d00248");
    assert_eq!(hidden(&found), [("hub", 600 - 249)]);
    assert_eq!(found.hidden_edges, 0);
    // The same request gives the same document.
    let (again, _) = neighborhood(&snapshot, &analysis, &asked).expect("a neighbourhood");
    assert_eq!(again, found);
    // A smaller limit is a smaller answer; a greater one is read as the greatest.
    let small = around(
        &snapshot,
        &NeighborhoodRequest {
            limit: 7,
            ..asked.clone()
        },
    );
    assert_eq!(small.returned, ElementCount { nodes: 4, edges: 3 });
    let greater = around(
        &snapshot,
        &NeighborhoodRequest {
            limit: 10_000,
            ..asked.clone()
        },
    );
    assert_eq!(greater, found);
    assert_eq!(greater.query.limit, 500);
    let centre_only = around(&snapshot, &NeighborhoodRequest { limit: 0, ..asked });
    assert_eq!(centre_only.returned, ElementCount { nodes: 1, edges: 0 });
    assert_eq!(hidden(&centre_only), [("hub", 600)]);
}

/// The scenario "Capped neighborhood on the large fixture" asks for an answer in well under
/// a second at 10,000 entities. Held here without a clock: the work of a neighbourhood is
/// bounded by the edges at the nodes it returns, and is the same whatever the number of
/// nodes of the graph.
#[test]
fn the_work_of_a_neighbourhood_does_not_grow_with_the_graph() {
    let degree_sum = |snapshot: &Snapshot, found: &Neighborhood| -> usize {
        let analysis = analyse(snapshot);
        let projection = analysis.projection();
        found
            .nodes
            .iter()
            .map(|node| {
                let ix = projection.index_of(&node.entity_ref).expect("a node");
                projection.outgoing(ix).len() + projection.incoming(ix).len()
            })
            .sum()
    };
    let mut works = Vec::new();
    for others in [0, 500, 5_000] {
        let snapshot = hub(600, others);
        let analysis = analyse(&snapshot);
        let (found, Work(work)) =
            neighborhood(&snapshot, &analysis, &request("hub", 3, Direction::Both))
                .expect("a neighbourhood");
        assert!(found.returned.nodes + found.returned.edges <= 500);
        assert!(work <= 2 * degree_sum(&snapshot, &found), "{work}");
        works.push(work);
    }
    assert_eq!(works[0], works[1]);
    assert_eq!(
        works[1], works[2],
        "the work is the same with 5,000 more nodes"
    );

    // Under the limit the expansion itself reads at most `limit` edge ends of a hub.
    let snapshot = hub(5_000, 0);
    let analysis = analyse(&snapshot);
    let (found, Work(work)) = neighborhood(
        &snapshot,
        &analysis,
        &NeighborhoodRequest {
            limit: 11,
            ..request("hub", 1, Direction::Dependents)
        },
    )
    .expect("a neighbourhood");
    assert_eq!(found.returned, ElementCount { nodes: 6, edges: 5 });
    assert_eq!(hidden(&found), [("hub", 4_995)]);
    // The hub is read twice: once to expand, as far as the limit, once to count.
    assert!(work <= 6 + 5_000 + 5, "{work}");
}

#[test]
fn a_node_of_an_excluded_type_is_returned_and_marked() {
    let snapshot = snapshot(content(
        vec![
            node(&component("svc"), Some("service")),
            node(&component("lib"), Some("library")),
            node(&component("base"), Some("service")),
        ],
        vec![
            edge(&component("svc"), EdgeClass::Technical, &component("lib")),
            edge(&component("lib"), EdgeClass::Technical, &component("base")),
        ],
    ));
    let found = around(&snapshot, &request("svc", 2, Direction::Dependencies));
    assert_eq!(names(&found), ["base", "lib", "svc"]);
    let marked: Vec<bool> = found.nodes.iter().map(|node| node.excluded_type).collect();
    assert_eq!(marked, [false, true, false]);
    assert!(found.nodes[1].labels.is_empty());
    // A masked node can be the centre: it is a node of D.
    let around_lib = around(&snapshot, &request("lib", 1, Direction::Both));
    assert_eq!(names(&around_lib), ["base", "lib", "svc"]);
}

#[test]
fn a_neighbourhood_is_refused_for_a_depth_or_a_ref_that_cannot_be_read() {
    let mut content = chain().content;
    content.nodes.push({
        let mut group = node("group:default/team", None);
        group.kind = "group".to_owned();
        group
    });
    let snapshot = snapshot(content);
    let analysis = analyse(&snapshot);
    let refused = |request: NeighborhoodRequest| {
        neighborhood(&snapshot, &analysis, &request).expect_err("refused")
    };
    assert_eq!(
        refused(request("b", 0, Direction::Both)),
        GraphError::Depth(0)
    );
    assert_eq!(
        refused(request("b", 4, Direction::Both)),
        GraphError::Depth(4)
    );
    let unknown = refused(request("none", 1, Direction::Both));
    assert_eq!(unknown, GraphError::NotFound(component("none")));
    assert!(unknown.is_not_found());
    let group = refused(NeighborhoodRequest {
        center: "group:default/team".to_owned(),
        ..request("b", 1, Direction::Both)
    });
    assert_eq!(
        group,
        GraphError::OutsideProjection {
            id: "group:default/team".to_owned(),
            kind: "Group".to_owned()
        }
    );
    assert!(!group.is_not_found());
    assert!(
        group
            .to_string()
            .contains("not in the dependency projection")
    );
}

/// On generated graphs, against the definition read the slow way.
#[test]
fn a_neighbourhood_is_what_its_definition_says_on_generated_graphs() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let snapshot = snapshot(generated(&mut rng));
        let analysis = analyse(&snapshot);
        let projection = analysis.projection();
        if projection.node_count() == 0 {
            continue;
        }
        let center = projection
            .node(NodeIx(rng.below(projection.node_count())))
            .id
            .clone();
        for direction in Direction::ALL {
            for depth in 1..=MAX_DEPTH {
                for limit in [3, 20, MAX_ELEMENTS] {
                    let asked = NeighborhoodRequest {
                        center: center.clone(),
                        depth,
                        direction,
                        classes: BTreeSet::new(),
                        limit,
                    };
                    let (found, _) =
                        neighborhood(&snapshot, &analysis, &asked).expect("a neighbourhood");
                    check(projection, &asked, &found);
                }
            }
        }
    }
}

/// The neighbours of a node in a direction, read from the edges of D.
fn neighbours(projection: &Projection, node: &str, direction: Direction) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for edge in projection.edges() {
        let (source, target) = (
            projection.node(edge.source).id.as_str(),
            projection.node(edge.target).id.as_str(),
        );
        if source == node && direction != Direction::Dependents {
            found.insert(target.to_owned());
        }
        if target == node && direction != Direction::Dependencies {
            found.insert(source.to_owned());
        }
    }
    found
}

fn check(projection: &Projection, asked: &NeighborhoodRequest, found: &Neighborhood) {
    let returned: BTreeSet<&str> = found
        .nodes
        .iter()
        .map(|node| node.entity_ref.as_str())
        .collect();
    assert!(returned.contains(asked.center.as_str()));
    assert!(found.nodes.len() + found.edges.len() <= asked.limit);
    assert_eq!(found.returned.nodes as usize, found.nodes.len());
    assert_eq!(found.returned.edges as usize, found.edges.len());
    assert!(
        found
            .nodes
            .windows(2)
            .all(|pair| pair[0].entity_ref < pair[1].entity_ref)
    );
    assert!(found.edges.windows(2).all(|pair| pair[0].id < pair[1].id));
    // Every edge joins two returned nodes, and is an edge of D.
    for edge in &found.edges {
        assert!(returned.contains(edge.source.as_str()) && returned.contains(edge.target.as_str()));
        assert!(projection.edge_index_of(&edge.id).is_some());
    }
    // Every node is within the depth, and says exactly what it has that is not returned.
    let mut any_hidden = false;
    for node in &found.nodes {
        assert!(node.distance <= asked.depth);
        let not_returned = neighbours(projection, &node.entity_ref, asked.direction)
            .into_iter()
            .filter(|neighbour| !returned.contains(neighbour.as_str()))
            .count();
        assert_eq!(
            node.hidden_neighbors as usize, not_returned,
            "{}",
            node.entity_ref
        );
        any_hidden |= not_returned > 0;
    }
    // Every edge of D between two returned nodes is returned or counted.
    let between = projection
        .edges()
        .iter()
        .filter(|edge| {
            returned.contains(projection.node(edge.source).id.as_str())
                && returned.contains(projection.node(edge.target).id.as_str())
        })
        .count();
    // In one direction an edge between two returned nodes is always seen from one of them.
    assert_eq!(found.edges.len() + found.hidden_edges as usize, between);
    assert_eq!(found.truncated, any_hidden || found.hidden_edges > 0);
    assert_eq!(found.truncated, !found.truncated_by.is_empty());
    // Nothing left out: the whole neighbourhood, by a traversal of its own.
    if !found.truncated {
        let mut reached = BTreeSet::from([asked.center.clone()]);
        let mut level = reached.clone();
        for _ in 0..asked.depth {
            let mut next = BTreeSet::new();
            for node in &level {
                for neighbour in neighbours(projection, node, asked.direction) {
                    if reached.insert(neighbour.clone()) {
                        next.insert(neighbour);
                    }
                }
            }
            level = next;
        }
        assert_eq!(
            returned,
            reached.iter().map(String::as_str).collect::<BTreeSet<_>>()
        );
    }
}

#[test]
fn a_path_is_stated_with_its_nodes_and_edges_or_as_not_declared() {
    let chain = chain();
    let analysis = analyse(&chain);
    let along = path(&chain, &analysis, "component:default/a", "Component:D").expect("a path");
    assert!(along.found);
    assert_eq!(along.length, Some(3));
    let steps: Vec<&str> = along
        .nodes
        .as_ref()
        .expect("nodes")
        .iter()
        .map(|step| step.entity_ref.as_str())
        .collect();
    assert_eq!(steps, ["a", "b", "c", "d"].map(component));
    assert_eq!(along.edge_ids.as_ref().expect("edges").len(), 3);
    assert_eq!(along.statement, None);

    let against = path(&chain, &analysis, &component("d"), &component("a")).expect("an answer");
    assert!(!against.found);
    assert_eq!(
        against.statement.as_deref(),
        Some("no declared dependency path")
    );
    assert_eq!(
        (
            against.nodes.clone(),
            against.edge_ids.clone(),
            against.length
        ),
        (None, None, None)
    );
    let written = serde_json::to_string(&against).expect("JSON");
    assert!(
        !written.contains("nodes") && !written.contains("edgeIds"),
        "{written}"
    );
    assert_eq!(
        (against.from.as_str(), against.to.as_str()),
        (component("d").as_str(), component("a").as_str())
    );

    let same = path(&chain, &analysis, &component("b"), &component("b")).expect("a path");
    assert_eq!((same.found, same.length), (true, Some(0)));

    assert_eq!(
        path(&chain, &analysis, &component("none"), &component("a")),
        Err(GraphError::NotFound(component("none")))
    );
    assert_eq!(
        path(&chain, &analysis, &component("a"), "component:default/none"),
        Err(GraphError::NotFound(component("none")))
    );
}

#[test]
fn a_path_crosses_an_excluded_type_and_neither_starts_nor_ends_at_one() {
    let snapshot = snapshot(content(
        vec![
            node(&component("svc"), Some("service")),
            node(&component("lib"), Some("library")),
            node(&component("base"), Some("service")),
        ],
        vec![
            edge(&component("svc"), EdgeClass::Technical, &component("lib")),
            edge(&component("lib"), EdgeClass::Technical, &component("base")),
        ],
    ));
    let analysis = analyse(&snapshot);
    let through =
        path(&snapshot, &analysis, &component("svc"), &component("base")).expect("a path");
    let marked: Vec<bool> = through
        .nodes
        .expect("nodes")
        .iter()
        .map(|step| step.excluded_type)
        .collect();
    assert_eq!(marked, [false, true, false]);
    assert_eq!(
        path(&snapshot, &analysis, &component("lib"), &component("base")),
        Err(GraphError::ExcludedType(component("lib")))
    );
}

#[test]
fn the_overview_counts_the_groups_and_the_edges_between_two() {
    let service = |name: &str, system: Option<&str>, domain: Option<&str>| {
        let mut node = node(&component(name), Some("service"));
        node.system = system.map(|system| format!("system:default/{system}"));
        node.domain = domain.map(|domain| format!("domain:default/{domain}"));
        node
    };
    let snapshot = snapshot(content(
        vec![
            service("a1", Some("a"), Some("shop")),
            service("a2", Some("a"), Some("shop")),
            service("b1", Some("b"), Some("shop")),
            service("c1", Some("c"), None),
            service("free", None, None),
            node(&component("lib"), Some("library")),
        ],
        vec![
            edge(&component("a1"), EdgeClass::Technical, &component("a2")),
            edge(&component("a1"), EdgeClass::Technical, &component("b1")),
            edge(&component("a2"), EdgeClass::Technical, &component("b1")),
            edge(
                &component("a2"),
                EdgeClass::Infrastructure,
                &component("b1"),
            ),
            edge(&component("b1"), EdgeClass::Technical, &component("c1")),
            edge(&component("free"), EdgeClass::Technical, &component("a1")),
            edge(&component("c1"), EdgeClass::Technical, &component("free")),
            edge(&component("a1"), EdgeClass::Technical, &component("lib")),
        ],
    ));
    let overview = overview(&analyse(&snapshot));
    let groups = |aggregation: &Aggregation| -> Vec<(String, u64)> {
        aggregation
            .groups
            .iter()
            .map(|group| (group.label.clone(), group.nodes))
            .collect()
    };
    let edges = |aggregation: &Aggregation| -> Vec<(Option<String>, Option<String>, u64)> {
        aggregation
            .edges
            .iter()
            .map(|edge| (edge.source.clone(), edge.target.clone(), edge.edges))
            .collect()
    };
    let system = |name: &str| Some(format!("system:default/{name}"));
    assert_eq!(
        groups(&overview.by_system),
        [
            ("system:default/a".to_owned(), 2),
            ("system:default/b".to_owned(), 1),
            ("system:default/c".to_owned(), 1),
            ("not declared".to_owned(), 1),
        ]
    );
    assert_eq!(overview.by_system.groups[3].group_ref, None);
    assert_eq!(
        edges(&overview.by_system),
        [
            (system("a"), system("b"), 3),
            (system("b"), system("c"), 1),
            (system("c"), None, 1),
            (None, system("a"), 1),
        ]
    );
    let shop = Some("domain:default/shop".to_owned());
    assert_eq!(
        groups(&overview.by_domain),
        [
            ("domain:default/shop".to_owned(), 3),
            ("not declared".to_owned(), 2)
        ]
    );
    assert_eq!(
        edges(&overview.by_domain),
        [(shop.clone(), None, 1), (None, shop, 1)]
    );
    assert_eq!((overview.excluded_nodes, overview.excluded_edges), (1, 1));
    // Every unmasked node is in one group of each aggregation.
    for aggregation in [&overview.by_system, &overview.by_domain] {
        assert_eq!(
            aggregation
                .groups
                .iter()
                .map(|group| group.nodes)
                .sum::<u64>(),
            5
        );
    }
}
