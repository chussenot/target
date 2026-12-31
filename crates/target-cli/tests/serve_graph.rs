//! `target serve`: the scenarios of spec `http-api` that the graph, the what-if and the diff
//! endpoints answer for, one test per scenario, named after it. The service runs in process,
//! with the routes it ships, on a data directory of fixtures; where a scenario compares with
//! a command, the binary runs on the same data directory.
//!
//! | Requirement | Tests |
//! |---|---|
//! | Response envelope | `same_envelope_across_endpoints` |
//! | Neighborhood cap and truncation marker | `small_neighborhood_returned_whole`, `capped_neighborhood_on_the_large_fixture`, `depth_above_the_maximum`, `limit_given_by_the_client`, `limit_outside_its_range`, `request_without_a_limit`, and `the_centre_is_returned_at_the_smallest_limit`, `a_neighborhood_follows_the_direction_and_the_classes_asked` |
//! | What-if request limits | `too_many_removals`, `over_the_concurrency_bound`, `removal_outside_the_dependency_projection`, `snapshot_unchanged_by_what_if`, and `a_removal_the_snapshot_does_not_hold_is_not_found` |
//! | Snapshot diff endpoint | `one_dependency_added`, `unknown_side` |
//! | Dependency path endpoint | `path_along_the_chain`, `against_the_arrow`, and `a_path_between_refs_the_snapshot_does_not_hold_is_not_found` |
//! | Overview aggregated by system and domain | `shared_database_by_system`, `shared_database_by_domain` |
//! | CLI JSON and HTTP bodies are one document | `whatif_of_the_bridge`, and `diff_is_the_document_of_the_command` |
//! | Problem JSON errors | `missing_required_parameter`, `no_snapshot_yet` |
//!
//! "Capped neighborhood on the large fixture" runs on the generated catalog at 2,000
//! entities. That a neighbourhood answers in well under a second at 10,000 is held without
//! a clock: the elements returned are at most 500 here, and the work of a neighbourhood
//! does not grow with the graph (`target_core::graph::tests`).

mod serve_support;

use std::collections::BTreeSet;
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};
use target_cli::serve::state::{Gate, Limits, Settings};
use target_fixtures::generated_large::{Spec, generate};

use serve_support::{Served, assert_one_document, encoded, fixture_dir};

/// The size the scenarios of `generated-large` run at.
const LARGE_ENTITIES: usize = 2_000;

/// The last-seen time of the first ingest of a [`Served`].
const FIRST_SEEN: &str = "1970-01-01T00:00:01.000Z";

/// The edge of `bridge` that joins its two halves.
const BRIDGE_EDGE: &str = "component:default/l1 technical component:default/r1";

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// The service on the generated catalog, shared by the tests that only read it.
fn large() -> &'static Served {
    static LARGE: OnceLock<Served> = OnceLock::new();
    LARGE.get_or_init(|| {
        let mut served = Served::with(Settings::default());
        let catalog = generate(&Spec::sized(LARGE_ENTITIES)).expect("a catalog");
        let source = served.source("generated-large", &catalog.to_yaml());
        served.ingest(&source);
        served
    })
}

fn strings(value: &Value, member: &str) -> Vec<String> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item[member].as_str().expect("a string").to_owned())
        .collect()
}

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

