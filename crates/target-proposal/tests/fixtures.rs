//! The set `proposals` (`fixtures/proposals/README.md`): each file is `complete` but for the
//! difference its name states, and no file is left out of this list.

use serde_json::Value;

mod common;

use common::{COMPLETE, fixture, fixture_names, fixture_text};

/// Every file but `complete` with the paths at which it differs from it. An entry of
/// `resolution` is named by its field.
const DIFFERENCES: [(&str, &[&str]); 34] = [
    ("complete-json", &[]),
    ("complete-retitled", &["title"]),
    (
        "draft-as-generated",
        &[
            "resolution/validation.probes[0].url/evidence",
            "resolution/validation.probes[0].url/source",
            "resolution/workload.environment/source",
            "resolution/workload.kind/source",
            "resolution/workload.serviceAccount/source",
            "safety/allowedEnvironments",
            "validation/probes/0/attempts",
            "validation/probes/0/url",
            "workload/environment",
            "workload/kind",
            "workload/serviceAccount",
        ],
    ),
    ("environment-unlisted", &["workload/environment"]),
    ("fault-unknown", &["fault/kind"]),
    ("kind-daemonset", &["workload/kind"]),
    ("kind-statefulset", &["workload/kind"]),
    (
        "litmus-other-version",
        &[
            "executionRequirements/cluster/0",
            "executionRequirements/litmusVersion",
        ],
    ),
    ("markup-title", &["description", "title"]),
    ("one-inferred", ANOTHER_HUB_INFERRED),
    ("selector-double-equal", SUPPLIED_SELECTOR),
    ("selector-empty-value", SUPPLIED_SELECTOR),
    ("selector-multi", ANOTHER_HUB_DECLARED),
    ("selector-not-equal", SUPPLIED_SELECTOR),
    ("selector-set-based", ANOTHER_HUB_DECLARED),
    (
        "two-probes",
        &["resolution/validation.probes[1].url", "validation/probes"],
    ),
    ("invalid/declared-not-following", &["workload/namespace"]),
    ("invalid/duration-over-bound", &["fault/durationSeconds"]),
    (
        "invalid/entry-without-field",
        &["resolution/workload.cluster"],
    ),
    ("invalid/float-duration", &["fault/durationSeconds"]),
    ("invalid/interval-under-bound", &["fault/intervalSeconds"]),
    ("invalid/probe-ftp", &["validation/probes/0/url"]),
    ("invalid/probe-header", &["validation/probes/0/headers"]),
    ("invalid/probe-post", &["validation/probes/0/method"]),
    ("invalid/probe-query", &["validation/probes/0/url"]),
    ("invalid/probe-template", &["validation/probes/0/url"]),
    ("invalid/probe-userinfo", &["validation/probes/0/url"]),
    (
        "invalid/share-100",
        &["fault/scope/kind", "fault/scope/percent"],
    ),
    ("invalid/status-field", &["status"]),
    ("invalid/unknown-field", &["workload/replicas"]),
    (
        "invalid/value-under-inferred",
        &[
            "resolution/workload.selector/evidence",
            "resolution/workload.selector/rule",
            "resolution/workload.selector/source",
            "resolution/workload.selector/suggestion",
        ],
    ),
    (
        "invalid/value-without-entry",
        &["resolution/workload.namespace"],
    ),
    ("invalid/wrong-id", &["id"]),
    ("complete", &[]),
];

const SUPPLIED_SELECTOR: &[&str] = &[
    "resolution/workload.selector/evidence",
    "resolution/workload.selector/rule",
    "resolution/workload.selector/source",
    "workload/selector",
];

/// The draft of a hub that provides no API and declares no namespace. The name of the hub is
/// not a difference.
const ANOTHER_HUB_DECLARED: &[&str] = &[
    "description",
    "id",
    "origin/evidence/value",
    "resolution/workload.namespace/evidence",
    "resolution/workload.namespace/rule",
    "resolution/workload.namespace/source",
    "resolution/workload.selector/evidence/annotation/text",
    "workload/selector",
];

const ANOTHER_HUB_INFERRED: &[&str] = &[
    "description",
    "id",
    "origin/evidence/value",
    "resolution/workload.namespace/evidence",
    "resolution/workload.namespace/rule",
    "resolution/workload.namespace/source",
    "resolution/workload.selector/evidence/annotation",
    "resolution/workload.selector/evidence/reasoning",
    "resolution/workload.selector/rule",
    "resolution/workload.selector/source",
    "resolution/workload.selector/suggestion",
    "workload/selector",
];

/// A file with the hub it is about renamed, and `resolution` as a mapping by field.
fn document(text: &str) -> Value {
    let text = ["hub-name", "hub-set", "hub-multi"]
        .iter()
        .fold(text.to_owned(), |text, hub| {
            text.replace(&format!("default/{hub}"), "default/hub-selector")
                .replace(&format!("name: {hub}"), "name: hub-selector")
                .replace(&format!("http://{hub}."), "http://hub-selector.")
                .replace(&format!("title: {hub} "), "title: hub-selector ")
        });
    let mut document: Value = serde_saphyr::from_str(&text).expect("YAML");
    let entries = document["resolution"].as_array().expect("a list").clone();
    let mut by_field = serde_json::Map::new();
    for entry in entries {
        let field = entry["field"].as_str().expect("a path").to_owned();
        assert!(by_field.insert(field, entry).is_none(), "one entry a field");
    }
    document["resolution"] = by_field.into();
    document
}

fn differences(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    let below = |key: &str| {
        if path.is_empty() {
            key.to_owned()
        } else {
            format!("{path}/{key}")
        }
    };
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|key| !a.contains_key(*key))) {
                match (a.get(key), b.get(key)) {
                    (Some(a), Some(b)) => differences(a, b, &below(key), out),
                    _ => out.push(below(key)),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                differences(a, b, &below(&index.to_string()), out);
            }
        }
        _ if a == b => {}
        _ => out.push(path.to_owned()),
    }
}

#[test]
fn every_file_is_listed() {
    let mut listed: Vec<&str> = DIFFERENCES.iter().map(|(name, _)| *name).collect();
    listed.sort_unstable();
    assert_eq!(fixture_names(), listed);
}

#[test]
fn a_file_differs_from_complete_as_its_name_states_and_by_nothing_else() {
    let complete = document(COMPLETE);
    for (name, expected) in DIFFERENCES {
        let mut found = Vec::new();
        differences(&complete, &document(&fixture_text(name)), "", &mut found);
        found.sort();
        assert_eq!(found, expected, "{name}");
    }
}

#[test]
fn a_file_with_the_shape_of_a_proposal_reads_back_as_written() {
    for name in fixture_names() {
        if name.starts_with("invalid/") || name == "fault-unknown" || name == "complete-json" {
            continue;
        }
        let yaml = fixture(&name).to_yaml().expect("YAML");
        assert_eq!(yaml, fixture_text(&name), "{name}");
    }
}

/// The wording rule of every text of the change.
#[test]
fn no_file_says_what_a_proposal_must_not_say() {
    for name in fixture_names() {
        let text = fixture_text(&name).to_lowercase();
        for word in [
            "redundan",
            "alternative path",
            "fallback",
            "proves",
            "proof",
        ] {
            assert!(!text.contains(word), "{name}: {word}");
        }
        let bare = text
            .replace("potential spof", "")
            .replace("potential-spof", "");
        assert!(
            !bare.replace("potentialspoffloor", "").contains("spof"),
            "{name}"
        );
    }
}
