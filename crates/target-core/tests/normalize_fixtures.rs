//! The scenarios of spec `canonical-graph-model`, from "Node identity" through "Edge
//! provenance", on the fixture entity files. One test per scenario, named after it. The
//! scenarios of the definition requirements are in `api_definitions.rs`.
//!
//! The entity files are read here, in the test: `target-core` itself does no IO.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde_json::Value;
use target_core::model::{
    Content, DECLARED_BY_UNKNOWN, Edge, EdgeClass, Finding, Node, ParseStatus,
};
use target_core::normalize::{Normalized, entity_ref, finding, normalize};

const SHAPE_FIXTURES: [&str; 10] = [
    "linear-chain",
    "star",
    "diamond",
    "shared-database",
    "bridge",
    "cycle",
    "disconnected",
    "multi-path",
    "library-pass-through",
    "self-consumption",
];

const DEPENDENCY_CLASSES: [EdgeClass; 4] = [
    EdgeClass::Technical,
    EdgeClass::Infrastructure,
    EdgeClass::ApiConsumption,
    EdgeClass::ApiProvision,
];

/// The entities of a fixture, as the catalog API would return them.
fn entities(fixture: &str) -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(fixture)
        .join("entities.yaml");
    let yaml = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{fixture}: {error}"));
    serde_saphyr::from_multiple(&yaml).unwrap_or_else(|error| panic!("{fixture}: {error}"))
}

/// Normalizes entities the way a file ingest does: every entity of the file exists.
fn normalize_all(entities: &[Value]) -> Normalized {
    let existing: BTreeSet<String> = entities.iter().filter_map(entity_ref).collect();
    normalize(entities, &existing)
}

fn content(fixture: &str) -> Content {
    normalize_all(&entities(fixture)).content
}

fn node<'a>(content: &'a Content, id: &str) -> &'a Node {
    let found: Vec<&Node> = content.nodes.iter().filter(|node| node.id == id).collect();
    assert_eq!(found.len(), 1, "exactly one node {id}");
    found[0]
}

fn edges_of(content: &Content, class: EdgeClass) -> Vec<&Edge> {
    content
        .edges
        .iter()
        .filter(|edge| edge.class == class)
        .collect()
}

/// The one edge of `class` from `source` to `target`.
fn edge<'a>(content: &'a Content, source: &str, class: EdgeClass, target: &str) -> &'a Edge {
    let found: Vec<&Edge> = edges_of(content, class)
        .into_iter()
        .filter(|edge| edge.source == source && edge.target == target)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "exactly one {class} edge {source} -> {target}"
    );
    found[0]
}

/// Every edge that has both `a` and `b` as ends, in either direction.
fn joining<'a>(content: &'a Content, a: &str, b: &str) -> Vec<&'a Edge> {
    content
        .edges
        .iter()
        .filter(|edge| {
            (edge.source == a && edge.target == b) || (edge.source == b && edge.target == a)
        })
        .collect()
}

fn findings<'a>(content: &'a Content, kind: &str) -> Vec<&'a Finding> {
    content
        .findings
        .iter()
        .filter(|finding| finding.kind == kind)
        .collect()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

// ---------------------------------------------------------------------------------------
// Requirement: Node identity is the normalized entity ref
// ---------------------------------------------------------------------------------------

#[test]
fn refs_differing_only_in_case_give_one_node() {
    let entities = entities("relation-edge-cases");
    // The fixture writes the component both ways.
    let written: Vec<&str> = entities
        .iter()
        .flat_map(|entity| ["dependsOn", "dependencyOf"].map(|field| &entity["spec"][field]))
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    assert!(written.contains(&"component:default/Orders-API"));
    assert!(written.contains(&"component:default/orders-api"));

    let content = normalize_all(&entities).content;
    let found: Vec<&Node> = content
        .nodes
        .iter()
        .filter(|node| node.id.to_lowercase() == "component:default/orders-api")
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "component:default/orders-api");
    assert_eq!(found[0].name, "Orders-API");
    assert_eq!(found[0].namespace, "default");
}

