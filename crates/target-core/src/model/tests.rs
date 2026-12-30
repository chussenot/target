use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use super::*;

const DEFINITION_SHA256: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

fn orders_api() -> Node {
    Node {
        id: "api:default/orders".to_owned(),
        kind: "api".to_owned(),
        entity_type: Some("openapi".to_owned()),
        name: "Orders".to_owned(),
        namespace: "default".to_owned(),
        title: None,
        owner: Some("group:default/team-a".to_owned()),
        system: None,
        domain: None,
        lifecycle: Some("production".to_owned()),
        tags: strings(&["b", "a"]),
        source: SOURCE_BACKSTAGE.to_owned(),
    }
}

fn web() -> Node {
    Node {
        id: "component:default/web".to_owned(),
        kind: "component".to_owned(),
        entity_type: Some("service".to_owned()),
        name: "web".to_owned(),
        namespace: "default".to_owned(),
        title: None,
        owner: None,
        system: None,
        domain: None,
        lifecycle: None,
        tags: Vec::new(),
        source: SOURCE_BACKSTAGE.to_owned(),
    }
}

fn web_consumes_orders() -> Edge {
    Edge::new(
        "component:default/web",
        EdgeClass::ApiConsumption,
        "api:default/orders",
        strings(&["consumesApi", "apiConsumedBy"]),
        "component:default/web",
        SOURCE_BACKSTAGE,
    )
}

fn orders_definition() -> ApiDefinition {
    ApiDefinition {
        sha256: DEFINITION_SHA256.to_owned(),
        bytes: 120,
        format: DefinitionFormat::Openapi,
        status: ParseStatus::Parsed,
        reason: String::new(),
        operations: vec![
            Operation::OpenApi {
                method: "POST".to_owned(),
                path: "/orders".to_owned(),
            },
            Operation::OpenApi {
                method: "GET".to_owned(),
                path: "/orders".to_owned(),
            },
        ],
    }
}

fn dangling() -> Finding {
    Finding {
        kind: "dangling".to_owned(),
        subject: "component:default/web".to_owned(),
        detail: "dependsOn resource:default/missing".to_owned(),
    }
}

/// Two nodes, one edge, one definition, one finding: the content of the known-answer test.
fn small() -> Content {
    Content {
        schema_version: SCHEMA_VERSION,
        nodes: vec![web(), orders_api()],
        edges: vec![web_consumes_orders()],
        definitions: BTreeMap::from([("api:default/orders".to_owned(), orders_definition())]),
        findings: vec![dangling()],
        kind_counts: BTreeMap::from([
            ("location".to_owned(), 2),
            ("component".to_owned(), 1),
            ("api".to_owned(), 1),
        ]),
    }
}

/// `small` with every optional field set and at least two members in every set.
fn sample() -> Content {
    let mut content = small();
    content.nodes[0] = Node {
        title: Some("Web shop".to_owned()),
        owner: Some("group:default/team-b".to_owned()),
        system: Some("system:default/shop".to_owned()),
        domain: Some("domain:default/retail".to_owned()),
        lifecycle: Some("production".to_owned()),
        tags: strings(&["web", "frontend"]),
        ..web()
    };
    content.edges.push(Edge::new(
        "api:default/orders",
        EdgeClass::ApiProvision,
        "component:default/web",
        strings(&["providesApi", "apiProvidedBy"]),
        DECLARED_BY_UNKNOWN,
        SOURCE_BACKSTAGE,
    ));
    content.findings.push(Finding {
        kind: "self-consumption".to_owned(),
        subject: "component:default/web".to_owned(),
        detail: "api:default/orders, sole provider".to_owned(),
    });
    content
}

fn meta() -> Meta {
    Meta {
        catalog_url: CATALOG_URL_FILE.to_owned(),
        ingested_at: "2026-12-29T10:00:00Z".to_owned(),
        tool_version: "0.1.0".to_owned(),
        kinds_ingested: strings(&["API", "Component"]),
        drift: false,
    }
}

