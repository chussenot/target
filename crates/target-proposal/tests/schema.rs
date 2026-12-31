//! "Published JSON Schema equals the contract" of `experiment-proposal-contract`: the committed
//! file is the one the types give, and a JSON Schema validator reading it refuses what
//! validation refuses for its shape, its types, its ranges or an unknown field. The schema of a
//! result, which the OpenAPI document of the service holds, is judged the same way.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use target_proposal::{ExperimentResult, Proposal, result_schema_json, schema_json};

mod common;

use common::{
    Rng, complete_value, every_shape, fixture_names, fixture_text, paths_of, read_fixture, with,
};

const UPDATE: &str = "TARGET_UPDATE_SCHEMA";

fn committed_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../schemas/resilience-experiment-proposal.schema.json")
}

/// A validator of the committed file, not of the generated schema.
fn validator() -> jsonschema::Validator {
    let text = fs::read_to_string(committed_path()).expect("the committed schema");
    let schema: Value = serde_json::from_str(&text).expect("JSON");
    jsonschema::meta::validate(&schema).expect("a schema of its draft");
    jsonschema::draft202012::new(&schema).expect("a JSON Schema")
}

/// Whether the reader and the rules of the contract take a document.
fn valid(document: &Value) -> bool {
    Proposal::from_json(&document.to_string()).is_ok_and(|proposal| proposal.validate().is_ok())
}

/// A fixture as a reader of the file sees it.
fn fixture_value(name: &str) -> Value {
    serde_saphyr::from_str(&fixture_text(name)).expect("YAML")
}

#[test]
fn committed_file_is_current() {
    let generated = schema_json().expect("a schema");
    let path = committed_path();
    // Never on its own: only when asked, by `mise run schema`.
    if std::env::var_os(UPDATE).is_some_and(|value| value == "1") {
        fs::create_dir_all(path.parent().expect("a directory")).expect("the directory");
        fs::write(&path, &generated).expect("the committed schema is written");
        return;
    }
    let committed = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "the committed schema cannot be read at {} ({error}); write it with \
             `mise run schema`, then commit it",
            path.display()
        )
    });
    let difference = generated
        .lines()
        .zip(committed.lines())
        .position(|(new, old)| new != old);
    assert!(
        generated == committed,
        "the JSON Schema the contract gives is not the committed one, {}.\nIf the change of the \
         contract is meant, regenerate the file with `mise run schema`, read the diff, and commit \
         it.\nFirst different line: {}",
        path.display(),
        difference.map_or("the end".to_owned(), |line| (line + 1).to_string())
    );
}

#[test]
fn the_same_schema_is_generated_twice() {
    assert_eq!(
        schema_json().expect("a schema"),
        schema_json().expect("a schema")
    );
}

#[test]
fn schema_refuses_what_validation_refuses() {
    let schema = validator();
    for name in [
        "invalid/unknown-field",
        "invalid/status-field",
        "invalid/float-duration",
        "invalid/share-100",
        "invalid/probe-header",
    ] {
        assert!(!schema.is_valid(&fixture_value(name)), "{name}");
    }
    for name in ["complete", "draft-as-generated"] {
        assert!(schema.is_valid(&fixture_value(name)), "{name}");
    }
}

/// Every file of the set, on both sides. The five the schema takes are refused for a rule that
/// holds two parts of the document together, which a JSON Schema cannot say.
#[test]
fn both_sides_refuse_the_same_files() {
    let schema = validator();
    let mut validation_only = Vec::new();
    for name in fixture_names() {
        let refused = read_fixture(&name).map_or(true, |proposal| proposal.validate().is_err());
        match (refused, schema.is_valid(&fixture_value(&name))) {
            (true, true) => validation_only.push(name),
            (false, false) => panic!("the schema refuses {name}, which is valid"),
            _ => {}
        }
    }
    assert_eq!(
        validation_only,
        [
            "invalid/declared-not-following",
            "invalid/entry-without-field",
            "invalid/value-under-inferred",
            "invalid/value-without-entry",
            "invalid/wrong-id",
        ]
    );
}