// ---------------------------------------------------------------------------------------
// Requirement: Response envelope
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn same_envelope_across_endpoints() {
    let served = Served::fixtures(&["diamond"]);
    let coverage = served.json("/api/v1/coverage").await;
    let targets = served.json("/api/v1/targets").await;
    let overview = served.json("/api/v1/graph/overview").await;
    assert_eq!(targets["snapshot"], coverage["snapshot"]);
    assert_eq!(overview["snapshot"], coverage["snapshot"]);
    assert_eq!(targets["analysis"], coverage["analysis"]);
    assert_eq!(overview["analysis"], coverage["analysis"]);
    for member in ["id", "firstIngestedAt", "lastSeenAt", "toolVersion"] {
        assert!(overview["snapshot"][member].is_string(), "{member}");
    }
    for member in ["excludedTypes", "excludedCounts", "thresholds"] {
        assert!(!overview["analysis"][member].is_null(), "{member}");
    }
    // And on every other endpoint that carries the envelope.
    for uri in [
        "/api/v1/snapshots",
        "/api/v1/graph/neighborhood?ref=component:default/a",
        "/api/v1/graph/path?from=component:default/a&to=component:default/d",
        "/api/v1/whatif?remove=component:default/a",
    ] {
        let document = served.json(uri).await;
        assert_eq!(document["snapshot"], coverage["snapshot"], "{uri}");
        assert_eq!(document["analysis"], coverage["analysis"], "{uri}");
        assert_eq!(document["toolVersion"], coverage["toolVersion"], "{uri}");
        assert!(!document["data"].is_null(), "{uri}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Neighborhood cap and truncation marker
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn small_neighborhood_returned_whole() {
    let served = Served::fixtures(&["star"]);
    let document = served
        .json("/api/v1/graph/neighborhood?ref=resource:default/h&depth=1")
        .await;
    let data = &document["data"];
    let leaves: Vec<String> = (1..=5).map(|leaf| component(&format!("s{leaf}"))).collect();
    let mut expected = leaves.clone();
    expected.push("resource:default/h".to_owned());
    assert_eq!(strings(&data["nodes"], "ref"), expected);
    let edges = data["edges"].as_array().expect("edges");
    assert_eq!(edges.len(), 5);
    for (edge, leaf) in edges.iter().zip(&leaves) {
        assert_eq!(edge["source"], leaf.as_str(), "the leaf requires the hub");
        assert_eq!(edge["target"], "resource:default/h");
        assert_eq!(
            edge["id"],
            format!("{leaf} infrastructure resource:default/h")
        );
        assert_eq!(edge["class"], "infrastructure");
    }
    assert_eq!(data["truncated"], false);
    assert_eq!(data["truncatedBy"], json!([]));
    assert_eq!(data["hiddenEdges"], 0);
    assert_eq!(data["returned"], json!({"nodes": 6, "edges": 5}));
    for node in data["nodes"].as_array().expect("nodes") {
        assert_eq!(node["hiddenNeighbors"], 0, "{node}");
    }
    // What was asked is stated, the defaults included.
    assert_eq!(
        data["query"],
        json!({
            "ref": "resource:default/h",
            "depth": 1,
            "direction": "both",
            "classes": ["technical", "infrastructure", "api-consumption", "api-provision"],
            "limit": 500
        })
    );
    // `depth=1` is the default, and a node says what the explorer shows of it.
    let default = served
        .json("/api/v1/graph/neighborhood?ref=resource:default/h")
        .await;
    assert_eq!(default, document);
    let hub = &data["nodes"][5];
    assert_eq!(
        (
            hub["kind"].clone(),
            hub["type"].clone(),
            hub["name"].clone()
        ),
        (json!("resource"), json!("database"), json!("h"))
    );
    assert_eq!(hub["owner"], "group:default/team-star");
    assert_eq!(hub["system"], "system:default/star");
    assert_eq!(hub["distance"], 0);
    assert!(hub["labels"].is_array());
    // Owners and systems are attributes: no edge joins a node to one.
    for edge in edges {
        for end in ["source", "target"] {
            let end = edge[end].as_str().expect("a ref");
            assert!(!end.starts_with("group:") && !end.starts_with("system:"));
        }
    }
}

#[tokio::test]
async fn capped_neighborhood_on_the_large_fixture() {
    let served = large();
    let top = served.json("/api/v1/targets?sort=-fan-in&limit=1").await;
    let hub = top["data"]["targets"][0]["ref"].as_str().expect("a ref");
    let uri = format!("/api/v1/graph/neighborhood?ref={}&depth=3", encoded(hub));
    let answer = served.get(&uri).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    let data = &answer.json()["data"];
    let (nodes, edges) = (
        data["nodes"].as_array().expect("nodes"),
        data["edges"].as_array().expect("edges"),
    );
    assert!(nodes.len() + edges.len() <= 500);
    assert!(nodes.len() + edges.len() > 400, "the limit is what cut it");
    assert_eq!(
        data["returned"],
        json!({"nodes": nodes.len(), "edges": edges.len()})
    );
    assert_eq!(data["truncated"], true);
    assert!(
        data["truncatedBy"]
            .as_array()
            .expect("reasons")
            .contains(&json!("limit"))
    );
    let hidden: u64 = nodes
        .iter()
        .map(|node| node["hiddenNeighbors"].as_u64().expect("a count"))
        .sum();
    assert!(hidden > 0);
    assert!(
        nodes
            .iter()
            .any(|node| node["hiddenNeighbors"].as_u64() > Some(0))
    );
    // Every edge joins two returned nodes, and the centre is one of the nodes.
    let returned: BTreeSet<&str> = nodes
        .iter()
        .map(|node| node["ref"].as_str().expect("a ref"))
        .collect();
    assert!(returned.contains(hub));
    for edge in edges {
        assert!(returned.contains(edge["source"].as_str().expect("a ref")));
        assert!(returned.contains(edge["target"].as_str().expect("a ref")));
    }
    // The same request, the same bytes.
    assert_eq!(served.get(&uri).await.body, answer.body);
}

#[tokio::test]
async fn depth_above_the_maximum() {
    let served = Served::fixtures(&["star"]);
    for depth in ["4", "0", "-1", "", "two", "3.0", "99999999999"] {
        let document = served
            .get(&format!(
                "/api/v1/graph/neighborhood?ref=resource:default/h&depth={depth}"
            ))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], "depth", "{depth}");
        assert!(
            document["detail"]
                .as_str()
                .expect("a detail")
                .contains("depth")
        );
    }
    for depth in 1..=3 {
        let document = served
            .json(&format!(
                "/api/v1/graph/neighborhood?ref=resource:default/h&depth={depth}"
            ))
            .await;
        assert_eq!(document["data"]["query"]["depth"], depth);
    }
}

#[tokio::test]
async fn limit_given_by_the_client() {
    let served = Served::fixtures(&["star"]);
    let uri = "/api/v1/graph/neighborhood?ref=resource:default/h&depth=1&limit=7";
    let answer = served.get(uri).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    let data = &answer.json()["data"];
    // The hub and the first 3 of its 5 dependents, in the order of their refs.
    assert_eq!(
        strings(&data["nodes"], "ref"),
        [
            component("s1"),
            component("s2"),
            component("s3"),
            "resource:default/h".to_owned()
        ]
    );
    // The 3 edges between them, and no edge without both its ends.
    assert_eq!(
        strings(&data["edges"], "source"),
        ["s1", "s2", "s3"].map(component)
    );
    assert_eq!(
        strings(&data["edges"], "target"),
        ["resource:default/h"; 3].map(str::to_owned)
    );
    assert_eq!(data["returned"], json!({"nodes": 4, "edges": 3}));
    assert_eq!(data["truncated"], true);
    assert_eq!(data["truncatedBy"], json!(["limit"]));
    assert_eq!(data["hiddenEdges"], 0);
    let hidden: Vec<&Value> = data["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .map(|node| &node["hiddenNeighbors"])
        .collect();
    assert_eq!(hidden, [0, 0, 0, 2]);
    // The limit applied is stated, and the same request gives the same bytes.
    assert_eq!(data["query"]["limit"], 7);
    assert_eq!(served.get(uri).await.body, answer.body);
}

#[tokio::test]
async fn the_centre_is_returned_at_the_smallest_limit() {
    let served = Served::fixtures(&["star"]);
    // A dependent costs its node and its edge: with room for one element more than the
    // centre, neither is returned.
    for limit in [1, 2] {
        let document = served
            .json(&format!(
                "/api/v1/graph/neighborhood?ref=resource:default/h&limit={limit}"
            ))
            .await;
        let data = &document["data"];
        assert_eq!(strings(&data["nodes"], "ref"), ["resource:default/h"]);
        assert_eq!(data["edges"], json!([]));
        assert_eq!(data["nodes"][0]["hiddenNeighbors"], 5);
        assert_eq!(data["truncated"], true);
        assert_eq!(data["truncatedBy"], json!(["limit"]));
    }
    // 6 nodes and 5 edges: 11 elements are the whole neighbourhood.
    let whole = served
        .json("/api/v1/graph/neighborhood?ref=resource:default/h&limit=11")
        .await;
    assert_eq!(whole["data"]["truncated"], false);
    assert_eq!(whole["data"]["returned"], json!({"nodes": 6, "edges": 5}));
}

#[tokio::test]
async fn limit_outside_its_range() {
    let served = Served::fixtures(&["star"]);
    for limit in [
        "0",
        "501",
        "-1",
        "",
        "ten",
        "7.0",
        "99999999999999999999999",
    ] {
        let document = served
            .get(&format!(
                "/api/v1/graph/neighborhood?ref=resource:default/h&limit={limit}"
            ))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], "limit", "{limit}");
        assert!(
            document["detail"]
                .as_str()
                .expect("a detail")
                .contains("limit")
        );
    }
    // Given twice, neither is chosen.
    let twice = served
        .get("/api/v1/graph/neighborhood?ref=resource:default/h&limit=7&limit=9")
        .await
        .assert_problem(400);
    assert_eq!(twice["parameter"], "limit");
}

