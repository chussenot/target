use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::*;
use crate::model::{DefinitionFormat, ParseStatus};

fn entity(kind: &str, name: &str, spec: Value, relations: &[(&str, &str)]) -> Value {
    let relations: Vec<Value> = relations
        .iter()
        .map(|(relation_type, target)| json!({"type": relation_type, "targetRef": target}))
        .collect();
    json!({
        "apiVersion": "backstage.io/v1alpha1",
        "kind": kind,
        "metadata": {"name": name, "namespace": "default"},
        "spec": spec,
        "relations": relations,
    })
}

fn component(name: &str, relations: &[(&str, &str)]) -> Value {
    entity("Component", name, json!({"type": "service"}), relations)
}

/// Normalizes with every readable entity counted as existing, plus `others`.
fn run(entities: &[Value], others: &[&str]) -> Content {
    let existing: BTreeSet<String> = others.iter().map(|&other| other.to_owned()).collect();
    normalize(entities, &existing).content
}

fn node_ids(content: &Content) -> Vec<&str> {
    content.nodes.iter().map(|node| node.id.as_str()).collect()
}

fn edge_ids(content: &Content) -> Vec<&str> {
    content.edges.iter().map(|edge| edge.id.as_str()).collect()
}

fn findings(content: &Content) -> Vec<(&str, &str, &str)> {
    content
        .findings
        .iter()
        .map(|f| (f.kind.as_str(), f.subject.as_str(), f.detail.as_str()))
        .collect()
}

#[test]
fn nothing_in_gives_an_empty_content() {
    let content = run(&[], &[]);
    assert_eq!(content.schema_version, SCHEMA_VERSION);
    assert!(content.nodes.is_empty() && content.edges.is_empty());
    assert!(content.findings.is_empty() && content.kind_counts.is_empty());
}

#[test]
fn node_carries_the_catalog_attributes() {
    let api = json!({
        "kind": "API",
        "metadata": {
            "name": "Orders",
            "namespace": "Shop",
            "title": "Orders API",
            "tags": ["b", "a", "b", 7],
            "uid": "volatile",
        },
        "spec": {"type": "openapi", "lifecycle": "production", "definition": "openapi: 3.0.3"},
        "relations": [
            {"type": "ownedBy", "targetRef": "group:shop/team"},
            {"type": "partOf", "targetRef": "system:shop/store"},
        ],
    });
    let system = json!({
        "kind": "System",
        "metadata": {"name": "store", "namespace": "shop"},
        "relations": [{"type": "partOf", "targetRef": "domain:shop/retail"}],
    });
    let normalized = normalize(&[api, system], &BTreeSet::new());
    let node = &normalized.content.nodes[0];
    assert_eq!(
        *node,
        Node {
            id: "api:shop/orders".to_owned(),
            kind: "api".to_owned(),
            entity_type: Some("openapi".to_owned()),
            name: "Orders".to_owned(),
            namespace: "shop".to_owned(),
            title: Some("Orders API".to_owned()),
            owner: Some("group:shop/team".to_owned()),
            system: Some("system:shop/store".to_owned()),
            domain: Some("domain:shop/retail".to_owned()),
            lifecycle: Some("production".to_owned()),
            tags: vec!["a".to_owned(), "b".to_owned()],
            source: SOURCE_BACKSTAGE.to_owned(),
        }
    );
    // The owner and the domain do not exist: declared attributes all the same, each with
    // a dangling finding, and no node.
    assert_eq!(
        node_ids(&normalized.content),
        ["api:shop/orders", "system:shop/store"]
    );
    let dangling: Vec<&str> = normalized
        .content
        .findings
        .iter()
        .map(|finding| finding.subject.as_str())
        .collect();
    assert_eq!(dangling, ["api:shop/orders", "system:shop/store"]);
    // The stored entity keeps the volatile field and loses the definition only.
    let raw = &normalized.raw["api:shop/orders"];
    assert_eq!(raw["metadata"]["uid"], "volatile");
    assert_eq!(
        raw["spec"],
        json!({"type": "openapi", "lifecycle": "production"})
    );
    // The API has one record of its definition, which declares no operation.
    let definitions: Vec<&String> = normalized.content.definitions.keys().collect();
    assert_eq!(definitions, ["api:shop/orders"]);
    let record = &normalized.content.definitions["api:shop/orders"];
    assert_eq!(record.bytes, 14);
    assert_eq!(record.format, DefinitionFormat::Openapi);
    assert_eq!(record.status, ParseStatus::NoOperations);
    assert!(record.operations.is_empty());
}