fn raw() -> BTreeMap<String, serde_json::Value> {
    BTreeMap::from([(
        "component:default/web".to_owned(),
        json!({"kind": "Component", "metadata": {"name": "web", "uid": "u-1", "etag": "e-1"}}),
    )])
}

fn id_of(content: &Content) -> SnapshotId {
    content.id().expect("the content has an id")
}

#[test]
fn known_answer_canonical_json_and_id_of_a_small_content() {
    // Written by hand: keys in UTF-16 order at every level, nodes by id, tags, declared names
    // and operations sorted, absent attributes as null, no whitespace.
    let expected = concat!(
        r#"{"definitions":{"api:default/orders":{"bytes":120,"format":"openapi","#,
        r#""operations":[{"method":"GET","path":"/orders"},{"method":"POST","path":"/orders"}],"#,
        r#""reason":"","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","#,
        r#""status":"parsed"}},"#,
        r#""edges":[{"class":"api-consumption","declared":["apiConsumedBy","consumesApi"],"#,
        r#""declaredBy":"component:default/web","#,
        r#""id":"component:default/web api-consumption api:default/orders","#,
        r#""provenance":"backstage","source":"component:default/web","target":"api:default/orders"}],"#,
        r#""findings":[{"detail":"dependsOn resource:default/missing","kind":"dangling","#,
        r#""subject":"component:default/web"}],"#,
        r#""kindCounts":{"api":1,"component":1,"location":2},"#,
        r#""nodes":[{"domain":null,"id":"api:default/orders","kind":"api","lifecycle":"production","#,
        r#""name":"Orders","namespace":"default","owner":"group:default/team-a","source":"backstage","#,
        r#""system":null,"tags":["a","b"],"title":null,"type":"openapi"},"#,
        r#"{"domain":null,"id":"component:default/web","kind":"component","lifecycle":null,"#,
        r#""name":"web","namespace":"default","owner":null,"source":"backstage","#,
        r#""system":null,"tags":[],"title":null,"type":"service"}],"#,
        r#""schemaVersion":1}"#,
    );
    let bytes = small().canonical_json().expect("the content is canonical");
    assert_eq!(String::from_utf8(bytes).expect("UTF-8"), expected);
    // `sha256sum` of the bytes above.
    assert_eq!(
        id_of(&small()).as_str(),
        "019ab75a00c5887721c2e4ed24eae08d69020fec1fad666be80fdbb7a56117f6"
    );
}

