//! The scenarios of the four definition requirements of spec `canonical-graph-model`, on the
//! fixture `api-definitions`. One test per scenario, named after it.
//!
//! The entity file is read here, in the test: `target-core` itself does no IO. A definition
//! whose bytes are not valid UTF-8 cannot be written in an entity file, which is UTF-8 text:
//! that half of "Deep nesting and bad encoding" goes through `apidef::record_bytes`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde_json::Value;
use target_core::apidef;
use target_core::model::{ApiDefinition, DefinitionFormat, Operation, ParseStatus};
use target_core::normalize::{Normalized, entity_ref, normalize};

const FIXTURE: &str = "api-definitions";

/// Every API of the fixture, with the status it is built for.
const STATUSES: [(&str, ParseStatus); 15] = [
    ("billing-swagger", ParseStatus::Parsed),
    ("catalog-graphql", ParseStatus::Parsed),
    ("events-asyncapi2", ParseStatus::Parsed),
    ("events-asyncapi3", ParseStatus::Parsed),
    ("invalid-duplicate-key", ParseStatus::Invalid),
    ("inventory-grpc", ParseStatus::Parsed),
    ("limit-alias-bomb", ParseStatus::LimitExceeded),
    ("limit-deep-nesting", ParseStatus::LimitExceeded),
    ("merge-keys", ParseStatus::Parsed),
    ("missing-empty", ParseStatus::Missing),
    ("no-operations", ParseStatus::NoOperations),
    ("orders-openapi", ParseStatus::Parsed),
    ("partial-ref", ParseStatus::Partial),
    ("unresolved-text", ParseStatus::UnresolvedPlaceholder),
    ("unsupported-editions", ParseStatus::UnsupportedFormat),
];

/// The entities of the fixture, as the catalog API would return them.
fn entities() -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(FIXTURE)
        .join("entities.yaml");
    let yaml = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{FIXTURE}: {error}"));
    serde_saphyr::from_multiple(&yaml).unwrap_or_else(|error| panic!("{FIXTURE}: {error}"))
}

/// Normalizes entities the way a file ingest does: every entity of the file exists.
fn normalize_all(entities: &[Value]) -> Normalized {
    let existing: BTreeSet<String> = entities.iter().filter_map(entity_ref).collect();
    normalize(entities, &existing)
}

fn definitions() -> BTreeMap<String, ApiDefinition> {
    normalize_all(&entities()).content.definitions
}

fn api_id(name: &str) -> String {
    format!("api:default/{name}")
}

fn definition<'a>(
    definitions: &'a BTreeMap<String, ApiDefinition>,
    name: &str,
) -> &'a ApiDefinition {
    definitions
        .get(&api_id(name))
        .unwrap_or_else(|| panic!("no definition record for {name}"))
}

/// The definition text of an API of the fixture, as the entity file holds it.
fn text(entities: &[Value], name: &str) -> String {
    let id = api_id(name);
    let entity = entities
        .iter()
        .find(|entity| entity_ref(entity).as_deref() == Some(id.as_str()))
        .unwrap_or_else(|| panic!("no entity {name}"));
    entity["spec"]["definition"]
        .as_str()
        .unwrap_or_else(|| panic!("the definition of {name} is not text"))
        .to_owned()
}

/// The definitions of every API but `name`, normalized without the entity `name`.
fn without(entities: &[Value], name: &str) -> BTreeMap<String, ApiDefinition> {
    let id = api_id(name);
    let others: Vec<Value> = entities
        .iter()
        .filter(|entity| entity_ref(entity).as_deref() != Some(id.as_str()))
        .cloned()
        .collect();
    assert_eq!(others.len(), entities.len() - 1, "{name} is one entity");
    normalize_all(&others).content.definitions
}

fn open_api(method: &str, path: &str) -> Operation {
    Operation::OpenApi {
        method: method.to_owned(),
        path: path.to_owned(),
    }
}

fn async_api(action: &str, channel: &str) -> Operation {
    Operation::AsyncApi {
        action: action.to_owned(),
        channel: channel.to_owned(),
    }
}

fn grpc(service: &str, method: &str) -> Operation {
    Operation::Grpc {
        service: service.to_owned(),
        method: method.to_owned(),
    }
}