#[test]
fn missing_namespace_is_the_default_one() {
    let content = run(
        &[json!({"kind": "Component", "metadata": {"name": "Web"}})],
        &[],
    );
    assert_eq!(node_ids(&content), ["component:default/web"]);
    assert_eq!(content.nodes[0].namespace, "default");
    assert_eq!(content.nodes[0].name, "Web");
    assert_eq!(content.nodes[0].entity_type, None);
}

#[test]
fn target_refs_are_normalized_before_they_are_compared() {
    let content = run(
        &[
            component("Web", &[("dependsOn", "Component:Default/API-Gateway")]),
            component("api-gateway", &[("dependencyOf", "component:web")]),
        ],
        &[],
    );
    assert_eq!(
        edge_ids(&content),
        ["component:default/web technical component:default/api-gateway"]
    );
    assert_eq!(content.edges[0].declared, ["dependencyOf", "dependsOn"]);
    assert!(content.findings.is_empty());
}

#[test]
fn undecodable_entities_are_findings_and_stop_nothing() {
    let entities = [
        component("ok", &[("dependsOn", "component:default/bad-spec")]),
        json!({"kind": "Component", "metadata": {"name": "bad-spec"}, "spec": "secret text"}),
        json!({"kind": "Component", "metadata": {"name": "bad-relations"}, "relations": {}}),
        json!({"kind": "Component", "metadata": {"name": "bad-type"}, "relations": [{"targetRef": "component:default/ok"}]}),
        json!({"kind": "Component", "metadata": {"name": "bad-target"}, "relations": [{"type": "dependsOn", "targetRef": "no-kind"}]}),
        json!({"kind": "Component", "metadata": {"name": "spaced type"}, "relations": []}),
        json!({"kind": "Component", "metadata": {"name": 7}}),
        json!({"kind": "Component"}),
        json!({"metadata": {"name": "no-kind"}}),
        json!("secret text"),
        json!(null),
        json!([1, 2.5, {"kind": "Component"}]),
    ];
    let normalized = normalize(&entities, &BTreeSet::new());
    let content = &normalized.content;
    assert_eq!(node_ids(content), ["component:default/ok"]);
    assert_eq!(
        findings(content),
        [
            (
                "undecodable-entity",
                "component:default/bad-relations",
                "relations is not a list"
            ),
            (
                "undecodable-entity",
                "component:default/bad-spec",
                "spec is not an object"
            ),
            (
                "undecodable-entity",
                "component:default/bad-target",
                "a relation has no usable targetRef"
            ),
            (
                "undecodable-entity",
                "component:default/bad-type",
                "a relation has no usable type"
            ),
            (
                "undecodable-entity",
                "unknown",
                "kind, metadata.name or metadata.namespace is missing or malformed (4 without a readable ref)"
            ),
            (
                "undecodable-entity",
                "unknown",
                "the entity is not an object (3 without a readable ref)"
            ),
        ]
    );
    // An entity that exists and cannot be read is not a dangling target, and gets no edge.
    assert!(content.edges.is_empty());
    // It is counted under its kind when the kind is readable.
    assert_eq!(content.kind_counts.get("component"), Some(&5));
    // Nothing of an unreadable entity is quoted or stored.
    let everything = format!(
        "{}{}",
        serde_json::to_string(content).expect("JSON"),
        serde_json::to_string(&normalized.raw).expect("JSON")
    );
    assert!(!everything.contains("secret text"));
}