/// Every field of the contract, changed in every way the reader refuses.
#[test]
fn a_shape_the_reader_refuses_is_refused_at_any_depth() {
    let schema = validator();
    for document in every_shape() {
        assert!(schema.is_valid(&document), "{document}");
        for (path, pointer) in paths_of(&document) {
            let value = document.pointer(&pointer).expect("the path exists");
            let mut changes = vec![Value::Null, json!(0.5), json!(9_007_199_254_740_992_u64)];
            changes.push(if value.is_array() {
                json!({})
            } else {
                json!([])
            });
            if !value.is_string() {
                changes.push(json!("text"));
            }
            if value.is_number() {
                changes.push(json!(-1));
            }
            if value.is_object() {
                let mut wider = value.clone();
                wider["surprise"] = json!("x");
                changes.push(wider);
            }
            for change in changes {
                let mut changed = document.clone();
                *changed.pointer_mut(&pointer).expect("the path exists") = change;
                assert!(Proposal::from_json(&changed.to_string()).is_err(), "{path}");
                assert!(!schema.is_valid(&changed), "{path}: {changed}");
            }
        }
    }
}

#[test]
fn a_field_left_out_is_refused_by_both_or_by_neither() {
    let schema = validator();
    for document in every_shape() {
        for (path, pointer) in paths_of(&document) {
            let Some((parent, key)) = pointer.rsplit_once('/') else {
                continue;
            };
            let mut changed = document.clone();
            let Some(fields) = changed.pointer_mut(parent).and_then(Value::as_object_mut) else {
                continue;
            };
            fields.remove(key);
            assert_eq!(
                Proposal::from_json(&changed.to_string()).is_ok(),
                schema.is_valid(&changed),
                "{path}"
            );
        }
    }
}

#[test]
fn the_ranges_are_those_of_validation() {
    let schema = validator();
    for (pointer, edges) in [
        ("/fault/durationSeconds", &[10, 600][..]),
        ("/validation/probes/0/expectedStatus", &[100, 599]),
        ("/validation/probes/0/timeoutSeconds", &[1, 65_535]),
        ("/validation/probes/0/intervalSeconds", &[1, 65_535]),
        ("/validation/probes/0/attempts", &[1, 255]),
        ("/validation/recovery/withinSeconds", &[1, 65_535]),
        ("/origin/evidence/floor", &[0, 9_007_199_254_740_991]),
        ("/origin/analysis/thresholds/topPercent", &[0, 255]),
    ] {
        for (edge, outside) in [(edges[0], edges[0] - 1), (edges[1], edges[1] + 1_i64)] {
            for (number, taken) in [(edge, true), (outside, false)] {
                let document = with(pointer, json!(number));
                assert_eq!(valid(&document), taken, "{pointer} {number}");
                assert_eq!(schema.is_valid(&document), taken, "{pointer} {number}");
            }
        }
    }
    for percent in [0, 1, 99, 100, 256] {
        let document = with(
            "/fault/scope",
            json!({"kind": "percent", "percent": percent}),
        );
        assert_eq!(valid(&document), schema.is_valid(&document), "{percent}");
    }
    // The interval has the duration for upper bound: the schema can only give the longest one.
    for (interval, taken, schema_takes) in [(9, false, false), (10, true, true), (31, false, true)]
    {
        let document = with("/fault/intervalSeconds", json!(interval));
        assert_eq!(valid(&document), taken, "{interval}");
        assert_eq!(schema.is_valid(&document), schema_takes, "{interval}");
    }
    // As many probes as the contract takes, and one more: only the shape is of interest here.
    for (count, taken) in [(20, true), (21, false)] {
        let probe = complete_value()["validation"]["probes"][0].clone();
        let document = with("/validation/probes", json!(vec![probe; count]));
        assert_eq!(schema.is_valid(&document), taken, "{count} probes");
    }
    for field in ["supportedBy", "contradictedBy"] {
        let document = with(&format!("/hypothesis/{field}"), json!([]));
        assert!(!valid(&document) && !schema.is_valid(&document), "{field}");
    }
}