#[test]
fn the_id_is_the_lower_case_hex_sha256_of_the_canonical_bytes() {
    // FIPS 180-4 test vector.
    assert_eq!(
        SnapshotId::of_bytes(b"abc").as_str(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let content = sample();
    let bytes = content.canonical_json().expect("canonical");
    assert_eq!(id_of(&content), SnapshotId::of_bytes(&bytes));
}

/// Spec `snapshot-management`, scenario "Entity order does not change the id", at the level
/// of the model.
#[test]
fn entity_order_does_not_change_the_id() {
    let original = sample();
    let mut shuffled = original.clone();
    shuffled.nodes.reverse();
    shuffled.edges.reverse();
    shuffled.findings.reverse();
    for node in &mut shuffled.nodes {
        node.tags.reverse();
    }
    for edge in &mut shuffled.edges {
        edge.declared.reverse();
    }
    for definition in shuffled.definitions.values_mut() {
        definition.operations.reverse();
    }
    assert_ne!(original, shuffled, "the two inputs differ in order");
    assert_eq!(id_of(&original), id_of(&shuffled));
}

#[test]
fn key_order_of_the_input_does_not_change_the_id() {
    let one: Content = serde_json::from_value(json!({
        "schemaVersion": 1,
        "nodes": [{
            "id": "component:default/web", "kind": "component", "type": "service",
            "name": "web", "namespace": "default", "title": null, "owner": null,
            "system": null, "domain": null, "lifecycle": null, "tags": ["x", "y"],
            "source": "backstage"
        }],
        "edges": [],
        "definitions": {},
        "findings": [{"kind": "dangling", "subject": "component:default/web", "detail": "d"}],
        "kindCounts": {"component": 1, "location": 3}
    }))
    .expect("a content");
    // The same content as text, with every object's keys in another order.
    let other: Content = serde_json::from_str(
        r#"{
            "kindCounts": {"location": 3, "component": 1},
            "findings": [{"detail": "d", "subject": "component:default/web", "kind": "dangling"}],
            "definitions": {},
            "edges": [],
            "nodes": [{
                "source": "backstage", "tags": ["y", "x"], "lifecycle": null, "domain": null,
                "system": null, "owner": null, "title": null, "namespace": "default",
                "name": "web", "type": "service", "kind": "component",
                "id": "component:default/web"
            }],
            "schemaVersion": 1
        }"#,
    )
    .expect("a content");
    assert_eq!(id_of(&one), id_of(&other));
}

#[test]
fn an_absent_optional_attribute_and_a_null_one_give_the_same_id() {
    let with_nulls = json!({
        "schemaVersion": 1,
        "nodes": [{
            "id": "component:default/web", "kind": "component", "type": null,
            "name": "web", "namespace": "default", "title": null, "owner": null,
            "system": null, "domain": null, "lifecycle": null, "tags": [],
            "source": "backstage"
        }],
        "edges": [], "definitions": {}, "findings": [], "kindCounts": {}
    });
    let without = json!({
        "schemaVersion": 1,
        "nodes": [{
            "id": "component:default/web", "kind": "component", "name": "web",
            "namespace": "default", "tags": [], "source": "backstage"
        }],
        "edges": [], "definitions": {}, "findings": [], "kindCounts": {}
    });
    let with_nulls: Content = serde_json::from_value(with_nulls).expect("a content");
    let without: Content = serde_json::from_value(without).expect("a content");
    assert_eq!(id_of(&with_nulls), id_of(&without));
}

#[test]
fn repeated_set_members_do_not_change_the_id() {
    let original = sample();
    let mut repeated = original.clone();
    repeated.nodes[0].tags.push("web".to_owned());
    repeated.edges[0].declared.push("consumesApi".to_owned());
    repeated.findings.push(dangling());
    let definition = repeated
        .definitions
        .get_mut("api:default/orders")
        .expect("the definition");
    definition.operations.push(definition.operations[0].clone());
    assert_eq!(id_of(&original), id_of(&repeated));
}

fn replace_edge(content: &mut Content, change: impl FnOnce(&mut Edge)) {
    let mut edge = content.edges[0].clone();
    change(&mut edge);
    content.edges[0] = Edge::new(
        edge.source,
        edge.class,
        edge.target,
        edge.declared,
        edge.declared_by,
        edge.provenance,
    );
}

fn definition(content: &mut Content) -> &mut ApiDefinition {
    content
        .definitions
        .get_mut("api:default/orders")
        .expect("the definition")
}

/// A named change to a content.
type Change = (&'static str, Box<dyn Fn(&mut Content)>);

/// One change per field of every record of the content.
fn changes() -> Vec<Change> {
    fn change(name: &'static str, apply: impl Fn(&mut Content) + 'static) -> Change {
        (name, Box::new(apply))
    }
    let other = || Some("other".to_owned());
    vec![
        change("schemaVersion", |c| c.schema_version += 1),
        change("node added", |c| {
            c.nodes.push(Node {
                id: "resource:default/db".to_owned(),
                ..web()
            });
        }),
        change("node removed", |c| {
            c.nodes.pop();
        }),
        change("node.id", |c| c.nodes[0].id.push('2')),
        change("node.kind", |c| c.nodes[0].kind = "resource".to_owned()),
        change("node.type", move |c| c.nodes[0].entity_type = other()),
        change("node.type absent", |c| c.nodes[0].entity_type = None),
        change("node.name", |c| c.nodes[0].name = "Web".to_owned()),
        change("node.namespace", |c| c.nodes[0].namespace = "x".to_owned()),
        change("node.title", move |c| c.nodes[0].title = other()),
        change("node.title absent", |c| c.nodes[0].title = None),
        change("node.owner", move |c| c.nodes[0].owner = other()),
        change("node.owner absent", |c| c.nodes[0].owner = None),
        change("node.system", move |c| c.nodes[0].system = other()),
        change("node.system absent", |c| c.nodes[0].system = None),
        change("node.domain", move |c| c.nodes[0].domain = other()),
        change("node.domain absent", |c| c.nodes[0].domain = None),
        change("node.lifecycle", move |c| c.nodes[0].lifecycle = other()),
        change("node.lifecycle absent", |c| c.nodes[0].lifecycle = None),
        change("node.tags added", |c| {
            c.nodes[0].tags.push("new".to_owned())
        }),
        change("node.tags removed", |c| {
            c.nodes[0].tags.pop();
        }),
        change("node.source", |c| c.nodes[0].source = "other".to_owned()),
        change("edge added", |c| {
            c.edges.push(Edge::new(
                "component:default/web",
                EdgeClass::Technical,
                "api:default/orders",
                strings(&["dependsOn"]),
                DECLARED_BY_UNKNOWN,
                SOURCE_BACKSTAGE,
            ));
        }),
        change("edge removed", |c| {
            c.edges.pop();
        }),
        change("edge.source", |c| {
            replace_edge(c, |e| e.source = "component:default/other".to_owned());
        }),
        change("edge.target", |c| {
            replace_edge(c, |e| e.target = "api:default/other".to_owned());
        }),
        change("edge.class", |c| {
            replace_edge(c, |e| e.class = EdgeClass::Technical);
        }),
        change("edge.declared added", |c| {
            c.edges[0].declared.push("dependsOn".to_owned());
        }),
        change("edge.declared removed", |c| {
            c.edges[0].declared.pop();
        }),
        change("edge.declaredBy", |c| {
            c.edges[0].declared_by = DECLARED_BY_UNKNOWN.to_owned();
        }),
        change("edge.provenance", |c| {
            c.edges[0].provenance = "other".to_owned();
        }),
        change("definition added", |c| {
            c.definitions
                .insert("api:default/other".to_owned(), orders_definition());
        }),
        change("definition removed", |c| {
            c.definitions.clear();
        }),
        change("definition.sha256", |c| {
            definition(c).sha256 = "f".repeat(64);
        }),
        change("definition.bytes", |c| definition(c).bytes += 1),
        change("definition.format", |c| {
            definition(c).format = DefinitionFormat::Unknown;
        }),
        change("definition.status", |c| {
            definition(c).status = ParseStatus::Partial;
        }),
        change("definition.reason", |c| {
            definition(c).reason = "one path item skipped".to_owned();
        }),
        change("operation added", |c| {
            definition(c).operations.push(Operation::OpenApi {
                method: "DELETE".to_owned(),
                path: "/orders".to_owned(),
            });
        }),
        change("operation removed", |c| {
            definition(c).operations.pop();
        }),
        change("operation.method", |c| {
            definition(c).operations[0] = Operation::OpenApi {
                method: "PUT".to_owned(),
                path: "/orders".to_owned(),
            };
        }),
        change("operation.path", |c| {
            definition(c).operations[0] = Operation::OpenApi {
                method: "POST".to_owned(),
                path: "/orders/{id}".to_owned(),
            };
        }),
        change("finding added", |c| {
            c.findings.push(Finding {
                kind: "unknown-relation".to_owned(),
                ..dangling()
            });
        }),
        change("finding removed", |c| {
            c.findings.pop();
        }),
        change("finding.kind", |c| c.findings[0].kind.push('x')),
        change("finding.subject", |c| c.findings[0].subject.push('x')),
        change("finding.detail", |c| c.findings[0].detail.push('x')),
        change("kindCounts value", |c| {
            c.kind_counts.insert("location".to_owned(), 3);
        }),
        change("kindCounts kind added", |c| {
            c.kind_counts.insert("template".to_owned(), 1);
        }),
        change("kindCounts kind removed", |c| {
            c.kind_counts.remove("location");
        }),
    ]
}

/// Spec `snapshot-management`, scenario "A model change gives a new id", for every field.
#[test]
fn a_model_change_gives_a_new_id() {
    let original = sample();
    let mut ids = BTreeSet::from([id_of(&original)]);
    let changes = changes();
    for (name, apply) in &changes {
        let mut changed = original.clone();
        apply(&mut changed);
        assert_ne!(changed, original, "`{name}` changes the content");
        let id = changed
            .id()
            .unwrap_or_else(|error| panic!("`{name}` leaves a valid content: {error}"));
        assert!(ids.insert(id), "`{name}` gives an id of its own");
    }
    assert_eq!(ids.len(), changes.len() + 1);
}

/// Spec `snapshot-management`, scenario "Volatile fields change", at the level of the model:
/// what changed lives in `raw` and `meta` only.
#[test]
fn volatile_fields_change_raw_and_meta_never_change_the_id() {
    let first = Snapshot::new(sample(), raw(), meta()).expect("a snapshot");
    let later = Snapshot::new(
        sample(),
        BTreeMap::from([(
            "component:default/web".to_owned(),
            json!({
                "kind": "Component",
                "metadata": {
                    "name": "web", "uid": "u-2", "etag": "e-2",
                    "annotations": {"example.com/added": "1.5"}
                }
            }),
        )]),
        Meta {
            catalog_url: CATALOG_URL_FILE.to_owned(),
            ingested_at: "2027-01-01T00:00:00Z".to_owned(),
            tool_version: "9.9.9".to_owned(),
            kinds_ingested: strings(&["Component"]),
            drift: true,
        },
    )
    .expect("a snapshot");
    assert_ne!(first.raw, later.raw);
    assert_ne!(first.meta, later.meta);
    assert_eq!(first.id, later.id);
    assert_eq!(
        first.id,
        Snapshot::new(sample(), BTreeMap::new(), meta())
            .expect("a snapshot")
            .id
    );
}

#[test]
fn equal_content_from_different_catalog_urls_gives_the_same_id() {
    let from_file = Snapshot::new(sample(), raw(), meta()).expect("a snapshot");
    let from_api = Snapshot::new(
        sample(),
        raw(),
        Meta {
            catalog_url: "http://localhost:7007/api/catalog".to_owned(),
            ..meta()
        },
    )
    .expect("a snapshot");
    assert_eq!(from_file.meta.catalog_url, "file");
    assert_ne!(from_file.meta.catalog_url, from_api.meta.catalog_url);
    assert_eq!(from_file.id, from_api.id);
}

#[test]
fn the_content_has_no_catalog_url() {
    let value = serde_json::to_value(sample()).expect("JSON");
    let keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "definitions",
            "edges",
            "findings",
            "kindCounts",
            "nodes",
            "schemaVersion"
        ]
    );
}