#[tokio::test]
async fn request_without_a_limit() {
    async fn assert_same_bytes(served: &Served, uri: &str) {
        let without = served.get(uri).await;
        assert_eq!(without.status, 200, "{uri}: {}", without.text());
        let greatest = served.get(&format!("{uri}&limit=500")).await;
        assert_eq!(greatest.body, without.body, "{uri}");
    }
    let star = Served::fixtures(&["star"]);
    assert_same_bytes(&star, "/api/v1/graph/neighborhood?ref=resource:default/h").await;
    // And where 500 is what cuts the answer.
    let served = large();
    let top = served.json("/api/v1/targets?sort=-fan-in&limit=1").await;
    let hub = top["data"]["targets"][0]["ref"].as_str().expect("a ref");
    let uri = format!("/api/v1/graph/neighborhood?ref={}&depth=3", encoded(hub));
    assert_same_bytes(served, &uri).await;
}

#[tokio::test]
async fn a_neighborhood_follows_the_direction_and_the_classes_asked() {
    // `a → b → c → d`, around `b`.
    let chain = Served::fixtures(&["linear-chain"]);
    let around = |parameters: &'static str| {
        let chain = &chain;
        async move {
            chain
                .json(&format!(
                    "/api/v1/graph/neighborhood?ref=component:default/b&{parameters}"
                ))
                .await["data"]
                .clone()
        }
    };
    let dependents = around("direction=dependents&depth=3").await;
    assert_eq!(
        strings(&dependents["nodes"], "ref"),
        [component("a"), component("b")]
    );
    assert_eq!(dependents["truncated"], false);
    let dependencies = around("direction=dependencies&depth=3").await;
    assert_eq!(
        strings(&dependencies["nodes"], "ref"),
        [component("b"), component("c"), component("d")]
    );
    let both = around("direction=both&depth=1").await;
    assert_eq!(
        strings(&both["nodes"], "ref"),
        [component("a"), component("b"), component("c")]
    );
    // `c` requires `d`, one edge beyond the depth: the response says it is partial.
    assert_eq!(both["truncated"], true);
    assert_eq!(both["truncatedBy"], json!(["depth"]));
    let hidden: Vec<(String, u64)> = both["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .map(|node| {
            (
                node["ref"].as_str().expect("a ref").to_owned(),
                node["hiddenNeighbors"].as_u64().expect("a count"),
            )
        })
        .filter(|(_, hidden)| *hidden > 0)
        .collect();
    assert_eq!(hidden, [(component("c"), 1)]);
    let refused = chain
        .get("/api/v1/graph/neighborhood?ref=component:default/b&direction=up")
        .await
        .assert_problem(400);
    assert_eq!(refused["parameter"], "direction");

    // The shared database is required by infrastructure edges.
    let shared = Served::fixtures(&["shared-database"]);
    let database = |parameters: &'static str| {
        let shared = &shared;
        async move {
            shared
                .get(&format!(
                    "/api/v1/graph/neighborhood?ref=resource:default/db{parameters}"
                ))
                .await
        }
    };
    let all = database("").await.json()["data"].clone();
    let classes: BTreeSet<String> = strings(&all["edges"], "class").into_iter().collect();
    assert!(classes.contains("infrastructure"), "{classes:?}");
    let without = database("&classes=technical,api-consumption,api-provision")
        .await
        .json()["data"]
        .clone();
    assert!(
        strings(&without["edges"], "class")
            .iter()
            .all(|class| class != "infrastructure")
    );
    assert!(
        without["nodes"].as_array().expect("nodes").len()
            < all["nodes"].as_array().expect("nodes").len()
    );
    assert_eq!(
        without["query"]["classes"],
        json!(["technical", "api-consumption", "api-provision"])
    );
    // Repeated is the same as separated by commas.
    let repeated =
        database("&classes=technical&classes=api-consumption&classes=api-provision").await;
    assert_eq!(repeated.json()["data"], without);
    // Ownership and containment are not classes of the graph, and no class is not all.
    for classes in [
        "ownership",
        "containment",
        "technical,unknown",
        "",
        ",",
        "Technical",
    ] {
        let refused = database(match classes {
            "ownership" => "&classes=ownership",
            "containment" => "&classes=containment",
            "technical,unknown" => "&classes=technical,unknown",
            "" => "&classes=",
            "," => "&classes=,",
            _ => "&classes=Technical",
        })
        .await
        .assert_problem(400);
        assert_eq!(refused["parameter"], "classes", "{classes}");
    }
    // A ref the snapshot does not hold, and one that is not a node of the projection.
    shared
        .get("/api/v1/graph/neighborhood?ref=resource:default/none")
        .await
        .assert_problem(404);
    let group = shared
        .get("/api/v1/graph/neighborhood?ref=group:default/team-data")
        .await
        .assert_problem(400);
    assert_eq!(group["parameter"], "ref");
    assert!(
        group["detail"]
            .as_str()
            .expect("a detail")
            .contains("not in the dependency projection")
    );
    let missing = shared
        .get("/api/v1/graph/neighborhood")
        .await
        .assert_problem(400);
    assert_eq!(missing["parameter"], "ref");
}