/// An entity its reader could not decode at all is a finding like the ones normalization
/// records itself, whatever the order it is reported in.
#[test]
fn entities_their_reader_could_not_decode_are_findings_too() {
    let entities = [
        component("ok", &[("dependsOn", "component:default/too-deep")]),
        json!({"kind": "Component"}),
    ];
    let undecoded = [
        Some("Component:too-deep".to_owned()),
        None,
        Some("not a ref".to_owned()),
        Some("component:default/other".to_owned()),
    ];
    let normalized = normalize_with_undecoded(&entities, &BTreeSet::new(), &undecoded);
    let content = &normalized.content;
    assert_eq!(node_ids(content), ["component:default/ok"]);
    assert_eq!(
        findings(content),
        [
            (
                "undecodable-entity",
                "component:default/other",
                "the entity could not be decoded"
            ),
            (
                "undecodable-entity",
                "component:default/too-deep",
                "the entity could not be decoded"
            ),
            (
                "undecodable-entity",
                "unknown",
                "kind, metadata.name or metadata.namespace is missing or malformed (1 without a readable ref)"
            ),
            (
                "undecodable-entity",
                "unknown",
                "the entity could not be decoded (2 without a readable ref)"
            ),
        ]
    );
    // It exists: the relation to it is not dangling, and it is counted under its kind.
    assert!(content.edges.is_empty());
    assert_eq!(content.kind_counts.get("component"), Some(&3));

    let mut reversed = undecoded.clone();
    reversed.reverse();
    assert_eq!(
        normalize_with_undecoded(&entities, &BTreeSet::new(), &reversed),
        normalized
    );
    assert_eq!(
        normalize_with_undecoded(&entities, &BTreeSet::new(), &[]),
        normalize(&entities, &BTreeSet::new())
    );
}

#[test]
fn user_is_a_node_only_when_referenced_as_an_owner() {
    let user = |name: &str, relations: &[(&str, &str)]| entity("User", name, json!({}), relations);
    let content = run(
        &[
            component("web", &[("ownedBy", "user:default/owner")]),
            user("owner", &[("memberOf", "group:default/team")]),
            // Only the user's side of the pair was delivered.
            component("api", &[]),
            user("other-owner", &[("ownerOf", "component:default/api")]),
            user("idle", &[("memberOf", "group:default/team")]),
            // Owning something that is not ingested does not count.
            user("template-owner", &[("ownerOf", "template:default/t")]),
            entity(
                "Group",
                "team",
                json!({}),
                &[("hasMember", "user:default/idle")],
            ),
            entity(
                "Template",
                "t",
                json!({}),
                &[("ownedBy", "user:default/template-owner")],
            ),
        ],
        &[],
    );
    assert_eq!(
        node_ids(&content),
        [
            "component:default/api",
            "component:default/web",
            "group:default/team",
            "user:default/other-owner",
            "user:default/owner",
        ]
    );
    assert_eq!(
        edge_ids(&content),
        [
            "component:default/api ownership user:default/other-owner",
            "component:default/web ownership user:default/owner",
        ]
    );
    assert_eq!(
        content.nodes[0].owner.as_deref(),
        Some("user:default/other-owner")
    );
    assert!(content.findings.is_empty(), "{:?}", content.findings);
    assert_eq!(content.kind_counts.get("user"), Some(&4));
    assert_eq!(content.kind_counts.get("template"), Some(&1));
}

#[test]
fn existing_refs_decide_between_dangling_and_not_ingested() {
    let entities = [component(
        "web",
        &[
            ("dependsOn", "component:default/gone"),
            ("dependsOn", "airesource:default/model"),
            ("partOf", "system:default/elsewhere"),
            ("ownedBy", "group:default/nobody"),
            ("observes", "location:default/host"),
            ("memberOf", "group:default/nobody"),
        ],
    )];
    let content = run(
        &entities,
        &[
            "AiResource:default/Model",
            "location:default/host",
            "system:default/elsewhere",
            "not a ref",
        ],
    );
    assert_eq!(node_ids(&content), ["component:default/web"]);
    assert!(content.edges.is_empty());
    let note = finding::DANGLING_NOTE;
    assert_eq!(
        findings(&content),
        [
            (
                "dangling",
                "component:default/web",
                format!("dependsOn component:default/gone: {note}").as_str()
            ),
            (
                "dangling",
                "component:default/web",
                format!("memberOf group:default/nobody: {note}").as_str()
            ),
            (
                "dangling",
                "component:default/web",
                format!("ownedBy group:default/nobody: {note}").as_str()
            ),
            (
                "dependsOn-non-dependency-target",
                "component:default/web",
                "airesource:default/model: kind airesource"
            ),
            (
                "unknown-relation",
                "component:default/web",
                "observes location:default/host"
            ),
        ]
    );
    let counts: Vec<(&str, u64)> = content
        .kind_counts
        .iter()
        .map(|(kind, count)| (kind.as_str(), *count))
        .collect();
    assert_eq!(
        counts,
        [
            ("airesource", 1),
            ("component", 1),
            ("location", 1),
            ("system", 1)
        ]
    );
    // A declared system that exists and was not handed in is still the node's system.
    assert_eq!(
        content.nodes[0].system.as_deref(),
        Some("system:default/elsewhere")
    );
    assert_eq!(
        content.nodes[0].owner.as_deref(),
        Some("group:default/nobody")
    );
}

