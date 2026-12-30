//! "Offline validation against the pinned CRDs" of the spec `litmus-export`: the manifests of
//! every golden package against the schemas of the vendored installation file of Litmus 3.33.0.
//!
//! The schemas are those of the API server, made strict: a field a schema does not know is
//! refused, where the API server drops it without a word unless it is asked to be strict. Where
//! a schema is marked open, any field passes, here as on a cluster: the last test holds the list
//! `docs/reference/experiment-proposals.md` gives of what is therefore not caught.

use serde_json::{Map, Value, json};
use target_proposal::canonical_json::sha256_hex;

mod common;

use common::{ENGINE, EXPERIMENT, GOLDEN, golden};

const CRDS: &str = include_str!("../vendor/3.33.0/litmus-operator-v3.33.0.yaml");
const CRDS_SHA256: &str = "0e91c8b555d92ae04464813dd65f7aac2df279731670116f9a67678616a5a8d4";

const OPEN: &str = "x-kubernetes-preserve-unknown-fields";

/// The strict validator of a kind, from the vendored file and from nothing else.
fn validator(kind: &str) -> jsonschema::Validator {
    assert_eq!(
        sha256_hex(CRDS.as_bytes()),
        CRDS_SHA256,
        "litmus-operator-v3.33.0.yaml is not the published file"
    );
    let mut schemas: Vec<Value> = serde_yaml_ng::Deserializer::from_str(CRDS)
        .map(|document| serde::Deserialize::deserialize(document).expect("YAML"))
        .filter(|resource: &Value| {
            resource["kind"] == "CustomResourceDefinition"
                && resource["spec"]["names"]["kind"] == kind
        })
        .map(|mut resource| {
            assert_eq!(resource["spec"]["group"], "litmuschaos.io");
            let versions = resource["spec"]["versions"].as_array().expect("a list");
            assert_eq!(versions.len(), 1);
            assert_eq!(versions[0]["name"], "v1alpha1");
            resource["spec"]["versions"][0]["schema"]["openAPIV3Schema"].take()
        })
        .collect();
    assert_eq!(schemas.len(), 1, "one CRD for {kind}");
    let mut schema = schemas.remove(0);
    close(&mut schema);
    // The schema leaves these three to the API server.
    let root = schema.as_object_mut().expect("a schema");
    let properties = root["properties"].as_object_mut().expect("properties");
    properties.insert(
        "apiVersion".to_owned(),
        json!({"const": "litmuschaos.io/v1alpha1"}),
    );
    properties.insert("kind".to_owned(), json!({"const": kind}));
    properties.insert("metadata".to_owned(), metadata());
    root.insert(
        "required".to_owned(),
        json!(["apiVersion", "kind", "metadata", "spec"]),
    );
    jsonschema::draft202012::new(&schema).expect("a JSON Schema")
}

/// The part of the metadata of a resource a package writes.
fn metadata() -> Value {
    let texts = json!({"type": "object", "additionalProperties": {"type": "string"}});
    json!({
        "type": "object",
        "required": ["name"],
        "additionalProperties": false,
        "properties": {
            "name": {"type": "string"},
            "namespace": {"type": "string"},
            "labels": texts,
            "annotations": texts,
        },
    })
}

/// Refuses what a schema does not name, in it and in every schema below, unless it is open.
fn close(schema: &mut Value) {
    let Some(schema) = schema.as_object_mut() else {
        return;
    };
    let is_object = schema.get("type").is_some_and(|kind| kind == "object")
        || schema.contains_key("properties");
    let is_open = schema.get(OPEN).is_some_and(|open| open == true);
    if is_object && !is_open && !schema.contains_key("additionalProperties") {
        schema.insert("additionalProperties".to_owned(), json!(false));
    }
    if let Some(Value::Object(properties)) = schema.get_mut("properties") {
        properties.values_mut().for_each(close);
    }
    // Not `anyOf` and `oneOf`: they judge again a value the schema around them names.
    for below in ["items", "additionalProperties"] {
        if let Some(below) = schema.get_mut(below) {
            close(below);
        }
    }
}

fn manifest(text: &str) -> Value {
    serde_yaml_ng::from_str(text).expect("one YAML document")
}

/// What a validator says of a document: a line for each defect.
fn defects(validator: &jsonschema::Validator, document: &Value) -> Vec<String> {
    validator
        .iter_errors(document)
        .map(|error| format!("{}: {error}", error.instance_path()))
        .collect()
}