#[test]
fn a_snapshot_holds_its_content_in_canonical_form() {
    let snapshot = Snapshot::new(sample(), raw(), meta()).expect("a snapshot");
    let ids: Vec<&str> = snapshot
        .content
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert_eq!(ids, ["api:default/orders", "component:default/web"]);
    assert_eq!(snapshot.content.nodes[1].tags, ["frontend", "web"]);
    assert_eq!(
        snapshot.content.edges[1].declared,
        ["apiConsumedBy", "consumesApi"]
    );
    assert_eq!(snapshot.id, id_of(&sample()));
    assert_eq!(snapshot.verify_id(), Ok(()));
}

#[test]
fn a_snapshot_survives_serialization_and_a_tampered_one_is_caught() {
    let snapshot = Snapshot::new(sample(), raw(), meta()).expect("a snapshot");
    let text = serde_json::to_string(&snapshot).expect("JSON");
    let mut read: Snapshot = serde_json::from_str(&text).expect("a snapshot");
    assert_eq!(read, snapshot);
    assert_eq!(read.verify_id(), Ok(()));

    read.content.nodes[0].name = "Tampered".to_owned();
    assert!(matches!(
        read.verify_id(),
        Err(ModelError::SnapshotIdMismatch { stored, .. }) if stored == snapshot.id
    ));
}