// ---------------------------------------------------------------------------------------
// Requirement: Dependency path endpoint
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn path_along_the_chain() {
    let served = Served::fixtures(&["linear-chain"]);
    let document = served
        .json("/api/v1/graph/path?from=component:default/a&to=component:default/d")
        .await;
    let data = &document["data"];
    assert_eq!(data["found"], true);
    assert_eq!(
        strings(&data["nodes"], "ref"),
        ["a", "b", "c", "d"].map(component)
    );
    assert_eq!(
        data["edgeIds"],
        json!([
            "component:default/a technical component:default/b",
            "component:default/b technical component:default/c",
            "component:default/c technical component:default/d"
        ])
    );
    assert_eq!(data["length"], 3);
    assert_eq!(
        (data["from"].clone(), data["to"].clone()),
        (json!(component("a")), json!(component("d")))
    );
    assert!(data.get("statement").is_none());
}

#[tokio::test]
async fn against_the_arrow() {
    let served = Served::fixtures(&["linear-chain"]);
    let answer = served
        .get("/api/v1/graph/path?from=component:default/d&to=component:default/a")
        .await;
    assert_eq!(answer.status, 200, "never 404: {}", answer.text());
    let document = answer.json();
    let data = &document["data"];
    assert_eq!(data["found"], false);
    assert_eq!(data["statement"], "no declared dependency path");
    assert!(data.get("nodes").is_none() && data.get("edgeIds").is_none());
    assert!(data.get("length").is_none());
    // Nothing of the other direction: no node of the chain between the two is named.
    let text = data.to_string();
    assert!(
        !text.contains("default/b") && !text.contains("default/c"),
        "{text}"
    );
    for word in ["reverse", "alternative", "fallback", "redundan"] {
        assert!(!text.contains(word), "{text}");
    }
    assert_eq!(document["snapshot"]["id"], served.ids[0].as_str());
}