/// The golden engine of `complete` with one value changed.
fn changed(pointer: &str, value: Value) -> Value {
    let mut engine = manifest(&golden("complete", ENGINE));
    *engine
        .pointer_mut(pointer)
        .unwrap_or_else(|| panic!("no {pointer}")) = value;
    engine
}

/// The golden engine of `complete` with a field added to an object.
fn with_field(pointer: &str, field: &str, value: Value) -> Value {
    let mut engine = manifest(&golden("complete", ENGINE));
    let object: &mut Map<String, Value> = engine
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .unwrap_or_else(|| panic!("no {pointer}"));
    assert!(object.insert(field.to_owned(), value).is_none());
    engine
}

const COMPONENTS: &str = "/spec/experiments/0/spec/components";
const PROBE: &str = "/spec/experiments/0/spec/probe/0";

#[test]
fn golden_manifests_are_valid() {
    let engines = validator("ChaosEngine");
    let experiments = validator("ChaosExperiment");
    for name in GOLDEN {
        for (validator, path) in [(&engines, ENGINE), (&experiments, EXPERIMENT)] {
            let defects = defects(validator, &manifest(&golden(name, path)));
            assert!(defects.is_empty(), "{name}: {path}: {defects:#?}");
        }
    }
}

#[test]
fn unquoted_value_is_caught() {
    let text = golden("complete", ENGINE);
    let unquoted = text.replacen(
        "name: TOTAL_CHAOS_DURATION\n          value: \"30\"",
        "name: TOTAL_CHAOS_DURATION\n          value: 30",
        1,
    );
    assert_ne!(text, unquoted);
    let defects = defects(&validator("ChaosEngine"), &manifest(&unquoted));
    assert_eq!(defects.len(), 1, "{defects:#?}");
    assert!(
        defects[0].starts_with(&format!("{COMPONENTS}/env/0/value: ")),
        "{defects:#?}"
    );
}

/// A wrong type, a value outside an enumeration, a missing field, and an unknown one wherever
/// the schema is closed.
#[test]
fn another_defect_is_caught() {
    let validator = validator("ChaosEngine");
    for (what, engine) in [
        ("the state", changed("/spec/engineState", json!("paused"))),
        (
            "the kind of the workload",
            changed("/spec/appinfo/appkind", json!("cronjob")),
        ),
        (
            "the type of a probe",
            changed(&format!("{PROBE}/type"), json!("cProbe")),
        ),
        (
            "the mode of a probe",
            changed(&format!("{PROBE}/mode"), json!("Always")),
        ),
        (
            "an unquoted response code",
            changed(
                &format!("{PROBE}/httpProbe~1inputs/method/get/responseCode"),
                json!(200),
            ),
        ),
        (
            "a quoted number of attempts",
            changed(&format!("{PROBE}/runProperties/attempt"), json!("3")),
        ),
        (
            "a field beside the coordinates",
            with_field("/spec/appinfo", "labelMatchMode", json!("intersection")),
        ),
        (
            "a header",
            with_field(&format!("{PROBE}/httpProbe~1inputs"), "headers", json!([])),
        ),
        (
            "a misspelt timing",
            with_field(
                &format!("{PROBE}/runProperties"),
                "probeTimeOut",
                json!("2s"),
            ),
        ),
        ("a field at the root", with_field("", "spce", json!({}))),
        ("another kind", changed("/kind", json!("ChaosExperiment"))),
        (
            "a label that is no text",
            with_field("/metadata/labels", "a", json!(1)),
        ),
    ] {
        assert!(!defects(&validator, &engine).is_empty(), "{what}");
    }
}

/// What the reference says this validation cannot catch: the schema is open there.
#[test]
fn a_field_directly_under_the_specification_is_not_caught() {
    let validator = validator("ChaosEngine");
    for (what, engine) in [
        (
            "a field Litmus 3 dropped",
            with_field("/spec", "annotationCheck", json!("true")),
        ),
        (
            "a misspelt field",
            with_field("/spec", "engineSate", json!("stop")),
        ),
        (
            "a misspelt field of the components",
            with_field(COMPONENTS, "statusCheckTimeout", json!({"delay": 2})),
        ),
        (
            "a tunable the fault does not have",
            changed(&format!("{COMPONENTS}/env/0/name"), json!("TOTAL_CHAOS")),
        ),
        (
            "a value the fault does not take",
            changed(&format!("{COMPONENTS}/env/0/value"), json!("soon")),
        ),
    ] {
        let defects = defects(&validator, &engine);
        assert!(defects.is_empty(), "{what}: {defects:#?}");
    }
}