#[test]
fn records_use_the_field_names_of_the_architecture() {
    let snapshot = Snapshot::new(small(), raw(), meta()).expect("a snapshot");
    let value = serde_json::to_value(&snapshot).expect("JSON");
    assert_eq!(value["meta"]["catalogUrl"], "file");
    assert_eq!(value["meta"]["ingestedAt"], "2026-12-29T10:00:00Z");
    assert_eq!(value["meta"]["toolVersion"], "0.1.0");
    assert_eq!(value["meta"]["kindsIngested"], json!(["API", "Component"]));
    assert_eq!(value["meta"]["drift"], false);
    assert_eq!(value["content"]["schemaVersion"], 1);
    assert_eq!(value["content"]["kindCounts"]["location"], 2);
    assert_eq!(value["content"]["nodes"][0]["type"], "openapi");
    assert_eq!(
        value["content"]["edges"][0]["declaredBy"],
        "component:default/web"
    );
    assert_eq!(value["content"]["edges"][0]["class"], "api-consumption");
    assert_eq!(
        value["content"]["definitions"]["api:default/orders"]["status"],
        "parsed"
    );
    assert_eq!(
        value["raw"]["component:default/web"]["metadata"]["uid"],
        "u-1"
    );
    assert_eq!(value["id"], snapshot.id.as_str());
}

