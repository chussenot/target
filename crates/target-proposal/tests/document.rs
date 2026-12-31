//! The scenarios of `experiment-proposal-contract` on the shape of the document: "Proposal
//! document sections", "YAML and JSON are one document" and "No status, time, credential or
//! float". The id and the digest are in `identity.rs`; the command that prints them is not
//! built.

use serde_json::{Value, json};
use target_proposal::canonical_json::to_canonical_json;
use target_proposal::{MAX_DOCUMENT_BYTES, Problem, Proposal, ReadError, Reason};

mod common;

use common::{
    COMPLETE, commented_and_reordered, complete, complete_value, every_shape, paths_of, with,
};

/// Why a document is not a proposal: the same reasons in JSON and in YAML.
fn reasons(document: &Value) -> Vec<Reason> {
    let json = Proposal::from_json(&document.to_string());
    let yaml = Proposal::from_yaml(&serde_saphyr::to_string(document).expect("YAML"));
    assert_eq!(json, yaml, "{document}");
    match json {
        Err(ReadError::Invalid(reasons)) => reasons,
        other => panic!("expected an invalid document, got {other:?}"),
    }
}

/// The one reason of a document with one defect: what a value that could not be read stands
/// for is never judged.
fn reason(document: &Value) -> Reason {
    let mut reasons = reasons(document);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    reasons.remove(0)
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

/// "It SHALL exit `1` for a file that is unreadable or invalid, with every reason": every
/// defect of the shape, in the order of the file, a field that is not there at the end of its
/// mapping.
#[test]
fn every_defect_of_the_shape_is_a_reason() {
    let text = COMPLETE
        .replacen("id: tgt", "status: approved\nid: tgt", 1)
        .replacen("    value: 6", "    value: six\n    surprise: 1", 1)
        .replacen(
            "    qualifier: upper bound over declared dependencies\n",
            "",
            1,
        )
        .replacen("  kind: deployment", "  kind: cronjob\n  replicas: 3", 1)
        .replacen("durationSeconds: 30", "durationSeconds: 30.5", 1)
        .replacen("    attempts: 3\n", "", 1)
        .replacen("  source: supplied\n", "  source: guessed\n", 1);
    let Err(ReadError::Invalid(reasons)) = Proposal::from_yaml(&text) else {
        panic!("invalid");
    };
    let fields: Vec<&str> = reasons.iter().map(|reason| reason.field.as_str()).collect();
    assert_eq!(
        fields,
        [
            "status",
            "origin.evidence.value",
            "origin.evidence.surprise",
            "origin.evidence.qualifier",
            "workload.kind",
            "workload.replicas",
            "fault.durationSeconds",
            "validation.probes[0].attempts",
            "resolution[0].source",
        ]
    );
}

/// A document with `count` probes that say nothing: eight reasons each for its fields that are
/// missing, and more for the rules.
fn empty_probes(count: usize) -> Value {
    with("/validation/probes", json!(vec![json!({}); count]))
}

const MORE: &str = "the document has more defects than the 100 reasons listed here: correct \
                    these, then validate it again";

/// 100 defects are 100 reasons, whether the shape or a rule finds them; one more is one entry.
#[test]
fn a_document_gives_a_hundred_reasons_at_most() {
    let unknown = |count: usize| {
        let mut document = complete_value();
        for index in 0..count {
            document[format!("extra{index:03}")] = json!(1);
        }
        document
    };
    let entries = |count: usize| {
        let mut document = complete_value();
        let list = document["resolution"].as_array_mut().expect("a list");
        for index in 0..count {
            list.push(json!({"field": format!("extra{index:03}"), "source": "missing"}));
        }
        document
    };
    let one_of_each = |count: usize| {
        let mut document = entries(count - 1);
        document["surprise"] = json!(1);
        document
    };
    // What the reader refuses, or the rules after it.
    let reasons = |document: &Value| -> Vec<Reason> {
        match Proposal::from_json(&document.to_string()) {
            Ok(proposal) => proposal.validate().expect_err("an invalid document"),
            Err(ReadError::Invalid(reasons)) => reasons,
            Err(error) => panic!("the document cannot be read: {error}"),
        }
    };
    for document in [unknown(100), entries(100), one_of_each(100)] {
        let reasons = reasons(&document);
        assert_eq!(reasons.len(), 100);
        assert!(reasons.iter().all(|reason| reason.problem != Problem::More));
    }
    for (document, whole) in [
        (unknown(101), unknown(100)),
        (unknown(5_000), unknown(100)),
        (entries(101), entries(100)),
        (one_of_each(102), one_of_each(100)),
    ] {
        let mut found = reasons(&document);
        let more = found.pop().expect("a last entry");
        assert_eq!(more.to_string(), MORE);
        assert_eq!(more.field, "");
        assert_eq!(found, reasons(&whole));
    }
}

/// Escapes are longer than what they stand for: the bound is on what is written.
#[test]
fn text_that_grows_when_it_is_escaped() {
    let mut document = complete_value();
    document["\u{300}".repeat(61)] = json!(1);
    let [reason] = reasons(&document).try_into().expect("one");
    assert!(reason.field.len() <= 256 + '…'.len_utf8(), "{reason}");
    assert_eq!(reason.field, format!("{}…", "\\u{300}".repeat(36)));
    // What needs no escape is cut by its characters alone.
    let mut document = complete_value();
    document["\u{1f600}".repeat(64)] = json!(1);
    let [reason] = reasons(&document).try_into().expect("one");
    assert_eq!(reason.field, "\u{1f600}".repeat(64));
}

/// 27 KB of defects took four seconds and gave 10 MB: the reading stops, and nothing is judged
/// beside a list that is full.
#[test]
fn the_reading_stops_when_the_list_is_full() {
    let reasons = reasons(&empty_probes(20_000));
    assert_eq!(reasons.len(), 101);
    let last = &reasons[99].field;
    assert!(last.starts_with("validation.probes[1"), "{last}");
    assert!(
        reasons.iter().map(|r| r.to_string().len()).sum::<usize>() < 20_000,
        "the reasons are short"
    );
}

/// A rule is judged when every value it reads could be read.
#[test]
fn the_rules_are_judged_beside_the_shape() {
    let fields = |document: &Value| -> Vec<String> {
        reasons(document)
            .into_iter()
            .map(|reason| reason.field)
            .collect()
    };
    let mut document = with("/workload/replicas", json!(3));
    document["id"] = json!("tgt-other");
    document["fault"]["scope"] = json!({"kind": "percent", "percent": 100});
    document["fault"]["intervalSeconds"] = json!(1);
    document["validation"]["probes"][0]["url"] = json!("http://host/?a");
    document["workload"]["environment"] = Value::Null;
    assert_eq!(
        fields(&document),
        [
            "workload.environment",
            "workload.replicas",
            "id",
            "fault.scope.percent",
            "fault.intervalSeconds",
            "validation.probes[0].url",
        ]
    );
    // The interval is held to the duration, the id to the label, a fact to its entry.
    document["fault"]["durationSeconds"] = json!("30s");
    document["origin"]["labelId"] = json!("cycle-member");
    document["resolution"][0]["source"] = json!("guessed");
    document["workload"]["selector"] = json!("app=other");
    assert_eq!(
        fields(&document),
        [
            "fault.durationSeconds",
            "origin.labelId",
            "resolution[0].source",
            "workload.environment",
            "workload.replicas",
            "fault.scope.percent",
            "validation.probes[0].url",
        ]
    );
}

#[test]
fn a_resolution_evidence_asks_for_none_of_its_fields() {
    let mut document = complete_value();
    document["resolution"][0]["evidence"] = json!({});
    assert!(Proposal::from_json(&document.to_string()).is_ok());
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
    let shuffled = commented_and_reordered();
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
            Err(ReadError::Invalid(vec![Reason {
                field: path.to_owned(),
                problem: Problem::RepeatedField,
            }]))
        );
    }
}

#[test]
fn an_empty_document_or_field_has_no_value() {
    for text in ["", "# nothing\n", "null"] {
        let error = Proposal::from_yaml(text).expect_err("refused");
        assert_eq!(
            error,
            ReadError::Invalid(vec![Reason {
                field: String::new(),
                problem: Problem::Null,
            }]),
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
        let expected = Err(ReadError::Invalid(vec![Reason {
            field: "fault.durationSeconds".to_owned(),
            problem: Problem::Number,
        }]));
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