#[tokio::test]
async fn a_path_between_refs_the_snapshot_does_not_hold_is_not_found() {
    let served = Served::fixtures(&["linear-chain"]);
    for uri in [
        "/api/v1/graph/path?from=component:default/none&to=component:default/a",
        "/api/v1/graph/path?from=component:default/a&to=component:default/none",
    ] {
        let document = served.get(uri).await.assert_problem(404);
        assert_eq!(document["type"], "urn:target:problem:not-found");
    }
    // In the snapshot and outside the projection, or of an excluded type: invalid, with
    // the parameter at fault.
    for (uri, parameter) in [
        (
            "from=group:default/team-linear-chain&to=component:default/a",
            "from",
        ),
        (
            "from=component:default/a&to=group:default/team-linear-chain",
            "to",
        ),
        (
            "from=component:default/extra-lib&to=component:default/a",
            "from",
        ),
        (
            "from=component:default/a&to=component:default/extra-lib",
            "to",
        ),
    ] {
        let document = served
            .get(&format!("/api/v1/graph/path?{uri}"))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], parameter, "{uri}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Overview aggregated by system and domain
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn shared_database_by_system() {
    let served = Served::fixtures(&["shared-database"]);
    let document = served.json("/api/v1/graph/overview").await;
    let by_system = &document["data"]["bySystem"];
    let system = |name: &str| json!(format!("system:default/{name}"));
    let group = |name: &str, nodes: u64| json!({"ref": system(name), "label": format!("system:default/{name}"), "nodes": nodes});
    assert_eq!(
        by_system["groups"],
        json!([
            group("data", 1),
            group("orders", 2),
            group("payments", 1),
            group("shipping", 1),
            group("storefront", 1),
            {"ref": null, "label": "not declared", "nodes": 4}
        ])
    );
    let edge = |source: &str, target: &str, edges: u64| json!({"source": system(source), "target": system(target), "edges": edges});
    assert_eq!(
        by_system["edges"],
        json!([
            edge("orders", "data", 2),
            edge("payments", "data", 1),
            edge("shipping", "data", 1),
            edge("storefront", "orders", 2),
            edge("storefront", "payments", 1),
            edge("storefront", "shipping", 1)
        ])
    );
    // The four without a system are the unmasked nodes of the island beside the shape.
    let unassigned = served.json("/api/v1/targets?limit=500").await;
    let mut without_system: Vec<String> = unassigned["data"]["targets"]
        .as_array()
        .expect("targets")
        .iter()
        .filter(|target| target["system"].is_null())
        .map(|target| target["name"].as_str().expect("a name").to_owned())
        .collect();
    without_system.sort();
    assert_eq!(
        without_system,
        ["extra-api", "extra-p1", "extra-p2", "extra-svc"]
    );
    // What is left out is counted: the library, and the edges at it.
    assert_eq!(document["data"]["excludedNodes"], 1);
    assert_eq!(document["analysis"]["excludedCounts"]["library"], 1);
    assert!(document["data"]["excludedEdges"].is_u64());
}

#[tokio::test]
async fn shared_database_by_domain() {
    let served = Served::fixtures(&["shared-database"]);
    let document = served.json("/api/v1/graph/overview").await;
    let by_domain = &document["data"]["byDomain"];
    assert_eq!(
        by_domain["groups"],
        json!([
            {"ref": "domain:default/retail", "label": "domain:default/retail", "nodes": 6},
            {"ref": null, "label": "not declared", "nodes": 4}
        ])
    );
    assert_eq!(by_domain["edges"], json!([]), "no edge joins the two");
}

// ---------------------------------------------------------------------------------------
// Requirement: What-if request limits
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn too_many_removals() {
    let served = Served::fixtures(&["star"]);
    let removals = |nodes: usize, edges: usize| -> String {
        let mut parameters: Vec<String> = (0..nodes)
            .map(|node| format!("remove=component:default/n{node}"))
            .collect();
        parameters.extend((0..edges).map(|edge| {
            format!("removeEdge=component:default/e{edge}%20technical%20resource:default/h")
        }));
        format!("/api/v1/whatif?{}", parameters.join("&"))
    };
    for (nodes, edges) in [(51, 0), (0, 51), (26, 25), (120, 0)] {
        let document = served
            .get(&removals(nodes, edges))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], "remove", "{nodes} and {edges}");
        assert!(
            document["detail"]
                .as_str()
                .expect("a detail")
                .contains("50")
        );
    }
    // Fifty are read: the first names nothing of the snapshot.
    served.get(&removals(50, 0)).await.assert_problem(404);
    served.get(&removals(25, 25)).await.assert_problem(404);
    // None is refused too.
    for uri in [
        "/api/v1/whatif",
        "/api/v1/whatif?recomputeBetweenness=true",
        "/api/v1/whatif?remove=",
    ] {
        let document = served.get(uri).await.assert_problem(400);
        assert_eq!(document["parameter"], "remove", "{uri}");
    }
    let refused = served
        .get("/api/v1/whatif?remove=resource:default/h&recomputeBetweenness=yes")
        .await
        .assert_problem(400);
    assert_eq!(refused["parameter"], "recomputeBetweenness");
}

#[tokio::test]
async fn over_the_concurrency_bound() {
    // A gate that says when a computation has its place, and holds it until released.
    let (entered, has_entered) = mpsc::channel::<()>();
    let (release, released) = mpsc::channel::<()>();
    let (entered, released) = (Mutex::new(entered), Mutex::new(released));
    let gate = Gate::new(move || {
        // Only the first computation is waited for: later ones find nobody listening.
        let _ = entered.lock().expect("the gate").send(());
        released
            .lock()
            .expect("the gate")
            .recv()
            .expect("the test releases");
    });
    let mut served = Served::with(Settings {
        limits: Limits {
            whatif_concurrency: 1,
            ..Limits::default()
        },
        whatif_gate: Some(gate),
        ..Settings::default()
    });
    served.ingest(&fixture_dir("bridge"));
    let uri = format!("/api/v1/whatif?removeEdge={}", encoded(BRIDGE_EDGE));

    let app = served.app.clone();
    let first = {
        let uri = uri.clone();
        tokio::spawn(async move { serve_support::get(&app, &uri).await })
    };
    tokio::task::spawn_blocking(move || has_entered.recv().expect("the first computes"))
        .await
        .expect("the wait ends");

    // One computation is in progress: a second request is refused, not queued.
    let second = served.get(&uri).await;
    let document = second.assert_problem(503);
    assert_eq!(document["type"], "urn:target:problem:busy");
    let retry_after: u64 = second
        .header("retry-after")
        .expect("a Retry-After header")
        .parse()
        .expect("seconds");
    assert!(retry_after >= 1);
    // What is not a what-if is still answered.
    assert_eq!(served.get("/api/v1/targets").await.status, 200);
    // A request that can be refused without computing takes no place.
    served.get("/api/v1/whatif").await.assert_problem(400);

    // The first still completes.
    release.send(()).expect("the gate listens");
    let first = first.await.expect("the first request ends");
    assert_eq!(first.status, 200, "{}", first.text());
    assert_eq!(
        first.json()["data"]["removed"]["edges"][0]["id"],
        BRIDGE_EDGE
    );
    // And its place is free again.
    release.send(()).expect("the gate listens");
    assert_eq!(served.get(&uri).await.status, 200);
}