#[test]
fn depends_on_classes_follow_the_kind_of_the_target() {
    let content = run(
        &[
            component(
                "web",
                &[
                    ("dependsOn", "component:default/lib"),
                    ("dependsOn", "resource:default/db"),
                    ("dependsOn", "api:default/orders"),
                    ("dependsOn", "system:default/shop"),
                    ("dependsOn", "domain:default/retail"),
                    ("dependsOn", "user:default/someone"),
                ],
            ),
            component("lib", &[]),
            entity("Resource", "db", json!({}), &[]),
            entity("API", "orders", json!({}), &[]),
            entity(
                "System",
                "shop",
                json!({}),
                &[("dependencyOf", "component:default/web")],
            ),
            entity("Domain", "retail", json!({}), &[]),
        ],
        &["user:default/someone"],
    );
    assert_eq!(
        edge_ids(&content),
        [
            "component:default/web infrastructure resource:default/db",
            "component:default/web technical api:default/orders",
            "component:default/web technical component:default/lib",
        ]
    );
    assert_eq!(
        findings(&content),
        [
            (
                "dependsOn-api",
                "component:default/web",
                "component:default/web technical api:default/orders"
            ),
            (
                "dependsOn-non-dependency-target",
                "component:default/web",
                "domain:default/retail: kind domain"
            ),
            (
                "dependsOn-non-dependency-target",
                "component:default/web",
                "system:default/shop: kind system"
            ),
            (
                "dependsOn-non-dependency-target",
                "component:default/web",
                "user:default/someone: kind user"
            ),
        ]
    );
}

#[test]
fn mismatch_is_one_finding_whichever_side_carries_the_relation() {
    let forward = component("web", &[("consumesApi", "resource:default/db")]);
    let inverse = entity(
        "Resource",
        "db",
        json!({}),
        &[("apiConsumedBy", "component:default/web")],
    );
    let bare_db = entity("Resource", "db", json!({}), &[]);
    let bare_web = component("web", &[]);
    let expected = [(
        "relation-target-kind-mismatch",
        "component:default/web",
        "consumesApi resource:default/db: kind resource",
    )];
    for entities in [
        vec![forward.clone(), inverse.clone()],
        vec![forward, bare_db],
        vec![bare_web, inverse],
    ] {
        let content = run(&entities, &[]);
        assert_eq!(findings(&content), expected);
        assert!(content.edges.is_empty());
    }
}

#[test]
fn self_relations_keep_their_edge_and_give_one_finding_each() {
    let content = run(
        &[
            component(
                "loop",
                &[
                    ("dependsOn", "component:default/loop"),
                    ("dependencyOf", "component:default/loop"),
                    ("partOf", "component:default/loop"),
                    ("mirrors", "component:default/loop"),
                ],
            ),
            entity("Group", "g", json!({}), &[("childOf", "group:default/g")]),
        ],
        &[],
    );
    assert_eq!(
        edge_ids(&content),
        [
            "component:default/loop containment component:default/loop",
            "component:default/loop technical component:default/loop",
            "component:default/loop unknown component:default/loop",
        ]
    );
    assert_eq!(
        findings(&content),
        [
            ("self-relation", "component:default/loop", "dependsOn"),
            ("self-relation", "component:default/loop", "mirrors"),
            ("self-relation", "component:default/loop", "partOf"),
            (
                "unknown-relation",
                "component:default/loop",
                "mirrors component:default/loop"
            ),
        ]
    );
}

#[test]
fn self_consumption_through_both_relations_names_both_edges() {
    let content = run(
        &[
            component(
                "svc",
                &[
                    ("providesApi", "api:default/own"),
                    ("consumesApi", "api:default/own"),
                    ("dependsOn", "api:default/own"),
                ],
            ),
            entity("API", "own", json!({}), &[]),
        ],
        &[],
    );
    let found: Vec<&Finding> = content
        .findings
        .iter()
        .filter(|finding| finding.kind == finding::SELF_CONSUMPTION)
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].subject, "component:default/svc");
    assert_eq!(
        found[0].detail,
        "api:default/own, sole provider; edges: \
         component:default/svc api-consumption api:default/own; \
         component:default/svc technical api:default/own"
    );
    assert_eq!(content.edges.len(), 3);
}