#[test]
fn an_edge_id_is_source_class_target() {
    assert_eq!(
        web_consumes_orders().id,
        "component:default/web api-consumption api:default/orders"
    );
    assert_eq!(
        edge_id("a:b/c", EdgeClass::Infrastructure, "resource:b/d"),
        "a:b/c infrastructure resource:b/d"
    );
}

#[test]
fn two_classes_between_the_same_nodes_are_two_edges() {
    let mut content = sample();
    content.edges.push(Edge::new(
        "component:default/web",
        EdgeClass::Technical,
        "api:default/orders",
        strings(&["dependsOn"]),
        "component:default/web",
        SOURCE_BACKSTAGE,
    ));
    let canonical = content.into_canonical().expect("canonical");
    assert_eq!(canonical.edges.len(), 3);
}

#[test]
fn edge_classes_and_statuses_are_written_in_kebab_case() {
    let classes = [
        (EdgeClass::Technical, "technical"),
        (EdgeClass::Infrastructure, "infrastructure"),
        (EdgeClass::ApiConsumption, "api-consumption"),
        (EdgeClass::ApiProvision, "api-provision"),
        (EdgeClass::Containment, "containment"),
        (EdgeClass::Ownership, "ownership"),
        (EdgeClass::Unknown, "unknown"),
    ];
    for (class, name) in classes {
        assert_eq!(class.as_str(), name);
        assert_eq!(serde_json::to_value(class).expect("JSON"), json!(name));
        assert_eq!(
            serde_json::from_value::<EdgeClass>(json!(name)).expect("a class"),
            class
        );
    }
    let statuses = [
        (ParseStatus::Parsed, "parsed"),
        (ParseStatus::Partial, "partial"),
        (ParseStatus::NoOperations, "no-operations"),
        (ParseStatus::UnresolvedPlaceholder, "unresolved-placeholder"),
        (ParseStatus::UnsupportedFormat, "unsupported-format"),
        (ParseStatus::Invalid, "invalid"),
        (ParseStatus::LimitExceeded, "limit-exceeded"),
        (ParseStatus::Missing, "missing"),
    ];
    for (status, name) in statuses {
        assert_eq!(serde_json::to_value(status).expect("JSON"), json!(name));
    }
    assert!(serde_json::from_value::<EdgeClass>(json!("organisation")).is_err());
}