/// The pattern of the schema and the code of validation judge a URL alike, on random texts made
/// of the parts that matter.
#[test]
fn the_pattern_of_a_url_is_the_rule_of_validation() {
    const PARTS: [&str; 18] = [
        "http", "https", "HTTP", "ftp", "://", ":", "/", "//", "?", "#", "@", "{{", "{", "host",
        "[::1]", "a b", "é", "\n",
    ];
    let schema = validator();
    let mut rng = Rng(7);
    let mut taken = 0;
    for round in 0..1_000 {
        let mut url = if round % 2 == 0 {
            "http://".to_owned()
        } else {
            String::new()
        };
        for _ in 0..rng.below(6) {
            url.push_str(PARTS[rng.below(PARTS.len())]);
        }
        let document = with("/validation/probes/0/url", json!(url));
        assert_eq!(valid(&document), schema.is_valid(&document), "{url:?}");
        taken += usize::from(valid(&document));
    }
    assert!(taken > 25, "{taken}");
}

/// What the reader refuses and no JSON Schema can: the reference says so.
#[test]
fn what_the_schema_does_not_refuse() {
    let schema = validator();
    // 30.0 is an integer for JSON Schema, and a float for the contract.
    let mut document = complete_value();
    document["fault"]["durationSeconds"] = json!(30.0);
    assert!(!valid(&document) && schema.is_valid(&document));
    // Two probes with one name.
    let mut document = complete_value();
    let probe = document["validation"]["probes"][0].clone();
    document["validation"]["probes"] = json!([probe, probe]);
    assert!(!valid(&document) && schema.is_valid(&document));
}

/// Every golden result is one, and what reading a result refuses for its shape is not.
#[test]
fn the_schema_of_a_result_is_what_a_reader_takes() {
    let schema: Value =
        serde_json::from_str(&result_schema_json().expect("a schema")).expect("JSON");
    jsonschema::meta::validate(&schema).expect("a schema of its draft");
    let schema = jsonschema::draft202012::new(&schema).expect("a JSON Schema");

    let runs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/litmus/results");
    let mut golden = Vec::new();
    for run in fs::read_dir(runs).expect("the golden results") {
        for file in fs::read_dir(run.expect("an entry").path()).expect("a directory") {
            let text = fs::read_to_string(file.expect("an entry").path()).expect("a file");
            golden.push(serde_saphyr::from_str::<Value>(&text).expect("YAML"));
        }
    }
    assert!(golden.len() >= 10, "the golden results are found");
    for result in &golden {
        assert!(schema.is_valid(result), "{result}");
    }

    let reads = |value: &Value| ExperimentResult::from_yaml(&value.to_string()).is_ok();
    let result = golden
        .iter()
        .find(|result| result["workloads"].is_array())
        .expect("a result that names a workload");
    let many = json!(vec![json!({"kind": "a", "name": "b"}); 21]);
    assert!(reads(result));
    let digest = result["proposalDigest"].as_str().expect("a digest");
    for (pointer, wrong) in [
        ("/kind", json!("Pod")),
        ("/reading", json!("proven")),
        ("/proposalId", Value::Null),
        ("/proposalDigest", json!(digest.to_uppercase())),
        ("/proposalDigest", json!(&digest[1..])),
        ("/original/sha256", json!(format!("{digest}\n"))),
        ("/counters", json!({"passedRuns": -1})),
        ("/time", json!({"kind": "yesterday"})),
        ("/probes", json!([{"name": "x"}])),
        ("/chaosResult/surprise", json!("x")),
        ("/surprise", json!("x")),
        ("/workloads", many),
        ("/workloads", json!([{"kind": "a b", "name": "b"}])),
        ("/workloads", json!([{"kind": "a".repeat(64), "name": "b"}])),
        ("/workloads", json!([{"kind": "a", "name": "b.-c"}])),
        (
            "/workloads",
            json!([{"kind": "a", "name": "b".repeat(254)}]),
        ),
        ("/workloads", json!([{"kind": "a", "name": "b\n"}])),
    ] {
        let mut changed = result.clone();
        let (parent, member) = pointer.rsplit_once('/').expect("a path");
        changed.pointer_mut(parent).expect("the parent")[member] = wrong;
        assert!(!schema.is_valid(&changed), "the schema takes {pointer}");
        assert!(!reads(&changed), "the reader takes {pointer}");
    }
}