#[test]
fn declaring_entity_is_read_from_spec_with_default_kind_and_namespace() {
    let in_namespace = |kind: &str, name: &str, spec: Value, relations: &[(&str, &str)]| {
        let mut entity = entity(kind, name, spec, relations);
        entity["metadata"]["namespace"] = json!("Shop");
        entity
    };
    let content = run(
        &[
            in_namespace(
                "Component",
                "web",
                json!({
                    "owner": "team",
                    "system": "store",
                    "subcomponentOf": "parent",
                    "consumesApis": ["orders"],
                    "providesApis": "shop/web-api",
                    // Not what the relation says: a ref in another namespace.
                    "dependsOn": ["component:default/lib", 7, "no-kind"],
                }),
                &[
                    ("ownedBy", "group:shop/team"),
                    ("partOf", "system:shop/store"),
                    ("partOf", "component:shop/parent"),
                    ("consumesApi", "api:shop/orders"),
                    ("providesApi", "api:shop/web-api"),
                    ("dependsOn", "component:shop/lib"),
                    ("dependsOn", "resource:shop/db"),
                ],
            ),
            in_namespace("Group", "team", json!({}), &[]),
            in_namespace("System", "store", json!({}), &[]),
            in_namespace("Component", "parent", json!({}), &[]),
            in_namespace("Component", "lib", json!({}), &[]),
            in_namespace("API", "orders", json!({}), &[]),
            in_namespace("API", "web-api", json!({}), &[]),
            in_namespace(
                "Resource",
                "db",
                json!({"dependencyOf": ["component:shop/web"]}),
                &[],
            ),
        ],
        &[],
    );
    let declared_by: Vec<(&str, &str)> = content
        .edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge.declared_by.as_str()))
        .collect();
    let web = "component:shop/web";
    assert_eq!(
        declared_by,
        [
            ("api:shop/web-api api-provision component:shop/web", web),
            ("component:shop/web api-consumption api:shop/orders", web),
            ("component:shop/web containment component:shop/parent", web),
            ("component:shop/web containment system:shop/store", web),
            (
                "component:shop/web infrastructure resource:shop/db",
                "resource:shop/db"
            ),
            ("component:shop/web ownership group:shop/team", web),
            ("component:shop/web technical component:shop/lib", "unknown"),
        ]
    );
}

#[test]
fn different_entities_under_one_ref_keep_one_whatever_the_order() {
    let first = component("web", &[("dependsOn", "component:default/a")]);
    let second = component("WEB", &[("dependsOn", "component:default/b")]);
    let others = [component("a", &[]), component("b", &[])];
    let one_way: Vec<Value> = [first.clone(), second.clone()]
        .into_iter()
        .chain(others.clone())
        .collect();
    let other_way: Vec<Value> = [second, first.clone(), first]
        .into_iter()
        .chain(others)
        .collect();
    let content = run(&one_way, &[]);
    assert_eq!(content, run(&other_way, &[]));
    assert_eq!(content.nodes.len(), 3);
    assert_eq!(content.edges.len(), 1);
    assert_eq!(
        findings(&content),
        [(
            "duplicate-entity",
            "component:default/web",
            "2 different entities carry this ref; one is kept"
        )]
    );
    assert_eq!(content.kind_counts.get("component"), Some(&3));
}

#[test]
fn hostile_names_never_reach_an_id() {
    let content = run(
        &[
            json!({"kind": "Component", "metadata": {"name": "a b"}}),
            json!({"kind": "Component", "metadata": {"name": "a/b"}}),
            json!({"kind": "Component", "metadata": {"name": "a:b"}}),
            json!({"kind": "Component", "metadata": {"name": ""}}),
            json!({"kind": "Comp onent", "metadata": {"name": "a"}}),
            json!({"kind": "Component", "metadata": {"name": "a", "namespace": "x\ny"}}),
            json!({"kind": "Component", "metadata": {"name": "a", "namespace": 3}}),
        ],
        &[],
    );
    assert!(content.nodes.is_empty());
    assert_eq!(
        findings(&content),
        [(
            "undecodable-entity",
            "unknown",
            "kind, metadata.name or metadata.namespace is missing or malformed (7 without a readable ref)"
        )]
    );
}
