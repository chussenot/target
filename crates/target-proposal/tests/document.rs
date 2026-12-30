//! The scenarios of `experiment-proposal-contract` on the shape of the document: "Proposal
//! document sections", "YAML and JSON are one document" and "No status, time, credential or
//! float". What the command prints, the id and the digest are not here: they are not built.

use serde_json::{Value, json};
use target_proposal::canonical_json::to_canonical_json;
use target_proposal::{MAX_DOCUMENT_BYTES, Problem, Proposal, ReadError, Reason};

/// The proposal the design of the change calls `complete`, in the form the YAML writer gives
/// it. The fixture files of the set `proposals` are task 1.5.
const COMPLETE: &str = include_str!("documents/complete.yaml");

fn complete() -> Proposal {
    Proposal::from_yaml(COMPLETE).expect("the document is a proposal")
}

fn complete_value() -> Value {
    serde_json::to_value(complete()).expect("a proposal is JSON")
}

/// `complete` with the value at `pointer` set, or added.
fn with(pointer: &str, value: Value) -> Value {
    let mut document = complete_value();
    let (parent, key) = pointer.rsplit_once('/').expect("a pointer");
    document
        .pointer_mut(parent)
        .and_then(Value::as_object_mut)
        .expect("a mapping of the document")
        .insert(key.to_owned(), value);
    document
}

/// The documents that together hold every field and every variant of the contract.
fn every_shape() -> Vec<Value> {
    let sample = json!({"total": 1, "sample": ["component:default/a"]});
    let mut full = with("/fault/scope", json!({"kind": "percent", "percent": 50}));
    full["team"] = json!("shop");
    full["origin"]["evidence"] = json!({
        "kind": "rank", "metric": "direct fan-in", "value": 6, "floor": 5, "topPercent": 5,
        "topRank": 1, "rank": 1, "population": 20, "ids": sample,
    });
    full["resolution"][3] = json!({
        "field": "workload.selector", "source": "inferred", "rule": "backstage-kubernetes/entity-name",
        "evidence": {
            "annotation": {"key": "k", "text": "t"},
            "reasoning": ["The entity declares no selector."],
            "pathCandidates": ["/health"],
        },
        "suggestion": "backstage.io/kubernetes-id=hub-selector",
    });
    let transit = with(
        "/origin/evidence",
        json!({
            "kind": "transit", "betweenness": "0.0123", "beforeNormalization": "16.0",
            "floor": 5, "topPercent": 5, "topRank": 1, "rank": 1, "population": 20,
            "fanIn": 4, "fanOut": 4,
        }),
    );
    let sharing = with(
        "/origin/evidence",
        json!({
            "kind": "sharing", "systems": sample, "owners": sample, "ids": sample,
            "provisionEdgeId": "e1",
        }),
    );
    vec![complete_value(), full, transit, sharing]
}

/// Every path of a document, as the reader writes it, with the JSON pointer to it.
fn paths(value: &Value, path: &str, pointer: &str, out: &mut Vec<(String, String)>) {
    out.push((path.to_owned(), pointer.to_owned()));
    match value {
        Value::Object(members) => {
            for (key, member) in members {
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                paths(member, &path, &format!("{pointer}/{key}"), out);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                paths(
                    item,
                    &format!("{path}[{index}]"),
                    &format!("{pointer}/{index}"),
                    out,
                );
            }
        }
        _ => {}
    }
}

fn paths_of(document: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    paths(document, "", "", &mut out);
    out
}