#[test]
fn normalizing_twice_is_idempotent() {
    let entities = entities("diamond");
    let first = normalize_all(&entities);
    let second = normalize_all(&entities);
    assert_eq!(first, second);

    // The same entities handed in twice in one run add nothing either.
    let doubled: Vec<Value> = entities.iter().chain(&entities).cloned().collect();
    assert_eq!(normalize_all(&doubled), first);

    let node_ids: Vec<&str> = first.content.nodes.iter().map(|n| n.id.as_str()).collect();
    let edge_ids: Vec<&str> = first.content.edges.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        node_ids.iter().collect::<BTreeSet<_>>().len(),
        node_ids.len()
    );
    assert_eq!(
        edge_ids.iter().collect::<BTreeSet<_>>().len(),
        edge_ids.len()
    );
    assert_eq!(node_ids.len(), 12);
}

// ---------------------------------------------------------------------------------------
// Requirement: Node carries catalog attributes without the API definition
// ---------------------------------------------------------------------------------------

#[test]
fn domain_is_resolved_through_the_system() {
    let content = content("shared-database");
    let systems: Vec<&Node> = content
        .nodes
        .iter()
        .filter(|node| node.kind == "system")
        .collect();
    assert_eq!(systems.len(), 5);
    for system in systems {
        assert_eq!(system.domain.as_deref(), Some("domain:default/retail"));
    }
    let mut members = 0;
    for node in &content.nodes {
        let Some(system) = &node.system else { continue };
        members += 1;
        assert_eq!(
            node.domain.as_deref(),
            Some("domain:default/retail"),
            "{}",
            node.id
        );
        assert!(system.starts_with("system:default/"));
    }
    assert_eq!(members, 6, "db, o1, o2, p1, s1 and w declare a system");

    let db = node(&content, "resource:default/db");
    assert_eq!(db.system.as_deref(), Some("system:default/data"));
    assert_eq!(db.owner.as_deref(), Some("group:default/team-data"));
    assert_eq!(db.entity_type.as_deref(), Some("database"));
    // An entity that declares no system has no domain.
    let lib = node(&content, "component:default/extra-lib");
    assert_eq!((lib.system.as_deref(), lib.domain.as_deref()), (None, None));
}

/// The scenario is about the fixture `api-definitions`, whose definitions are text in six
/// syntaxes, one empty string and one `$text` object. The other fixtures, each with an API
/// that holds an inline definition, are checked the same way.
#[test]
fn stored_entity_holds_no_definition_text() {
    for fixture in ["api-definitions", "relation-edge-cases"]
        .into_iter()
        .chain(SHAPE_FIXTURES)
    {
        let entities = entities(fixture);
        let normalized = normalize_all(&entities);
        let mut apis = 0;
        let mut texts = Vec::new();
        for original in &entities {
            let id = entity_ref(original).expect("a fixture entity has a ref");
            let Some(stored) = normalized.raw.get(&id) else {
                continue;
            };
            let mut expected = original.clone();
            if original["kind"] == "API" {
                apis += 1;
                let definition = original["spec"]
                    .get("definition")
                    .unwrap_or_else(|| panic!("{fixture} {id} declares a definition"));
                texts.extend(definition.as_str().map(str::to_owned));
                assert!(stored["spec"].get("definition").is_none(), "{fixture} {id}");
                expected["spec"]
                    .as_object_mut()
                    .expect("spec is an object")
                    .remove("definition");
            }
            // Every other field of the original entity is still present.
            assert_eq!(*stored, expected, "{fixture} {id}");
        }
        assert!(apis >= 1, "{fixture} holds an API");
        // The raw entities are those of the nodes, and nothing of a definition is left
        // anywhere in the result: no `definition` field, and no definition text.
        let node_ids: Vec<&String> = normalized.content.nodes.iter().map(|n| &n.id).collect();
        assert_eq!(normalized.raw.keys().collect::<Vec<_>>(), node_ids);
        let everything = format!(
            "{}{}",
            serde_json::to_string(&normalized.content).expect("content is JSON"),
            serde_json::to_string(&normalized.raw).expect("raw is JSON")
        );
        assert!(!everything.contains("openapi: 3."), "{fixture}");
        assert!(!everything.contains("\"definition\""), "{fixture}");
        assert!(!everything.contains("$text"), "{fixture}");
        for text in texts.iter().filter(|text| !text.is_empty()) {
            let escaped = serde_json::to_string(text).expect("a string is JSON");
            assert!(!everything.contains(escaped.trim_matches('"')), "{fixture}");
        }
        if fixture == "api-definitions" {
            assert_eq!(apis, 15);
            assert_eq!(texts.len(), 14, "one definition is a `$text` object");
        }
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Relation pair collapses into one canonical edge
// ---------------------------------------------------------------------------------------

#[test]
fn both_sides_of_a_pair_give_one_edge() {
    let content = content("linear-chain");
    let joined = joining(
        &content,
        "api:default/extra-api",
        "component:default/extra-p1",
    );
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].class, EdgeClass::ApiProvision);
    assert_eq!(
        joined[0].declared,
        strings(&["apiProvidedBy", "providesApi"])
    );
    assert_eq!(
        joined[0].id,
        "api:default/extra-api api-provision component:default/extra-p1"
    );
}