#[tokio::test]
async fn removal_outside_the_dependency_projection() {
    let served = Served::fixtures(&["shared-database"]);
    let document = served
        .get("/api/v1/whatif?remove=group:default/team-data")
        .await
        .assert_problem(400);
    assert_eq!(document["parameter"], "remove");
    let detail = document["detail"].as_str().expect("a detail");
    assert!(
        detail.contains("the entity is not in the dependency projection"),
        "{detail}"
    );
    assert!(detail.contains("group:default/team-data"), "{detail}");
    // An ownership edge is in the snapshot and not in the projection.
    let edge = "resource:default/db ownership group:default/team-data";
    let document = served
        .get(&format!("/api/v1/whatif?removeEdge={}", encoded(edge)))
        .await
        .assert_problem(400);
    assert_eq!(document["parameter"], "removeEdge");
    assert!(
        document["detail"]
            .as_str()
            .expect("a detail")
            .contains("not in the dependency projection")
    );
}

#[tokio::test]
async fn a_removal_the_snapshot_does_not_hold_is_not_found() {
    let served = Served::fixtures(&["shared-database"]);
    for uri in [
        "/api/v1/whatif?remove=resource:default/none".to_owned(),
        format!(
            "/api/v1/whatif?removeEdge={}",
            encoded("component:default/o1 technical resource:default/none")
        ),
        "/api/v1/whatif?removeEdge=not-an-edge".to_owned(),
    ] {
        let document = served.get(&uri).await.assert_problem(404);
        assert_eq!(document["type"], "urn:target:problem:not-found", "{uri}");
    }
    // The same thing twice, or an edge with one of its ends: invalid.
    let twice = served
        .get("/api/v1/whatif?remove=resource:default/db&remove=Resource:default/DB")
        .await
        .assert_problem(400);
    assert_eq!(twice["parameter"], "remove");
    let edge = encoded("component:default/o1 infrastructure resource:default/db");
    let with_its_end = served
        .get(&format!(
            "/api/v1/whatif?remove=resource:default/db&removeEdge={edge}"
        ))
        .await
        .assert_problem(400);
    assert_eq!(with_its_end["parameter"], "removeEdge");
}

#[tokio::test]
async fn snapshot_unchanged_by_what_if() {
    let served = Served::fixtures(&["bridge"]);
    let before = served.get("/api/v1/targets").await;
    let listed = served.get("/api/v1/snapshots").await;
    let whatif = served
        .json(&format!(
            "/api/v1/whatif?removeEdge={}",
            encoded(BRIDGE_EDGE)
        ))
        .await;
    assert_eq!(whatif["data"]["removed"]["edges"][0]["id"], BRIDGE_EDGE);
    let after = served.get("/api/v1/targets").await;
    assert_eq!(after.status, 200);
    assert_eq!(after.body, before.body);
    assert_eq!(whatif["snapshot"]["id"], after.json()["snapshot"]["id"]);
    assert_eq!(served.get("/api/v1/snapshots").await.body, listed.body);
    // With the betweenness recomputed, and with a node: the same.
    let recomputed = served
        .json("/api/v1/whatif?remove=component:default/l1&recomputeBetweenness=true")
        .await;
    assert_eq!(recomputed["data"]["query"]["recomputeBetweenness"], true);
    assert_eq!(served.get("/api/v1/targets").await.body, before.body);
}

// ---------------------------------------------------------------------------------------
// Requirement: CLI JSON and HTTP bodies are one document
// ---------------------------------------------------------------------------------------

/// The what-if half of "Dossier and what-if of the bridge". The dossier half is in
/// `serve_api.rs`.
#[tokio::test]
async fn whatif_of_the_bridge() {
    let served = Served::fixtures(&["bridge"]);
    let answer = served
        .get(&format!(
            "/api/v1/whatif?removeEdge={}",
            encoded(BRIDGE_EDGE)
        ))
        .await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    let command = served.command(&[
        "whatif",
        "--remove-edge",
        "component:default/l1,technical,component:default/r1",
        "--format",
        "json",
    ]);
    assert_one_document(&answer.text(), &command, FIRST_SEEN);
    // With nodes and the betweenness recomputed.
    let answer = served
        .get("/api/v1/whatif?remove=component:default/l1&remove=component:default/r1&recomputeBetweenness=true")
        .await;
    let command = served.command(&[
        "whatif",
        "--remove",
        "component:default/l1",
        "component:default/r1",
        "--recompute-betweenness",
        "--format",
        "json",
    ]);
    assert_one_document(&answer.text(), &command, FIRST_SEEN);
}