#[test]
fn operations_are_named_by_the_fields_of_their_format() {
    let operations = [
        (
            Operation::OpenApi {
                method: "GET".to_owned(),
                path: "/a".to_owned(),
            },
            json!({"method": "GET", "path": "/a"}),
        ),
        (
            Operation::AsyncApi {
                action: "send".to_owned(),
                channel: "orders".to_owned(),
            },
            json!({"action": "send", "channel": "orders"}),
        ),
        (
            Operation::Grpc {
                service: "shop.Orders".to_owned(),
                method: "Get".to_owned(),
            },
            json!({"service": "shop.Orders", "method": "Get"}),
        ),
        (
            Operation::GraphQl {
                root: "Query".to_owned(),
                field: "orders".to_owned(),
            },
            json!({"root": "Query", "field": "orders"}),
        ),
    ];
    for (operation, value) in operations {
        assert_eq!(serde_json::to_value(&operation).expect("JSON"), value);
        assert_eq!(
            serde_json::from_value::<Operation>(value).expect("an operation"),
            operation
        );
    }
    assert!(
        serde_json::from_value::<Operation>(json!({"method": "GET", "path": "/a", "x": 1}))
            .is_err()
    );
    assert!(serde_json::from_value::<Operation>(json!({"method": "GET"})).is_err());
}

#[test]
fn an_unknown_field_is_refused() {
    let mut value = serde_json::to_value(small()).expect("JSON");
    value["catalogUrl"] = json!("file");
    assert!(serde_json::from_value::<Content>(value).is_err());

    let mut value = serde_json::to_value(small()).expect("JSON");
    value["nodes"][0]["uid"] = json!("u-1");
    assert!(serde_json::from_value::<Content>(value).is_err());
}

#[test]
fn a_node_id_occurring_twice_is_refused() {
    let mut content = sample();
    content.nodes.push(Node {
        title: Some("another".to_owned()),
        ..web()
    });
    assert_eq!(
        content.id(),
        Err(ModelError::DuplicateNode(
            "component:default/web".to_owned()
        ))
    );
}

#[test]
fn an_edge_id_occurring_twice_is_refused() {
    let mut content = sample();
    content.edges.push(web_consumes_orders());
    assert_eq!(
        content.id(),
        Err(ModelError::DuplicateEdge(web_consumes_orders().id))
    );
}

#[test]
fn an_edge_id_that_contradicts_its_endpoints_is_refused() {
    let mut content = sample();
    content.edges[0].target = "api:default/other".to_owned();
    assert_eq!(
        content.id(),
        Err(ModelError::EdgeIdMismatch {
            found: "component:default/web api-consumption api:default/orders".to_owned(),
            expected: "component:default/web api-consumption api:default/other".to_owned(),
        })
    );
}

#[test]
fn a_count_beyond_the_exact_integer_range_is_refused() {
    let mut content = sample();
    content.kind_counts.insert("component".to_owned(), u64::MAX);
    assert!(matches!(
        content.id(),
        Err(ModelError::CanonicalJson(
            CanonicalJsonError::IntegerOutOfRange(_)
        ))
    ));
}

#[test]
fn a_snapshot_id_is_64_lower_case_hexadecimal_characters() {
    let id = id_of(&sample());
    assert_eq!(id.as_str().len(), 64);
    assert_eq!(id.as_str().parse::<SnapshotId>(), Ok(id.clone()));
    assert_eq!(id.to_string(), id.as_str());
    for bad in [
        String::new(),
        "abc".to_owned(),
        id.as_str().to_uppercase(),
        format!("{id}0"),
        "g".repeat(64),
    ] {
        assert_eq!(
            bad.parse::<SnapshotId>(),
            Err(ModelError::InvalidSnapshotId(bad.clone()))
        );
        assert!(serde_json::from_value::<SnapshotId>(json!(bad)).is_err());
    }
}