#[test]
fn one_side_of_a_pair_gives_the_same_edge() {
    let mut entities = entities("linear-chain");
    let both = normalize_all(&entities).content;
    let joined = joining(&both, "component:default/a", "component:default/b");
    let technical: Vec<&&Edge> = joined
        .iter()
        .filter(|edge| edge.class == EdgeClass::Technical)
        .collect();
    assert_eq!(technical.len(), 1);
    let both_sides = edge(
        &both,
        "component:default/a",
        EdgeClass::Technical,
        "component:default/b",
    );

    // The catalog delivers only the side of `a`: the edge and its id are the same.
    for entity in &mut entities {
        if entity["metadata"]["name"] == "b" {
            let relations = entity["relations"].as_array_mut().expect("relations");
            let before = relations.len();
            relations.retain(|relation| relation["type"] != "dependencyOf");
            assert_eq!(relations.len(), before - 1);
        }
    }
    let one = normalize_all(&entities).content;
    let one_side = edge(
        &one,
        "component:default/a",
        EdgeClass::Technical,
        "component:default/b",
    );
    assert_eq!(one_side.id, both_sides.id);
    assert_eq!(one_side.declared_by, both_sides.declared_by);
    assert_eq!(one_side.declared, strings(&["dependsOn"]));
    assert_eq!(both_sides.declared, strings(&["dependencyOf", "dependsOn"]));
    assert_eq!(one.edges.len(), both.edges.len());
}

#[test]
fn two_classes_between_the_same_nodes_stay_apart() {
    let content = content("relation-edge-cases");
    let joined = joining(
        &content,
        "component:default/checkout",
        "api:default/payments-api",
    );
    let classes: Vec<EdgeClass> = joined.iter().map(|edge| edge.class).collect();
    assert_eq!(
        classes,
        [EdgeClass::ApiConsumption, EdgeClass::Technical],
        "{joined:?}"
    );
    assert_ne!(joined[0].id, joined[1].id);
    for edge in joined {
        assert_eq!(edge.source, "component:default/checkout");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Dependency declarations become requires-edges classed by target kind
// ---------------------------------------------------------------------------------------

#[test]
fn resource_target_is_infrastructure() {
    let content = content("shared-database");
    let sources: Vec<&str> = edges_of(&content, EdgeClass::Infrastructure)
        .into_iter()
        .map(|edge| {
            assert_eq!(edge.target, "resource:default/db");
            edge.source.as_str()
        })
        .collect();
    assert_eq!(
        sources,
        [
            "component:default/o1",
            "component:default/o2",
            "component:default/p1",
            "component:default/s1"
        ]
    );
    // A dependency on a component is technical.
    edge(
        &content,
        "component:default/w",
        EdgeClass::Technical,
        "component:default/o1",
    );
    assert!(joining(&content, "component:default/w", "resource:default/db").is_empty());
}

#[test]
fn depends_on_to_an_api_keeps_the_declared_name() {
    let content = content("relation-edge-cases");
    let technical = edge(
        &content,
        "component:default/checkout",
        EdgeClass::Technical,
        "api:default/payments-api",
    );
    assert!(technical.declared.contains(&"dependsOn".to_owned()));
    assert!(!technical.declared.contains(&"consumesApi".to_owned()));
    assert_eq!(
        findings(&content, finding::DEPENDS_ON_API),
        [&Finding {
            kind: "dependsOn-api".to_owned(),
            subject: "component:default/checkout".to_owned(),
            detail: technical.id.clone(),
        }]
    );
}

#[test]
fn depends_on_to_a_group_is_not_a_dependency() {
    let content = content("relation-edge-cases");
    let joined = joining(
        &content,
        "component:default/needs-team",
        "group:default/team-edge",
    );
    let classes: Vec<EdgeClass> = joined.iter().map(|edge| edge.class).collect();
    assert_eq!(classes, [EdgeClass::Ownership]);
    for edge in &content.edges {
        if DEPENDENCY_CLASSES.contains(&edge.class) {
            assert!(!edge.id.contains("group:"), "{}", edge.id);
        }
    }
    let found: Vec<&Finding> = findings(&content, finding::DEPENDS_ON_NON_DEPENDENCY_TARGET)
        .into_iter()
        .filter(|finding| finding.subject == "component:default/needs-team")
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].detail, "group:default/team-edge: kind group");
}