#[tokio::test]
async fn diff_is_the_document_of_the_command() {
    let served = Served::fixtures(&["star", "cycle"]);
    let (a, b) = (served.ids[0].as_str(), served.ids[1].as_str());
    let uri = format!("/api/v1/snapshots/diff?from={a}&to={b}");
    let answer = served.get(&uri).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert_eq!(answer.header("content-type"), Some("application/json"));
    let command = served.command(&["diff", a, b, "--format", "json"]);
    // The whole document, byte for byte: a diff states no last-seen time.
    assert_eq!(answer.text(), serve_support::compact(&command));
    assert!(!answer.text().contains("lastSeenAt"));
    // The same pair, the same bytes, and the other way round is another diff.
    assert_eq!(served.get(&uri).await.body, answer.body);
    let reversed = served
        .json(&format!("/api/v1/snapshots/diff?from={b}&to={a}"))
        .await;
    let forward = answer.json();
    assert_eq!(
        reversed["data"]["nodes"]["added"],
        forward["data"]["nodes"]["removed"]
    );
    assert_eq!(reversed["from"]["id"], b);
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot diff endpoint
// ---------------------------------------------------------------------------------------

/// `linear-chain`, and one component more that depends on `a`.
fn chain_and_one_more(served: &Served) -> std::path::PathBuf {
    let chain = std::fs::read_to_string(fixture_dir("linear-chain").join("entities.yaml"))
        .expect("the fixture");
    served.source(
        "one-more",
        &format!(
            "{chain}---
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: one-more
  namespace: default
spec:
  type: service
  lifecycle: production
  dependsOn:
    - component:default/a
relations:
  - type: dependsOn
    targetRef: component:default/a
"
        ),
    )
}

#[tokio::test]
async fn one_dependency_added() {
    let mut served = Served::fixtures(&["linear-chain"]);
    let more = chain_and_one_more(&served);
    served.ingest(&more);
    let (a, b) = (served.ids[0].as_str(), served.ids[1].as_str());
    assert_ne!(a, b);
    let document = served
        .json(&format!("/api/v1/snapshots/diff?from={a}&to={b}"))
        .await;
    assert_eq!(document["from"]["id"], a);
    assert_eq!(document["to"]["id"], b);
    let data = &document["data"];
    assert_eq!(data["sameSnapshot"], false);
    assert_eq!(
        data["nodes"]["added"],
        json!(["component:default/one-more"])
    );
    assert_eq!(
        data["edges"]["added"],
        json!(["component:default/one-more technical component:default/a"])
    );
    for records in ["nodes", "edges"] {
        assert_eq!(data[records]["removed"], json!([]), "{records}");
        assert_eq!(data[records]["changed"], json!([]), "{records}");
    }
    // Two snapshots the service holds, or not: the diff reads the data directory.
    let same = served
        .json(&format!("/api/v1/snapshots/diff?from={a}&to={a}"))
        .await;
    assert_eq!(same["data"]["sameSnapshot"], true);
    assert_eq!(
        same["data"]["nodes"],
        json!({"added": [], "removed": [], "changed": []})
    );
}

#[tokio::test]
async fn unknown_side() {
    let served = Served::fixtures(&["linear-chain"]);
    let a = served.ids[0].as_str();
    let never = "ab".repeat(32);
    for uri in [
        format!("/api/v1/snapshots/diff?from={a}&to={never}"),
        format!("/api/v1/snapshots/diff?from={never}&to={a}"),
    ] {
        let document = served.get(&uri).await.assert_problem(404);
        assert_eq!(document["type"], "urn:target:problem:not-found");
        assert!(!document.to_string().contains(&never));
    }
    for (uri, parameter) in [
        (format!("/api/v1/snapshots/diff?from={a}"), "to"),
        (format!("/api/v1/snapshots/diff?to={a}"), "from"),
        ("/api/v1/snapshots/diff".to_owned(), "from"),
        (format!("/api/v1/snapshots/diff?from={a}&to="), "to"),
        (
            format!("/api/v1/snapshots/diff?from={a}&to={a}&to={a}"),
            "to",
        ),
    ] {
        let document = served.get(&uri).await.assert_problem(400);
        assert_eq!(document["parameter"], parameter, "{uri}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Problem JSON errors
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn missing_required_parameter() {
    let served = Served::fixtures(&["linear-chain"]);
    let document = served
        .get("/api/v1/graph/path?from=component:default/a")
        .await
        .assert_problem(400);
    assert_eq!(document["parameter"], "to");
    assert!(
        document["detail"]
            .as_str()
            .expect("a detail")
            .contains("`to`")
    );
    for (uri, parameter) in [
        ("/api/v1/graph/path?to=component:default/a", "from"),
        ("/api/v1/graph/path", "from"),
        ("/api/v1/graph/path?from=component:default/a&to=", "to"),
        ("/api/v1/graph/neighborhood?depth=2", "ref"),
        ("/api/v1/whatif", "remove"),
        ("/api/v1/snapshots/diff", "from"),
    ] {
        let document = served.get(uri).await.assert_problem(400);
        assert_eq!(document["parameter"], parameter, "{uri}");
    }
}

/// Before the first snapshot every data endpoint answers `503`, whatever the request asks.
#[tokio::test]
async fn no_snapshot_yet() {
    let served = Served::with(Settings::default());
    let id = "ab".repeat(32);
    for uri in [
        "/api/v1/graph/overview".to_owned(),
        "/api/v1/graph/neighborhood".to_owned(),
        "/api/v1/graph/neighborhood?ref=component:default/a&depth=9".to_owned(),
        "/api/v1/graph/path".to_owned(),
        "/api/v1/graph/path?from=component:default/a&to=component:default/b".to_owned(),
        "/api/v1/whatif".to_owned(),
        "/api/v1/whatif?remove=component:default/a".to_owned(),
        "/api/v1/snapshots/diff".to_owned(),
        format!("/api/v1/snapshots/diff?from={id}&to={id}"),
    ] {
        let document = served.get(&uri).await.assert_problem(503);
        assert_eq!(document["type"], "urn:target:problem:no-snapshot", "{uri}");
    }
}

// ---------------------------------------------------------------------------------------
// What a request cannot make the service do
// ---------------------------------------------------------------------------------------

/// A `detail` repeats at most a bounded, escaped part of what the client sent.
#[tokio::test]
async fn no_error_reflects_what_was_sent_beyond_a_bounded_escaped_echo() {
    let served = Served::fixtures(&["diamond"]);
    let markup = "<script>alert(1)</script>\"'&\u{7f}\u{e9}";
    let long = format!("component:default/{}", "a".repeat(300));
    for sent in [markup, long.as_str()] {
        let value = encoded(sent);
        for uri in [
            format!("/api/v1/graph/neighborhood?ref={value}"),
            format!("/api/v1/graph/neighborhood?ref=component:default/a&depth={value}"),
            format!("/api/v1/graph/neighborhood?ref=component:default/a&direction={value}"),
            format!("/api/v1/graph/neighborhood?ref=component:default/a&classes={value}"),
            format!("/api/v1/graph/path?from={value}&to=component:default/a"),
            format!("/api/v1/graph/path?from=component:default/a&to={value}"),
            format!("/api/v1/graph/overview?snapshot={value}"),
            format!("/api/v1/whatif?remove={value}"),
            format!("/api/v1/whatif?removeEdge={value}"),
            format!("/api/v1/whatif?remove=component:default/a&remove={value}"),
            format!("/api/v1/whatif?remove=component:default/a&recomputeBetweenness={value}"),
            format!("/api/v1/snapshots/diff?from={value}&to={value}"),
        ] {
            let answer = served.get(&uri).await;
            assert!(answer.status.is_client_error(), "{uri}: {}", answer.status);
            let document = answer.assert_problem(answer.status.as_u16());
            let text = answer.text();
            for raw in [
                "<script>",
                "</script>",
                "alert(1)<",
                "\u{7f}",
                "\u{e9}",
                "'&",
            ] {
                assert!(!text.contains(raw), "`{raw}` in {text}");
            }
            assert!(!text.contains(&"a".repeat(80)), "{text}");
            let detail = document["detail"].as_str().unwrap_or_default();
            assert!(detail.chars().count() <= 400, "{detail}");
        }
    }
    // A value longer than the limit is refused before it is read.
    let too_long = "a".repeat(513);
    for (uri, parameter) in [
        (format!("/api/v1/graph/neighborhood?ref={too_long}"), "ref"),
        (
            format!("/api/v1/graph/path?from={too_long}&to=component:default/a"),
            "from",
        ),
        (format!("/api/v1/whatif?remove={too_long}"), "remove"),
        (
            format!("/api/v1/whatif?removeEdge={too_long}"),
            "removeEdge",
        ),
        (
            format!("/api/v1/snapshots/diff?from={too_long}&to={too_long}"),
            "from",
        ),
    ] {
        let document = served.get(&uri).await.assert_problem(400);
        assert_eq!(document["parameter"], parameter, "{uri}");
        assert!(!document.to_string().contains(&too_long));
    }
}

/// Over HTTP a snapshot is named by its id and nothing else: `snapshot`, `from` and `to`
/// never read a path a caller names.
#[tokio::test]
async fn a_snapshot_is_named_by_its_id_never_by_a_path() {
    let served = Served::fixtures(&["diamond"]);
    let id = served.ids[0].as_str();
    let file = served.dir.store().snapshot_path(&served.ids[0]);
    assert!(file.is_file());
    let file = file.to_str().expect("a path").to_owned();
    let relative = format!("./{id}.json");
    for value in [
        file.as_str(),
        relative.as_str(),
        "latest",
        "/etc/passwd",
        "../../../etc/passwd",
        "file:///etc/passwd",
        &id[..63],
    ] {
        let value = encoded(value);
        for (uri, parameter) in [
            (
                format!("/api/v1/snapshots/diff?from={value}&to={id}"),
                "from",
            ),
            (format!("/api/v1/snapshots/diff?from={id}&to={value}"), "to"),
            (
                format!("/api/v1/snapshots/diff?from={id}&to={id}&snapshot={value}"),
                "snapshot",
            ),
            (
                format!("/api/v1/graph/overview?snapshot={value}"),
                "snapshot",
            ),
            (
                format!("/api/v1/graph/neighborhood?ref=component:default/a&snapshot={value}"),
                "snapshot",
            ),
            (
                format!(
                    "/api/v1/graph/path?from=component:default/a&to=component:default/d&snapshot={value}"
                ),
                "snapshot",
            ),
            (
                format!("/api/v1/whatif?remove=component:default/a&snapshot={value}"),
                "snapshot",
            ),
        ] {
            let document = served.get(&uri).await.assert_problem(400);
            assert_eq!(document["parameter"], parameter, "{uri}");
            assert!(!document.to_string().contains("passwd"));
        }
    }
    // The id itself is read.
    assert_eq!(
        served
            .get(&format!(
                "/api/v1/snapshots/diff?from={id}&to={id}&snapshot={id}"
            ))
            .await
            .status,
        200
    );
}

/// A pinned graph query answers from the snapshot it names.
#[tokio::test]
async fn the_graph_endpoints_answer_from_the_pinned_snapshot() {
    let served = Served::fixtures(&["star", "linear-chain"]);
    let (star, chain) = (served.ids[0].as_str(), served.ids[1].as_str());
    let pinned = served
        .json(&format!(
            "/api/v1/graph/neighborhood?ref=resource:default/h&snapshot={star}"
        ))
        .await;
    assert_eq!(pinned["snapshot"]["id"], star);
    served
        .get("/api/v1/graph/neighborhood?ref=resource:default/h")
        .await
        .assert_problem(404);
    let overview = served
        .json(&format!("/api/v1/graph/overview?snapshot={star}"))
        .await;
    assert_eq!(overview["snapshot"]["id"], star);
    assert_eq!(
        served.json("/api/v1/graph/overview").await["snapshot"]["id"],
        chain
    );
    let whatif = served
        .json(&format!(
            "/api/v1/whatif?remove=resource:default/h&snapshot={star}"
        ))
        .await;
    assert_eq!(whatif["snapshot"]["id"], star);
    let path = served
        .json(&format!(
            "/api/v1/graph/path?from=component:default/s1&to=resource:default/h&snapshot={star}"
        ))
        .await;
    assert_eq!(path["data"]["found"], true);
}