/// Why a document is not a proposal: the same reason in JSON and in YAML.
fn reason(document: &Value) -> Reason {
    let json = Proposal::from_json(&document.to_string());
    let yaml = Proposal::from_yaml(&serde_saphyr::to_string(document).expect("YAML"));
    assert_eq!(json, yaml, "{document}");
    match json {
        Err(ReadError::Invalid(reason)) => reason,
        other => panic!("expected an invalid document, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// Proposal document sections
// ---------------------------------------------------------------------------------------

#[test]
fn the_complete_fixture_is_valid() {
    let proposal = complete();
    assert_eq!(proposal.id, "tgt-hub-selector-97126965a5");
    assert_eq!(proposal.workload.namespace.as_deref(), Some("shop"));
    let keys: Vec<String> = complete_value()
        .as_object()
        .expect("a mapping")
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        keys,
        [
            "apiVersion",
            "description",
            "executionRequirements",
            "fault",
            "hypothesis",
            "id",
            "kind",
            "origin",
            "owner",
            "resolution",
            "safety",
            "title",
            "validation",
            "workload",
        ]
    );
}

#[test]
fn every_shape_of_the_contract_reads_back() {
    for document in every_shape() {
        let proposal = Proposal::from_json(&document.to_string()).expect("a proposal");
        assert_eq!(serde_json::to_value(&proposal).expect("JSON"), document);
        let yaml = proposal.to_yaml().expect("YAML");
        assert_eq!(Proposal::from_yaml(&yaml).expect("a proposal"), proposal);
    }
}

#[test]
fn unknown_field() {
    let found = reason(&with("/workload/replicas", json!(3)));
    assert_eq!(found.field, "workload.replicas");
    assert_eq!(
        found.to_string(),
        "`workload.replicas` is not a field the contract defines here: expected \
         `environment`, `namespace`, `kind`, `selector`, `serviceAccount`"
    );
}

#[test]
fn unknown_field_inside_a_fault() {
    for (field, value) in [
        ("targetPods", json!("web-0")),
        ("termination", json!("forced")),
    ] {
        let found = reason(&with(&format!("/fault/{field}"), value));
        assert_eq!(found.field, format!("fault.{field}"));
        assert!(matches!(found.problem, Problem::UnknownField { .. }));
    }
    // Whatever the kind of the fault, a kind the contract lacks included.
    let mut document = with("/fault/targetPods", json!("web-0"));
    document["fault"]["kind"] = json!("network-latency");
    assert!(reason(&document).field.starts_with("fault."));
}

#[test]
fn an_unknown_field_is_refused_at_any_depth_with_its_path() {
    for document in every_shape() {
        for (path, pointer) in paths_of(&document) {
            let mut changed = document.clone();
            let Some(mapping) = changed.pointer_mut(&pointer).and_then(Value::as_object_mut) else {
                continue;
            };
            mapping.insert("surprise".to_owned(), json!("x"));
            let found = reason(&changed);
            let expected = if path.is_empty() {
                "surprise".to_owned()
            } else {
                format!("{path}.surprise")
            };
            assert_eq!(found.field, expected);
            assert!(matches!(found.problem, Problem::UnknownField { .. }));
        }
    }
}

#[test]
fn a_wrong_type_is_refused_at_any_depth_with_its_path() {
    for document in every_shape() {
        for (path, pointer) in paths_of(&document) {
            let mut changed = document.clone();
            let value = changed.pointer_mut(&pointer).expect("the path exists");
            // The value is never repeated: it can be anything somebody pasted.
            *value = if value.is_array() {
                json!({"secret": "hunter2"})
            } else {
                json!(["hunter2"])
            };
            let found = reason(&changed);
            assert_eq!(found.field, path);
            assert!(!found.to_string().contains("hunter2"), "{found}");
        }
    }
}

#[test]
fn a_mapping_written_as_the_list_of_its_values_is_refused() {
    let systems = json!([2, ["system:default/mobile", "system:default/web"]]);
    for (pointer, path, value) in [
        ("/validation/recovery", "validation.recovery", json!([180])),
        ("/fault/scope", "fault.scope", json!(["percent", 50])),
        ("/fault/scope", "fault.scope", json!(["one-pod"])),
        (
            "/origin/evidence/systems",
            "origin.evidence.systems",
            systems,
        ),
    ] {
        let found = reason(&with(pointer, value));
        assert_eq!(found.field, path);
        assert_eq!(found.problem.to_string(), "must be a mapping of fields");
    }
}

#[test]
fn another_api_version_or_kind() {
    for (field, value) in [
        ("apiVersion", "target.internal/v1"),
        ("kind", "ResilienceExperimentResult"),
    ] {
        let found = reason(&with(&format!("/{field}"), json!(value)));
        assert_eq!(found.field, field);
        assert!(found.to_string().contains(value), "{found}");
    }
}

#[test]
fn a_missing_field_is_named() {
    for (pointer, path) in [
        ("/resolution", "resolution"),
        ("/fault/durationSeconds", "fault.durationSeconds"),
        ("/fault/scope/kind", "fault.scope.kind"),
        ("/origin/evidence/kind", "origin.evidence.kind"),
        (
            "/origin/evidence/owners/total",
            "origin.evidence.owners.total",
        ),
        (
            "/validation/probes/0/observes",
            "validation.probes[0].observes",
        ),
    ] {
        let mut document = complete_value();
        let (parent, key) = pointer.rsplit_once('/').expect("a pointer");
        document
            .pointer_mut(parent)
            .and_then(Value::as_object_mut)
            .expect("a mapping")
            .remove(key);
        let found = reason(&document);
        assert_eq!(
            (found.field.as_str(), found.problem),
            (path, Problem::MissingField)
        );
    }
}

#[test]
fn a_name_of_a_closed_list_is_named_with_the_list() {
    for (pointer, path) in [
        ("/fault/kind", "fault.kind"),
        ("/fault/scope/kind", "fault.scope.kind"),
        ("/hypothesis/kind", "hypothesis.kind"),
        ("/origin/evidence/kind", "origin.evidence.kind"),
        ("/validation/probes/0/method", "validation.probes[0].method"),
        ("/resolution/0/source", "resolution[0].source"),
    ] {
        let mut document = complete_value();
        *document.pointer_mut(pointer).expect("the path exists") = json!("other\nname");
        let found = reason(&document);
        assert_eq!(found.field, path);
        assert!(found.to_string().contains(r"`other\nname`"), "{found}");
    }
    assert_eq!(
        reason(&with("/fault/kind", json!("network-latency"))).to_string(),
        "`fault.kind` is `network-latency`, which is not supported: expected `pod-delete`"
    );
}

// ---------------------------------------------------------------------------------------
// YAML and JSON are one document
// ---------------------------------------------------------------------------------------

#[test]
fn same_proposal_in_two_forms() {
    let json = serde_json::to_string_pretty(&complete_value()).expect("JSON");
    let from_json = Proposal::from_json(&json).expect("a proposal");
    assert_eq!(from_json, complete());
    // What the digest is taken on.
    assert_eq!(
        to_canonical_json(&from_json),
        to_canonical_json(&complete())
    );
    assert!(to_canonical_json(&from_json).is_ok());
}

#[test]
fn comment_and_key_order() {
    let mut sections: Vec<String> = Vec::new();
    for line in COMPLETE.lines() {
        if !line.starts_with([' ', '-']) {
            sections.push(String::new());
        }
        let section = sections
            .last_mut()
            .expect("the first line starts a section");
        section.push_str(line);
        section.push_str(" # a comment\n");
    }
    sections.reverse();
    let shuffled = sections.concat().replace("kind-test #", "'kind-test' #");
    assert_ne!(shuffled, COMPLETE);
    let shuffled = Proposal::from_yaml(&shuffled).expect("a proposal");
    assert_eq!(to_canonical_json(&shuffled), to_canonical_json(&complete()));
}

#[test]
fn several_yaml_documents_are_unreadable() {
    let error = Proposal::from_yaml(&format!("{COMPLETE}---\n{COMPLETE}")).expect_err("refused");
    let ReadError::Unreadable(reason) = error else {
        panic!("{error:?}");
    };
    assert!(
        reason.starts_with("it holds several YAML documents"),
        "{reason}"
    );
}

#[test]
fn an_alias_expansion_beyond_the_limits_is_unreadable() {
    let mut bomb = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
    for level in 1..9 {
        let below = format!("*a{}", level - 1);
        bomb.push_str(&format!(
            "a{level}: &a{level} [{}]\n",
            [below.as_str(); 10].join(", ")
        ));
    }
    let error = Proposal::from_yaml(&bomb).expect_err("refused");
    assert!(
        matches!(&error, ReadError::Unreadable(reason) if reason.contains("aliases")),
        "{error}"
    );
    // One alias is an ordinary way to write a text once.
    let aliased = COMPLETE
        .replacen("environment: kind-test", "environment: &env kind-test", 1)
        .replacen("- kind-test", "- *env", 1);
    assert_eq!(Proposal::from_yaml(&aliased), Ok(complete()));
}

#[test]
fn a_document_beyond_the_size_bound_is_not_parsed() {
    let padded = |bytes: usize| format!("{COMPLETE}#{}", "x".repeat(bytes - COMPLETE.len() - 1));
    assert_eq!(
        Proposal::from_yaml(&padded(MAX_DOCUMENT_BYTES)),
        Ok(complete())
    );
    let bytes = MAX_DOCUMENT_BYTES + 1;
    // Neither text is YAML or JSON: the size is judged first.
    let text = "\u{0}".repeat(bytes);
    assert_eq!(
        Proposal::from_yaml(&text),
        Err(ReadError::TooLarge { bytes })
    );
    assert_eq!(
        Proposal::from_json(&text),
        Err(ReadError::TooLarge { bytes })
    );
}

#[test]
fn text_that_does_not_parse_is_unreadable_and_never_quoted() {
    let yaml = Proposal::from_yaml("id: 'hunter2\ntitle: [").expect_err("refused");
    let json = Proposal::from_json("{\"id\": \"hunter2\", hunter2}").expect_err("refused");
    for error in [yaml, json] {
        assert!(matches!(error, ReadError::Unreadable(_)), "{error:?}");
        assert!(!error.to_string().contains("hunter2"), "{error}");
        assert!(error.to_string().contains("line"), "{error}");
    }
}

#[test]
fn a_repeated_key_is_refused_in_both_forms() {
    let yaml = COMPLETE.replacen("title:", "title: first\ntitle:", 1);
    assert!(matches!(
        Proposal::from_yaml(&yaml),
        Err(ReadError::Unreadable(reason)) if reason.starts_with("a key is written twice")
    ));
    let json = complete_value().to_string();
    for (once, twice, path) in [
        ("\"title\":", "\"title\":\"first\",\"title\":", "title"),
        (
            "\"floor\":",
            "\"floor\":1,\"floor\":",
            "origin.evidence.floor",
        ),
    ] {
        assert_eq!(
            Proposal::from_json(&json.replacen(once, twice, 1)),
            Err(ReadError::Invalid(Reason {
                field: path.to_owned(),
                problem: Problem::RepeatedField,
            }))
        );
    }
}

#[test]
fn an_empty_document_or_field_has_no_value() {
    for text in ["", "# nothing\n", "null"] {
        let error = Proposal::from_yaml(text).expect_err("refused");
        assert_eq!(
            error,
            ReadError::Invalid(Reason {
                field: String::new(),
                problem: Problem::Null,
            }),
            "{text:?}"
        );
    }
    for document in every_shape() {
        for (path, pointer) in paths_of(&document) {
            let mut changed = document.clone();
            *changed.pointer_mut(&pointer).expect("the path exists") = Value::Null;
            let found = reason(&changed);
            assert_eq!((found.field, found.problem), (path, Problem::Null));
        }
    }
}

// ---------------------------------------------------------------------------------------
// No status, time, credential or float
// ---------------------------------------------------------------------------------------

#[test]
fn status_field() {
    let found = reason(&with("/status", json!("approved")));
    assert_eq!(found.field, "status");
    assert!(matches!(found.problem, Problem::UnknownField { .. }));
}

#[test]
fn float_duration() {
    for text in ["30.5", "30.0", "3e1"] {
        let yaml = COMPLETE.replacen(
            "durationSeconds: 30",
            &format!("durationSeconds: {text}"),
            1,
        );
        let json = complete_value().to_string().replacen(
            "\"durationSeconds\":30",
            &format!("\"durationSeconds\":{text}"),
            1,
        );
        let expected = Err(ReadError::Invalid(Reason {
            field: "fault.durationSeconds".to_owned(),
            problem: Problem::Number,
        }));
        assert_eq!(Proposal::from_yaml(&yaml), expected, "{text}");
        assert_eq!(Proposal::from_json(&json), expected, "{text}");
    }
}

#[test]
fn header_on_a_probe() {
    let headers = json!({"Authorization": "Bearer hunter2"});
    let mut document = complete_value();
    document["validation"]["probes"][0]["headers"] = headers;
    let found = reason(&document);
    assert_eq!(found.field, "validation.probes[0].headers");
    for text in [found.to_string(), format!("{found:?}")] {
        assert!(
            !text.contains("hunter2") && !text.contains("Bearer"),
            "{text}"
        );
    }
}

#[test]
fn a_float_is_refused_at_any_depth_with_its_path() {
    for document in every_shape() {
        for (path, pointer) in paths_of(&document) {
            for number in [json!(0.5), json!(9_007_199_254_740_992_u64)] {
                let mut changed = document.clone();
                *changed.pointer_mut(&pointer).expect("the path exists") = number;
                let found = reason(&changed);
                assert_eq!(
                    (found.field, found.problem),
                    (path.clone(), Problem::Number)
                );
            }
        }
    }
}

#[test]
fn no_type_of_the_contract_holds_a_float() {
    // A float is not `Eq`, so no type with a derived `Eq` holds one, at any depth.
    const fn holds_no_float<T: Eq>() {}
    holds_no_float::<Proposal>();
    // And what the contract holds always has the canonical JSON the digest is taken on.
    for document in every_shape() {
        let proposal = Proposal::from_json(&document.to_string()).expect("a proposal");
        to_canonical_json(&proposal).expect("integers and text only");
    }
}

#[test]
fn a_number_out_of_range_is_refused() {
    for number in [json!(-1), json!(65_536)] {
        let found = reason(&with("/fault/durationSeconds", number));
        assert_eq!(
            found.to_string(),
            "`fault.durationSeconds` must be a whole number from 0 to 65535"
        );
    }
}