// ---------------------------------------------------------------------------------------
// Requirement: providesApi is reversed so the API requires its provider
// ---------------------------------------------------------------------------------------

#[test]
fn api_points_at_its_provider() {
    let content = content("star");
    let provision = edge(
        &content,
        "api:default/extra-api",
        EdgeClass::ApiProvision,
        "component:default/extra-p2",
    );
    assert_eq!(
        provision.declared,
        strings(&["apiProvidedBy", "providesApi"])
    );
    for edge in edges_of(&content, EdgeClass::ApiProvision) {
        assert_ne!(edge.source, "component:default/extra-p2");
        assert!(edge.source.starts_with("api:"));
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Containment and ownership are edges that never class as dependencies
// ---------------------------------------------------------------------------------------

#[test]
fn ownership_is_not_a_dependency_edge() {
    let content = content("linear-chain");
    let ownership: Vec<(&str, &str)> = edges_of(&content, EdgeClass::Ownership)
        .into_iter()
        .map(|edge| (edge.source.as_str(), edge.target.as_str()))
        .collect();
    let team = "group:default/team-linear-chain";
    assert_eq!(
        ownership,
        [
            ("component:default/a", team),
            ("component:default/b", team),
            ("component:default/c", team),
            ("component:default/d", team),
            ("component:default/extra-svc", "group:default/team-extra"),
            ("system:default/linear-chain", team),
        ]
    );
    for edge in &content.edges {
        if edge.source.starts_with("group:") || edge.target.starts_with("group:") {
            assert_eq!(edge.class, EdgeClass::Ownership, "{}", edge.id);
        }
    }
    // Membership of the system is containment, from the member to the system.
    let containment = edges_of(&content, EdgeClass::Containment);
    assert_eq!(containment.len(), 4);
    for edge in containment {
        assert_eq!(edge.target, "system:default/linear-chain");
        assert_eq!(edge.declared, strings(&["hasPart", "partOf"]));
    }
}

#[test]
fn subcomponent_is_containment_between_components() {
    let content = content("relation-edge-cases");
    let joined = joining(
        &content,
        "component:default/orders-worker",
        "component:default/orders-api",
    );
    assert_eq!(joined.len(), 1);
    let containment = joined[0];
    assert_eq!(containment.class, EdgeClass::Containment);
    assert_eq!(containment.source, "component:default/orders-worker");
    assert_eq!(containment.target, "component:default/orders-api");
    assert_eq!(containment.declared_by, "component:default/orders-worker");
    // System membership is told apart by the kind of the target.
    edge(
        &content,
        "component:default/orders-worker",
        EdgeClass::Containment,
        "system:default/edge",
    );
    let worker = node(&content, "component:default/orders-worker");
    assert_eq!(worker.system.as_deref(), Some("system:default/edge"));
}

// ---------------------------------------------------------------------------------------
// Requirement: API relation whose API side is not an API gives no dependency edge
// ---------------------------------------------------------------------------------------

#[test]
fn consumes_api_toward_a_component() {
    let content = content("relation-edge-cases");
    assert!(
        joining(
            &content,
            "component:default/wrong-consumer",
            "component:default/orders-worker"
        )
        .is_empty()
    );
    let found: Vec<&Finding> = findings(&content, finding::RELATION_TARGET_KIND_MISMATCH)
        .into_iter()
        .filter(|finding| finding.subject == "component:default/wrong-consumer")
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].detail,
        "consumesApi component:default/orders-worker: kind component"
    );
    assert_eq!(
        findings(&content, finding::RELATION_TARGET_KIND_MISMATCH).len(),
        2
    );
    // The only consumption edge of the fixture is the one toward a real API.
    let consumption: Vec<&str> = edges_of(&content, EdgeClass::ApiConsumption)
        .into_iter()
        .map(|edge| edge.id.as_str())
        .collect();
    assert_eq!(
        consumption,
        ["component:default/checkout api-consumption api:default/payments-api"]
    );
}