/// The canonical bytes are the ones the tree of the whole document gives, whether the
/// content was in canonical form already (no copy is made of it then) or not.
#[test]
fn canonical_bytes_do_not_depend_on_how_they_are_written() {
    let through_the_tree = |content: &Content| {
        let value = serde_json::to_value(content).expect("JSON");
        let mut out = Vec::new();
        crate::canonical_json::write_value(&value, &mut out).expect("canonical");
        out
    };
    let canonical = sample().into_canonical().expect("canonical");
    assert!(canonical.is_canonical());
    assert!(!sample().is_canonical(), "the sample is not sorted");
    let expected = through_the_tree(&canonical);
    assert_eq!(canonical.canonical_json().expect("canonical"), expected);
    assert_eq!(sample().canonical_json().expect("canonical"), expected);
}

/// A content that is sorted and still not canonical is refused as before: the check that
/// spares the copy accepts nothing `into_canonical` refuses or changes.
#[test]
fn a_sorted_content_that_is_not_canonical_is_not_taken_for_one() {
    let canonical = sample().into_canonical().expect("canonical");

    let mut twice = canonical.clone();
    twice.nodes.insert(1, twice.nodes[0].clone());
    assert!(!twice.is_canonical());
    assert!(matches!(
        twice.canonical_json(),
        Err(ModelError::DuplicateNode(_))
    ));

    let mut renamed = canonical.clone();
    renamed.edges[0].target.push('x');
    assert!(!renamed.is_canonical());
    assert!(matches!(
        renamed.canonical_json(),
        Err(ModelError::EdgeIdMismatch { .. })
    ));

    // An id that has the length and the ends of the right one, and another class.
    let mut other_class = canonical.clone();
    let edge = other_class
        .edges
        .iter_mut()
        .find(|edge| edge.class == EdgeClass::ApiConsumption)
        .expect("the sample has an edge of this class");
    edge.id = edge.id.replace(" api-consumption ", " api-provisionxx ");
    assert_ne!(edge.id, edge_id(&edge.source, edge.class, &edge.target));
    assert_eq!(
        edge.id.len(),
        edge_id(&edge.source, edge.class, &edge.target).len()
    );
    assert!(!other_class.is_canonical());

    for change in [
        (|content: &mut Content| content.nodes[1].tags.reverse()) as fn(&mut Content),
        |content| content.edges[1].declared.reverse(),
        |content| content.edges.reverse(),
        |content| content.findings.push(content.findings[0].clone()),
        |content| {
            for definition in content.definitions.values_mut() {
                definition.operations.reverse();
            }
        },
    ] {
        let mut changed = canonical.clone();
        change(&mut changed);
        assert!(!changed.is_canonical());
        assert_eq!(changed.id(), canonical.id());
    }
}

/// A raw entity is kept as its JSON text. The file of a snapshot is what it was when the
/// entities were kept as trees: compact, keys sorted.
#[test]
fn a_raw_entity_is_stored_as_the_compact_json_of_its_value() {
    let snapshot = Snapshot::new(sample(), raw(), meta()).expect("a snapshot");
    let entity = &snapshot.raw["component:default/web"];
    assert_eq!(
        entity.json(),
        r#"{"kind":"Component","metadata":{"etag":"e-1","name":"web","uid":"u-1"}}"#
    );
    assert_eq!(
        entity.to_value().expect("JSON"),
        raw()["component:default/web"]
    );

    let text = serde_json::to_string(&snapshot).expect("JSON");
    assert!(text.contains(&format!(
        r#""raw":{}"#,
        serde_json::to_string(&raw()).expect("JSON")
    )));
    let read: Snapshot = serde_json::from_str(&text).expect("a snapshot");
    assert_eq!(read.raw, snapshot.raw);
    assert_eq!(serde_json::to_string(&read).expect("JSON"), text);
}