fn graphql(root: &str, field: &str) -> Operation {
    Operation::GraphQl {
        root: root.to_owned(),
        field: field.to_owned(),
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: API definition is recorded by hash, size, format and status
// ---------------------------------------------------------------------------------------

#[test]
fn record_replaces_the_text() {
    let entities = entities();
    let normalized = normalize_all(&entities);
    let definitions = &normalized.content.definitions;

    // Every API has a record, and nothing else has one.
    let apis: Vec<String> = normalized
        .content
        .nodes
        .iter()
        .filter(|node| node.kind == "api")
        .map(|node| node.id.clone())
        .collect();
    assert_eq!(apis.len(), STATUSES.len());
    assert_eq!(definitions.keys().cloned().collect::<Vec<_>>(), apis);
    for (id, record) in definitions {
        assert_eq!(record.sha256.len(), 64, "{id}");
        assert!(
            record
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "{id}"
        );
    }
    // The size is that of the definition text, and the hash is that of its bytes.
    for name in ["orders-openapi", "inventory-grpc", "limit-alias-bomb"] {
        let text = text(&entities, name);
        let record = definition(definitions, name);
        assert_eq!(record.bytes, text.len() as u64, "{name}");
        assert_eq!(
            *record,
            apidef::record_bytes(text.as_bytes(), None),
            "{name}"
        );
    }
    let empty = definition(definitions, "missing-empty");
    assert_eq!(empty.bytes, 0);
    assert_eq!(
        empty.sha256,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_ne!(
        definition(definitions, "orders-openapi").sha256,
        definition(definitions, "billing-swagger").sha256
    );

    // What occurs only inside a definition occurs nowhere in the result.
    let file = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(FIXTURE)
            .join("entities.yaml"),
    )
    .expect("the entity file");
    let everything = format!(
        "{}{}",
        serde_json::to_string(&normalized.content).expect("content is JSON"),
        serde_json::to_string(&normalized.raw).expect("raw is JSON")
    );
    for only_in_a_definition in [
        "orders.internal.corp.invalid",
        "billing.internal.corp.invalid",
        "broker.internal.corp.invalid",
        "specs.internal.corp.invalid",
        "corp.invalid",
        "fixture-credential-0001",
        "Bearer",
    ] {
        assert!(
            file.contains(only_in_a_definition),
            "{only_in_a_definition}"
        );
        assert!(
            !everything.contains(only_in_a_definition),
            "{only_in_a_definition}"
        );
    }
    // Nor does any line of any definition, in a reason or anywhere else. Lines that are an
    // operation's own name, such as a path, are in the operations and are left out here.
    for name in STATUSES.map(|(name, _)| name) {
        if name == "unresolved-text" {
            continue;
        }
        for line in text(&entities, name).lines().map(str::trim) {
            if line.len() >= 24 {
                assert!(!everything.contains(line), "{name}: {line}");
            }
        }
        let reason = &definition(definitions, name).reason;
        assert!(reason.len() < 200, "{name}: {reason}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Operations are extracted per definition format
// ---------------------------------------------------------------------------------------

#[test]
fn openapi_and_swagger() {
    let definitions = definitions();
    let openapi = definition(&definitions, "orders-openapi");
    assert_eq!(openapi.format, DefinitionFormat::Openapi);
    assert_eq!(openapi.status, ParseStatus::Parsed);
    assert_eq!(openapi.reason, "");
    // Each declared method and path pair, under `paths` and under `webhooks`, and nothing
    // else: `parameters` and `x-internal` of a path item are no method.
    assert_eq!(
        openapi.operations,
        [
            open_api("DELETE", "/orders/{id}"),
            open_api("GET", "/orders"),
            open_api("POST", "/orders"),
            open_api("POST", "orderShipped"),
        ]
    );
    let swagger = definition(&definitions, "billing-swagger");
    assert_eq!(swagger.format, DefinitionFormat::Openapi);
    assert_eq!(swagger.status, ParseStatus::Parsed);
    assert_eq!(
        swagger.operations,
        [
            open_api("GET", "/invoices"),
            open_api("PATCH", "/invoices/{id}"),
            open_api("PUT", "/invoices/{id}"),
        ]
    );
}

#[test]
fn asyncapi_2_and_3_read_the_same() {
    let entities = entities();
    let definitions = normalize_all(&entities).content.definitions;
    // The fixture is what the scenario says: `publish` on one channel, `subscribe` on
    // another.
    let written: Value =
        serde_saphyr::from_str(&text(&entities, "events-asyncapi2")).expect("YAML");
    assert!(written["channels"]["orders/created"]["publish"].is_object());
    assert!(written["channels"]["orders/cancelled"]["subscribe"].is_object());

    let two = definition(&definitions, "events-asyncapi2");
    assert_eq!(two.format, DefinitionFormat::Asyncapi);
    assert_eq!(two.status, ParseStatus::Parsed);
    assert_eq!(
        two.operations,
        [
            async_api("receive", "orders/created"),
            async_api("send", "orders/cancelled"),
        ]
    );
    let three = definition(&definitions, "events-asyncapi3");
    assert_eq!(three.format, DefinitionFormat::Asyncapi);
    assert_eq!(three.status, ParseStatus::Parsed);
    assert_eq!(
        three.operations,
        [
            async_api("receive", "shipments/requested"),
            async_api("send", "shipments/done"),
        ]
    );
}

#[test]
fn grpc_and_graphql() {
    let definitions = definitions();
    let proto = definition(&definitions, "inventory-grpc");
    assert_eq!(proto.format, DefinitionFormat::Grpc);
    assert_eq!(proto.status, ParseStatus::Parsed);
    assert_eq!(
        proto.operations,
        [
            grpc("shop.inventory.v1.Admin", "Recount"),
            grpc("shop.inventory.v1.Inventory", "GetStock"),
            grpc("shop.inventory.v1.Inventory", "WatchStock"),
        ]
    );
    let schema = definition(&definitions, "catalog-graphql");
    assert_eq!(schema.format, DefinitionFormat::Graphql);
    assert_eq!(schema.status, ParseStatus::Parsed);
    // The query root is the type the schema declares; `search` comes from a type
    // extension; the fields of `Product` are no operation.
    assert_eq!(
        schema.operations,
        [
            graphql("Mutation", "renameProduct"),
            graphql("Query", "product"),
            graphql("Query", "products"),
            graphql("Query", "search"),
            graphql("Subscription", "productChanged"),
        ]
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Every definition receives exactly one parse status
// ---------------------------------------------------------------------------------------

#[test]
fn one_definition_per_status() {
    let definitions = definitions();
    let mut seen = BTreeSet::new();
    for (name, status) in STATUSES {
        let record = definition(&definitions, name);
        assert_eq!(record.status, status, "{name}: {}", record.reason);
        seen.insert(status);
        match status {
            ParseStatus::Parsed => {
                assert!(!record.operations.is_empty(), "{name}");
                assert_eq!(record.reason, "", "{name}");
            }
            ParseStatus::Partial => assert!(!record.reason.is_empty(), "{name}"),
            _ => {
                assert!(record.operations.is_empty(), "{name}");
                assert!(!record.reason.is_empty(), "{name}");
            }
        }
    }
    assert_eq!(definitions.len(), STATUSES.len());
    assert_eq!(
        seen,
        BTreeSet::from([
            ParseStatus::Parsed,
            ParseStatus::Partial,
            ParseStatus::NoOperations,
            ParseStatus::UnresolvedPlaceholder,
            ParseStatus::UnsupportedFormat,
            ParseStatus::Invalid,
            ParseStatus::LimitExceeded,
            ParseStatus::Missing,
        ])
    );
    // The API with a `$ref` path item still lists its other operations.
    let partial = definition(&definitions, "partial-ref");
    assert_eq!(
        partial.operations,
        [open_api("GET", "/local"), open_api("POST", "/also-local")]
    );
    assert_eq!(partial.reason, "skipped: a path item behind `$ref` (1)");
}

#[test]
fn statuses_that_are_easy_to_confuse() {
    let entities = entities();
    let definitions = normalize_all(&entities).content.definitions;
    let written = |name: &str| {
        let id = api_id(name);
        entities
            .iter()
            .find(|entity| entity_ref(entity).as_deref() == Some(id.as_str()))
            .map(|entity| entity["spec"]["definition"].clone())
            .unwrap_or_else(|| panic!("no entity {name}"))
    };
    // The fixture is what the scenario says.
    assert_eq!(written("missing-empty"), "");
    assert!(written("unresolved-text")["$text"].is_string());
    assert!(text(&entities, "unsupported-editions").starts_with("edition = "));
    assert_eq!(
        text(&entities, "invalid-duplicate-key")
            .matches("  /twice:")
            .count(),
        2
    );

    assert_eq!(
        definition(&definitions, "missing-empty").status,
        ParseStatus::Missing
    );
    let placeholder = definition(&definitions, "unresolved-text");
    assert_eq!(placeholder.status, ParseStatus::UnresolvedPlaceholder);
    assert!(placeholder.bytes > 0);
    let editions = definition(&definitions, "unsupported-editions");
    assert_eq!(editions.status, ParseStatus::UnsupportedFormat);
    assert_eq!(editions.format, DefinitionFormat::Grpc);
    let duplicate = definition(&definitions, "invalid-duplicate-key");
    assert_eq!(duplicate.status, ParseStatus::Invalid);
    assert_eq!(duplicate.reason, "a key is declared twice");
}

// ---------------------------------------------------------------------------------------
// Requirement: Hostile definitions are bounded and never stop normalization
// ---------------------------------------------------------------------------------------

#[test]
fn alias_bomb() {
    let entities = entities();
    let bomb = text(&entities, "limit-alias-bomb");
    assert!(bomb.len() < 1000, "the bomb is {} bytes", bomb.len());
    assert!(bomb.contains("&a9") && bomb.contains("*a8"));

    let mut with_bomb = normalize_all(&entities).content.definitions;
    let record = with_bomb
        .remove(&api_id("limit-alias-bomb"))
        .expect("the record of the bomb");
    assert_eq!(record.status, ParseStatus::LimitExceeded);
    assert!(record.operations.is_empty());
    assert_eq!(record.bytes, bomb.len() as u64);
    // Every other API has the status, and the whole record, it has without the bomb.
    assert_eq!(with_bomb, without(&entities, "limit-alias-bomb"));
    assert_eq!(with_bomb.len(), STATUSES.len() - 1);
}

#[test]
fn merge_keys_are_applied() {
    let entities = entities();
    let written = text(&entities, "merge-keys");
    assert_eq!(written.matches("<<: *read-write").count(), 2);
    // No method is written under a path: all but one come from the merged mapping.
    let definitions = normalize_all(&entities).content.definitions;
    let record = definition(&definitions, "merge-keys");
    assert_eq!(record.status, ParseStatus::Parsed);
    assert_eq!(
        record.operations,
        [
            open_api("DELETE", "/profile"),
            open_api("GET", "/profile"),
            open_api("GET", "/settings"),
            open_api("PUT", "/profile"),
            open_api("PUT", "/settings"),
        ]
    );
}

#[test]
fn deep_nesting_and_bad_encoding() {
    let entities = entities();
    let deep = text(&entities, "limit-deep-nesting");
    let deepest = deep.lines().map(|line| line.matches('[').count()).max();
    assert!(deepest > Some(64), "the fixture nests {deepest:?} levels");

    let mut with_deep = normalize_all(&entities).content.definitions;
    let record = with_deep
        .remove(&api_id("limit-deep-nesting"))
        .expect("the record of the deep definition");
    assert_eq!(record.status, ParseStatus::LimitExceeded);
    assert!(record.operations.is_empty());
    // Normalization completes with every other API unchanged.
    assert_eq!(with_deep, without(&entities, "limit-deep-nesting"));

    // Bytes that are not UTF-8 cannot be written in an entity file: the same definition as
    // an API of the fixture, with one byte of Latin-1 in it, through the byte-level entry.
    let mut bytes = text(&entities, "orders-openapi").into_bytes();
    let title = bytes
        .windows(6)
        .position(|window| window == b"Orders")
        .expect("the title");
    bytes[title + 1] = 0xe9;
    assert!(std::str::from_utf8(&bytes).is_err());
    let record = apidef::record_bytes(&bytes, Some("openapi"));
    assert_eq!(record.status, ParseStatus::Invalid);
    assert!(record.operations.is_empty());
    assert_eq!(record.bytes, bytes.len() as u64);
    assert_eq!(record.format, DefinitionFormat::Unknown);
}

// ---------------------------------------------------------------------------------------
// Beyond the scenarios
// ---------------------------------------------------------------------------------------

#[test]
fn definitions_do_not_depend_on_the_order_of_the_entities() {
    let mut entities = entities();
    let expected = normalize_all(&entities).content;
    entities.reverse();
    let reversed = normalize_all(&entities).content;
    assert_eq!(reversed, expected);
    assert_eq!(reversed.id().expect("an id"), expected.id().expect("an id"));
    // The content is already in its canonical form, operations sorted.
    assert_eq!(
        expected.clone().into_canonical().expect("canonical"),
        expected
    );
}