#[test]
fn provides_api_toward_a_resource() {
    let content = content("relation-edge-cases");
    assert!(edges_of(&content, EdgeClass::ApiProvision).is_empty());
    assert!(
        joining(
            &content,
            "component:default/wrong-provider",
            "resource:default/events-db"
        )
        .is_empty()
    );
    let found: Vec<&Finding> = findings(&content, finding::RELATION_TARGET_KIND_MISMATCH)
        .into_iter()
        .filter(|finding| finding.subject == "component:default/wrong-provider")
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].detail,
        "providesApi resource:default/events-db: kind resource"
    );
    // Not counted as an API, a provider or a consumer because of that relation.
    assert!(findings(&content, finding::MULTI_PROVIDER_API).is_empty());
    assert!(findings(&content, finding::SELF_CONSUMPTION).is_empty());
}

// ---------------------------------------------------------------------------------------
// Requirement: Organisation relations are recognized and other relations are unknown
// ---------------------------------------------------------------------------------------

#[test]
fn group_membership_does_not_flood_unknown() {
    let entities = entities("relation-edge-cases");
    let carried: Vec<&str> = entities
        .iter()
        .filter_map(|entity| entity["relations"].as_array())
        .flatten()
        .filter_map(|relation| relation["type"].as_str())
        .collect();
    assert!(carried.contains(&"memberOf") && carried.contains(&"hasMember"));

    let content = normalize_all(&entities).content;
    assert!(
        joining(&content, "user:default/alice", "group:default/team-edge").is_empty(),
        "membership gives no edge"
    );
    for finding in &content.findings {
        assert!(
            !finding.detail.contains("memberOf") && !finding.detail.contains("hasMember"),
            "{finding:?}"
        );
        assert_ne!(finding.subject, "user:default/alice", "{finding:?}");
    }

    let unknown = edges_of(&content, EdgeClass::Unknown);
    assert_eq!(unknown.len(), 1);
    assert_eq!(
        unknown[0].id,
        "component:default/watcher unknown component:default/checkout"
    );
    assert_eq!(unknown[0].declared, strings(&["observes"]));
    assert_eq!(unknown[0].declared_by, DECLARED_BY_UNKNOWN);
    assert_eq!(
        findings(&content, finding::UNKNOWN_RELATION),
        [&Finding {
            kind: "unknown-relation".to_owned(),
            subject: "component:default/watcher".to_owned(),
            detail: "observes component:default/checkout".to_owned(),
        }]
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Dangling relation is a finding and never a node
// ---------------------------------------------------------------------------------------

#[test]
fn missing_target_is_reported_once() {
    let content = content("bridge");
    let missing = "component:default/extra-missing";
    let dangling = findings(&content, finding::DANGLING);
    assert_eq!(dangling.len(), 1);
    assert_eq!(dangling[0].subject, "component:default/extra-svc");
    assert_eq!(
        dangling[0].detail,
        format!("dependsOn {missing}: {}", finding::DANGLING_NOTE)
    );
    assert!(
        dangling[0]
            .detail
            .contains("may have failed catalog processing")
    );
    assert!(content.nodes.iter().all(|node| node.id != missing));
    assert!(
        content
            .edges
            .iter()
            .all(|edge| edge.source != missing && edge.target != missing)
    );
    assert!(!content.kind_counts.is_empty());
    assert_eq!(content.kind_counts.values().sum::<u64>(), 21);
}

#[test]
fn existing_entity_of_an_ignored_kind_is_not_dangling() {
    let content = content("relation-edge-cases");
    let location = "location:default/legacy-host";
    let dangling = findings(&content, finding::DANGLING);
    assert!(
        dangling
            .iter()
            .all(|finding| !finding.detail.contains(location))
    );
    // The one dangling target of the fixture is still reported.
    assert_eq!(dangling.len(), 1);
    assert_eq!(dangling[0].subject, "component:default/legacy-job");
    assert!(
        dangling[0]
            .detail
            .starts_with("dependsOn resource:default/missing-db: ")
    );
    // The ignored kind is counted and is neither a node nor an end of an edge.
    assert_eq!(content.kind_counts.get("location"), Some(&1));
    assert!(content.nodes.iter().all(|node| node.kind != "location"));
    assert!(content.edges.iter().all(|edge| !edge.id.contains(location)));
    assert!(
        findings(&content, finding::DEPENDS_ON_NON_DEPENDENCY_TARGET).contains(&&Finding {
            kind: "dependsOn-non-dependency-target".to_owned(),
            subject: "component:default/legacy-job".to_owned(),
            detail: format!("{location}: kind location"),
        })
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Self-relation is recorded as a finding
// ---------------------------------------------------------------------------------------

#[test]
fn component_depending_on_itself() {
    let content = content("relation-edge-cases");
    assert_eq!(
        findings(&content, finding::SELF_RELATION),
        [&Finding {
            kind: "self-relation".to_owned(),
            subject: "component:default/loop".to_owned(),
            detail: "dependsOn".to_owned(),
        }]
    );
    node(&content, "component:default/loop");
    // The stored edge keeps its class as declared.
    let stored = edge(
        &content,
        "component:default/loop",
        EdgeClass::Technical,
        "component:default/loop",
    );
    assert_eq!(stored.declared, strings(&["dependencyOf", "dependsOn"]));
    assert_eq!(stored.declared_by, "component:default/loop");
}

// ---------------------------------------------------------------------------------------
// Requirement: Multi-provider API keeps every provision edge and is flagged
// ---------------------------------------------------------------------------------------

#[test]
fn two_providers_of_one_api() {
    let content = content("diamond");
    let targets: Vec<&str> = edges_of(&content, EdgeClass::ApiProvision)
        .into_iter()
        .filter(|edge| edge.source == "api:default/extra-api")
        .map(|edge| edge.target.as_str())
        .collect();
    assert_eq!(
        targets,
        ["component:default/extra-p1", "component:default/extra-p2"]
    );
    assert_eq!(
        findings(&content, finding::MULTI_PROVIDER_API),
        [&Finding {
            kind: "multi-provider-api".to_owned(),
            subject: "api:default/extra-api".to_owned(),
            detail: "declared providers: component:default/extra-p1, component:default/extra-p2"
                .to_owned(),
        }]
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Self-consumption is recorded with its provider count
// ---------------------------------------------------------------------------------------

fn self_consumption<'a>(content: &'a Content, component: &str) -> &'a Finding {
    let found: Vec<&Finding> = findings(content, finding::SELF_CONSUMPTION)
        .into_iter()
        .filter(|finding| finding.subject == component)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "one self-consumption finding for {component}"
    );
    found[0]
}

#[test]
fn sole_provider_consuming_its_own_api() {
    let content = content("self-consumption");
    let consumption = edge(
        &content,
        "component:default/svc",
        EdgeClass::ApiConsumption,
        "api:default/own-api",
    );
    edge(
        &content,
        "api:default/own-api",
        EdgeClass::ApiProvision,
        "component:default/svc",
    );
    let found = self_consumption(&content, "component:default/svc");
    assert_eq!(
        found.detail,
        format!(
            "api:default/own-api, sole provider; edges: {}",
            consumption.id
        )
    );
    assert_eq!(findings(&content, finding::SELF_CONSUMPTION).len(), 3);
}

#[test]
fn sole_provider_requiring_its_own_api_through_depends_on() {
    let content = content("self-consumption");
    let technical = edge(
        &content,
        "component:default/dep-svc",
        EdgeClass::Technical,
        "api:default/dep-api",
    );
    let found = self_consumption(&content, "component:default/dep-svc");
    assert_eq!(
        found.detail,
        format!(
            "api:default/dep-api, sole provider; edges: {}",
            technical.id
        )
    );
    assert!(found.detail.contains(" technical "));
    // The edges stay stored.
    edge(
        &content,
        "api:default/dep-api",
        EdgeClass::ApiProvision,
        "component:default/dep-svc",
    );
}

#[test]
fn one_of_several_providers_consuming_the_api() {
    let content = content("self-consumption");
    let consumption = edge(
        &content,
        "component:default/p1",
        EdgeClass::ApiConsumption,
        "api:default/pair-api",
    );
    let found = self_consumption(&content, "component:default/p1");
    assert_eq!(
        found.detail,
        format!(
            "api:default/pair-api, one of several providers (2); edges: {}",
            consumption.id
        )
    );
    assert!(!found.detail.contains(finding::SOLE_PROVIDER));
    // `p2` provides the API and does not require it.
    assert!(
        findings(&content, finding::SELF_CONSUMPTION)
            .iter()
            .all(|finding| finding.subject != "component:default/p2")
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Edge provenance names the declaring entity or unknown
// ---------------------------------------------------------------------------------------

#[test]
fn declaration_on_the_source_side() {
    let entities = entities("linear-chain");
    let a = entities
        .iter()
        .find(|entity| entity["metadata"]["name"] == "a")
        .expect("component a");
    assert_eq!(a["spec"]["dependsOn"], serde_json::json!(["component:b"]));

    let content = normalize_all(&entities).content;
    let declared = edge(
        &content,
        "component:default/a",
        EdgeClass::Technical,
        "component:default/b",
    );
    assert_eq!(declared.declared_by, "component:default/a");
    assert_eq!(declared.provenance, "backstage");
    // Every edge of the fixture has a declaration: none reads unknown.
    for edge in &content.edges {
        assert_ne!(edge.declared_by, DECLARED_BY_UNKNOWN, "{}", edge.id);
    }
    // The provider declares the provision edge, which starts at the API.
    let provision = edge(
        &content,
        "api:default/extra-api",
        EdgeClass::ApiProvision,
        "component:default/extra-p1",
    );
    assert_eq!(provision.declared_by, "component:default/extra-p1");
}

#[test]
fn declaration_on_the_target_side() {
    let content = content("relation-edge-cases");
    let declared = edge(
        &content,
        "component:default/orders-api",
        EdgeClass::Infrastructure,
        "resource:default/events-db",
    );
    assert_eq!(declared.declared_by, "resource:default/events-db");
    assert_eq!(declared.declared, strings(&["dependencyOf", "dependsOn"]));
}

#[test]
fn relation_with_no_matching_declaration() {
    let content = content("relation-edge-cases");
    let undeclared = edge(
        &content,
        "component:default/watcher",
        EdgeClass::Infrastructure,
        "resource:default/events-db",
    );
    assert_eq!(undeclared.declared_by, "unknown");
    let unknown: Vec<&str> = content
        .edges
        .iter()
        .filter(|edge| edge.declared_by == DECLARED_BY_UNKNOWN)
        .map(|edge| edge.id.as_str())
        .collect();
    assert_eq!(
        unknown,
        [
            "component:default/watcher infrastructure resource:default/events-db",
            "component:default/watcher unknown component:default/checkout",
        ]
    );
}

// ---------------------------------------------------------------------------------------
// The whole fixture, and what holds for every fixture
// ---------------------------------------------------------------------------------------

/// Spec `catalog-ingestion`, "User that owns a component": the normalizer is where the
/// user is taken or left.
#[test]
fn user_that_owns_a_component_is_a_node() {
    let content = content("relation-edge-cases");
    let alice = node(&content, "user:default/alice");
    assert_eq!(alice.kind, "user");
    let owned = edge(
        &content,
        "component:default/solo-owned",
        EdgeClass::Ownership,
        "user:default/alice",
    );
    assert_eq!(owned.declared_by, "component:default/solo-owned");
    let solo = node(&content, "component:default/solo-owned");
    assert_eq!(solo.owner.as_deref(), Some("user:default/alice"));
    assert_eq!(solo.system, None);
    assert_eq!(node(&content, "component:default/loop").owner, None);
}

#[test]
fn relation_edge_cases_gives_exactly_these_records() {
    let content = content("relation-edge-cases");
    assert_eq!(content.nodes.len(), 16);
    let counts: Vec<(&str, u64)> = content
        .kind_counts
        .iter()
        .map(|(kind, count)| (kind.as_str(), *count))
        .collect();
    assert_eq!(
        counts,
        [
            ("api", 1),
            ("component", 11),
            ("group", 1),
            ("location", 1),
            ("resource", 1),
            ("system", 1),
            ("user", 1)
        ]
    );
    let mut by_class = std::collections::BTreeMap::new();
    for edge in &content.edges {
        *by_class.entry(edge.class.as_str()).or_insert(0) += 1;
    }
    let by_class: Vec<(&str, i32)> = by_class.into_iter().collect();
    assert_eq!(
        by_class,
        [
            ("api-consumption", 1),
            ("containment", 7),
            ("infrastructure", 2),
            ("ownership", 13),
            ("technical", 3),
            ("unknown", 1)
        ]
    );
    let kinds: Vec<&str> = content.findings.iter().map(|f| f.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "dangling",
            "dependsOn-api",
            "dependsOn-non-dependency-target",
            "dependsOn-non-dependency-target",
            "relation-target-kind-mismatch",
            "relation-target-kind-mismatch",
            "self-relation",
            "unknown-relation"
        ]
    );
    let ui_kit = node(&content, "component:default/ui-kit");
    assert_eq!(ui_kit.entity_type.as_deref(), Some("web-library"));
    assert_eq!(
        ui_kit.title.as_deref(),
        Some("UI kit [docs](https://example.invalid/ui-kit) | v2")
    );
    assert_eq!(ui_kit.lifecycle.as_deref(), Some("production"));
    // One record per API node, and the fixture holds one API.
    let recorded: Vec<(&str, ParseStatus)> = content
        .definitions
        .iter()
        .map(|(id, definition)| (id.as_str(), definition.status))
        .collect();
    assert_eq!(
        recorded,
        [("api:default/payments-api", ParseStatus::Parsed)]
    );
}

#[test]
fn every_fixture_normalizes_to_a_canonical_content() {
    for fixture in SHAPE_FIXTURES.into_iter().chain(["relation-edge-cases"]) {
        let content = content(fixture);
        let canonical = content
            .clone()
            .into_canonical()
            .unwrap_or_else(|error| panic!("{fixture}: {error}"));
        assert_eq!(content, canonical, "{fixture}");
        content
            .id()
            .unwrap_or_else(|error| panic!("{fixture}: {error}"));
        let node_ids: BTreeSet<&str> = content.nodes.iter().map(|n| n.id.as_str()).collect();
        for edge in &content.edges {
            assert!(node_ids.contains(edge.source.as_str()), "{}", edge.id);
            assert!(node_ids.contains(edge.target.as_str()), "{}", edge.id);
        }
        for text in content
            .findings
            .iter()
            .flat_map(|finding| [&finding.kind, &finding.detail])
        {
            for banned in ["redundant", "alternative", "fallback"] {
                assert!(!text.contains(banned), "{fixture}: {text}");
            }
        }
    }
}

/// A small deterministic generator: the test needs many orders, not randomness.
struct Shuffler(u64);

impl Shuffler {
    fn below(&mut self, bound: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % (bound as u64)).expect("below a usize")
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            let other = self.below(last + 1);
            items.swap(last, other);
        }
    }
}

#[test]
fn shuffling_entities_and_relations_never_changes_the_id() {
    let mut shuffler = Shuffler(0x9e37_79b9_7f4a_7c15);
    for fixture in SHAPE_FIXTURES.into_iter().chain(["relation-edge-cases"]) {
        let original = entities(fixture);
        let expected = normalize_all(&original);
        let id = expected.content.id().expect("an id");
        for _ in 0..25 {
            let mut shuffled = original.clone();
            shuffler.shuffle(&mut shuffled);
            for entity in &mut shuffled {
                if let Some(relations) = entity["relations"].as_array_mut() {
                    shuffler.shuffle(relations);
                }
            }
            let found = normalize_all(&shuffled);
            assert_eq!(found.content.id().expect("an id"), id, "{fixture}");
            // The raw entities keep the order they came in; the content does not see it.
            assert_eq!(found.content, expected.content, "{fixture}");
        }
    }
}
