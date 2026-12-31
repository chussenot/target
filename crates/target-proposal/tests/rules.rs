//! The scenarios of `experiment-proposal-contract` on what a proposal asks for: "Hypothesis
//! section", "Pod deletion fault parameters", "Probe rules" and "Safety and execution
//! requirements are declarations", the refusal of an id that does not follow from the origin,
//! and the verdict of every file of the set `proposals`.

use serde_json::{Value, json};
use target_proposal::{
    Completeness, FaultKind, FaultScope, HypothesisKind, LitmusMode, NotComplete, ProbeMethod,
    Problem, Proposal, ReadError, Reason,
};

mod common;

use common::{complete, complete_value, fixture, fixture_names, fixture_text, read_fixture, with};

/// Every reason a document is refused for, its shape or its rules.
fn reasons(read: Result<Proposal, ReadError>) -> Vec<Reason> {
    match read {
        Ok(proposal) => proposal.validate().err().unwrap_or_default(),
        Err(ReadError::Invalid(reasons)) => reasons,
        Err(error) => panic!("the document cannot be read: {error}"),
    }
}

fn only(mut reasons: Vec<Reason>) -> Reason {
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    reasons.remove(0)
}

fn reason_of(name: &str) -> Reason {
    only(reasons(read_fixture(name)))
}

fn reasons_with(pointer: &str, value: Value) -> Vec<Reason> {
    reasons(Proposal::from_json(&with(pointer, value).to_string()))
}

fn with_url(url: &str) -> Vec<Reason> {
    reasons_with("/validation/probes/0/url", json!(url))
}

// ---------------------------------------------------------------------------------------
// The set `proposals`
// ---------------------------------------------------------------------------------------

#[test]
fn every_file_is_valid_or_invalid_as_its_name_states() {
    for name in fixture_names() {
        let found = reasons(read_fixture(&name));
        if name.starts_with("invalid/") || name == "fault-unknown" {
            // One file, one rule.
            only(found);
        } else {
            assert_eq!(found, [], "{name}");
        }
    }
}

#[test]
fn every_valid_file_is_complete_or_not_as_its_name_states() {
    let mut incomplete = Vec::new();
    for name in fixture_names() {
        match read_fixture(&name).map(|proposal| proposal.validate()) {
            Ok(Ok(Completeness::Incomplete(_))) => incomplete.push(name),
            Ok(Ok(Completeness::Complete) | Err(_)) | Err(_) => {}
        }
    }
    assert_eq!(
        incomplete,
        ["draft-as-generated", "environment-unlisted", "one-inferred"]
    );
}

#[test]
fn same_proposal_in_two_files() {
    let (yaml, json) = (complete(), fixture("complete-json"));
    assert_eq!(yaml.validate(), json.validate());
    assert_eq!(yaml.id, json.id);
    assert_eq!(yaml.digest(), json.digest());
}

// ---------------------------------------------------------------------------------------
// Deterministic proposal id
// ---------------------------------------------------------------------------------------

#[test]
fn id_that_does_not_follow_from_the_origin() {
    let reason = reason_of("invalid/wrong-id");
    assert_eq!(reason.field, "id");
    assert!(
        reason
            .to_string()
            .contains("must be `tgt-hub-selector-97126965a5`"),
        "{reason}"
    );
    // Another label asks another question: the id of the file is no longer the right one.
    let reason = only(reasons_with("/origin/labelId", json!("fan-in-hub")));
    assert_eq!(reason.field, "id");
}

// ---------------------------------------------------------------------------------------
// Hypothesis section
// ---------------------------------------------------------------------------------------

#[test]
fn kind_of_the_complete_fixture() {
    let hypothesis = complete().hypothesis;
    assert_eq!(hypothesis.kind, HypothesisKind::ReplicaTolerance);
    assert_eq!(
        complete_value()["hypothesis"]["kind"],
        json!("replica-tolerance")
    );
    assert!(!hypothesis.supported_by.is_empty());
    assert!(!hypothesis.contradicted_by.is_empty());
}

#[test]
fn dependent_tolerance_is_not_a_kind() {
    let reason = only(reasons_with(
        "/hypothesis/kind",
        json!("dependent-tolerance"),
    ));
    assert_eq!(reason.field, "hypothesis.kind");
}

#[test]
fn a_hypothesis_without_an_observation() {
    for field in ["supportedBy", "contradictedBy"] {
        let reason = only(reasons_with(&format!("/hypothesis/{field}"), json!([])));
        assert_eq!(
            reason.to_string(),
            format!("`hypothesis.{field}` holds no observation")
        );
    }
}

// ---------------------------------------------------------------------------------------
// Pod deletion fault parameters
// ---------------------------------------------------------------------------------------

#[test]
fn parameters_of_the_complete_fixture() {
    let fault = complete().fault;
    assert_eq!(fault.kind, FaultKind::PodDelete);
    assert_eq!(fault.scope, FaultScope::OnePod {});
    assert_eq!((fault.duration_seconds, fault.interval_seconds), (30, 10));
    let document = complete_value();
    let keys: Vec<&String> = document["fault"]
        .as_object()
        .expect("a mapping")
        .keys()
        .collect();
    assert_eq!(
        keys,
        ["durationSeconds", "intervalSeconds", "kind", "scope"]
    );
}

#[test]
fn forced_termination_cannot_be_asked_for() {
    let reason = only(reasons_with("/fault/termination", json!("forced")));
    assert_eq!(reason.field, "fault.termination");
    assert!(
        reason
            .to_string()
            .contains("is not a field the contract defines"),
        "{reason}"
    );
}

#[test]
fn every_pod() {
    let reason = reason_of("invalid/share-100");
    assert_eq!(reason.field, "fault.scope.percent");
    assert!(
        reason.to_string().contains("must stay below all pods"),
        "{reason}"
    );
    for (percent, refused) in [(0, true), (1, false), (99, false), (101, true)] {
        let scope = json!({"kind": "percent", "percent": percent});
        assert_eq!(
            !reasons_with("/fault/scope", scope).is_empty(),
            refused,
            "{percent}"
        );
    }
}

#[test]
fn more_rounds_than_the_bound_allows() {
    for (name, field, bound) in [
        (
            "invalid/duration-over-bound",
            "fault.durationSeconds",
            "600",
        ),
        (
            "invalid/interval-under-bound",
            "fault.intervalSeconds",
            "10",
        ),
    ] {
        let reason = reason_of(name);
        assert_eq!(reason.field, field);
        let text = reason.to_string();
        for part in [bound, "safety bound", "at most 60 rounds"] {
            assert!(text.contains(part), "{text}");
        }
    }
}

#[test]
fn the_edges_of_the_duration_and_the_interval() {
    const DURATION: &str = "fault.durationSeconds";
    const INTERVAL: &str = "fault.intervalSeconds";
    for (duration, interval, refused) in [
        (10, 10, &[][..]),
        (600, 10, &[]),
        (600, 600, &[]),
        (30, 30, &[]),
        (9, 10, &[DURATION]),
        (601, 10, &[DURATION]),
        (30, 9, &[INTERVAL]),
        (30, 31, &[INTERVAL]),
        (601, 601, &[DURATION, INTERVAL]),
        (0, 0, &[DURATION, INTERVAL]),
    ] {
        let mut document = complete_value();
        document["fault"]["durationSeconds"] = json!(duration);
        document["fault"]["intervalSeconds"] = json!(interval);
        let found: Vec<String> = reasons(Proposal::from_json(&document.to_string()))
            .into_iter()
            .map(|reason| reason.field)
            .collect();
        assert_eq!(found, refused, "{duration} {interval}");
    }
}

#[test]
fn another_fault() {
    let reason = reason_of("fault-unknown");
    assert_eq!(
        reason.to_string(),
        "`fault.kind` is `network-latency`, which is not supported: expected `pod-delete`"
    );
    // Whatever its parameters, and wherever they stand in the file.
    for fault in [
        json!({"kind": "network-latency", "latencyMillis": 200}),
        json!({"durationSeconds": "30s", "jitter": 0, "kind": "network-latency"}),
        json!({"durationSeconds": 30, "kind": "network-latency"}),
    ] {
        assert_eq!(only(reasons_with("/fault", fault)), reason);
    }
}

/// However many parameters it has: the list they filled is not full once they are left out.
#[test]
fn another_fault_with_a_hundred_parameters() {
    for count in [99, 100, 101, 5_000] {
        let mut fault = json!({"kind": "network-latency"});
        for index in 0..count {
            fault[format!("latency{index:04}")] = json!(1);
        }
        let reason = only(reasons_with("/fault", fault));
        assert_eq!(reason, reason_of("fault-unknown"), "{count}");
    }
}

// ---------------------------------------------------------------------------------------
// Probe rules
// ---------------------------------------------------------------------------------------

#[test]
fn probe_of_the_complete_fixture() {
    let proposal = complete();
    let [probe] = proposal.validation.probes.as_slice() else {
        panic!("one probe");
    };
    assert_eq!(probe.observes, "component:default/hub-selector");
    assert_eq!(probe.method, ProbeMethod::Get);
    assert_eq!(
        probe.url.as_deref(),
        Some("http://hub-selector.shop.svc.cluster.local:8080/health")
    );
    assert_eq!(probe.expected_status, 200);
    assert_eq!(proposal.validation.recovery.within_seconds, 180);
}

#[test]
fn user_information_in_the_url() {
    let reason = reason_of("invalid/probe-userinfo");
    assert_eq!(reason.field, "validation.probes[0].url");
    assert_eq!(reason.problem, Problem::UserInformation);
    assert!(!format!("{reason} {reason:?}").contains("secret"));
    for (url, refused) in [
        ("https://token@host/", true),
        ("HTTP://a:b@host", true),
        ("http://@host/", true),
        ("http://a:b@c@host/", true),
        ("http://a:b\\@host/", true),
        ("http://host/users/@me", false),
        ("http://[::1]:8080/health", false),
    ] {
        let found = with_url(url);
        assert_eq!(!found.is_empty(), refused, "{url}: {found:?}");
        assert!(
            found
                .iter()
                .all(|reason| reason.problem == Problem::UserInformation),
            "{url}: {found:?}"
        );
    }
}

#[test]
fn query_in_the_url() {
    let reason = reason_of("invalid/probe-query");
    assert_eq!(reason.field, "validation.probes[0].url");
    assert_eq!(reason.problem, Problem::Query);
    assert!(!format!("{reason} {reason:?}").contains("secret"));
    // An empty one is one, and what follows it is not a user name.
    for url in ["http://host/?", "http://host?a@b", "http://host/?a=b?c"] {
        assert_eq!(only(with_url(url)).problem, Problem::Query, "{url}");
    }
}

#[test]
fn fragment_in_the_url() {
    let reason = only(with_url("http://host/health#secret"));
    assert_eq!(reason.field, "validation.probes[0].url");
    assert_eq!(reason.problem, Problem::Fragment);
    assert!(!format!("{reason} {reason:?}").contains("secret"));
    // A `?` after the `#` belongs to the fragment.
    for url in ["http://host/#", "http://host#a@b", "http://host/#a?b"] {
        assert_eq!(only(with_url(url)).problem, Problem::Fragment, "{url}");
    }
    let both: Vec<Problem> = with_url("http://host/?a#b")
        .into_iter()
        .map(|reason| reason.problem)
        .collect();
    assert_eq!(both, [Problem::Query, Problem::Fragment]);
}

#[test]
fn template_in_the_url() {
    let reason = reason_of("invalid/probe-template");
    assert_eq!(reason.field, "validation.probes[0].url");
    assert!(reason.to_string().contains("`{{`"), "{reason}");
    // Anywhere in it, and one brace is not a template.
    for url in ["http://host/{{", "http://host/a/{{b}}"] {
        assert_eq!(only(with_url(url)).problem, Problem::Template);
    }
    assert_eq!(with_url("http://host/{id}"), []);
}

#[test]
fn other_method_or_scheme() {
    let method = reason_of("invalid/probe-post");
    assert_eq!(method.field, "validation.probes[0].method");
    assert!(method.to_string().contains("`POST`"), "{method}");
    let scheme = reason_of("invalid/probe-ftp");
    assert_eq!(scheme.field, "validation.probes[0].url");
    assert_eq!(
        scheme.to_string(),
        "`validation.probes[0].url` has the scheme `ftp`, which is not supported: expected \
         `http`, `https`"
    );
}

#[test]
fn a_url_without_a_scheme_or_a_host() {
    for url in [
        "hub-selector:8080/health",
        "/health",
        "",
        "http:/host",
        " http://host",
        "//host/",
    ] {
        assert_eq!(only(with_url(url)).problem, Problem::NoScheme, "{url:?}");
    }
    for url in ["http://", "https:///health", "http://:8080/"] {
        assert_eq!(only(with_url(url)).problem, Problem::NoHost, "{url:?}");
    }
}

/// A person may paste anything in the URL. Whatever is wrong with it, no part that can hold
/// a secret is in a refusal: neither in its text nor in its debug form.
#[test]
fn no_refusal_prints_what_a_url_holds() {
    for url in [
        "http://user:hunter2@host/",
        "ftp://user:hunter2@host/hunter2?token=hunter2",
        "user:hunter2@host",
        "hunter2",
        "hunter2:x@host",
        "user:hunter2@host/http://other",
        "http://{{ hunter2 }}/",
        "http:///hunter2?hunter2#hunter2",
        "ftp://host/?token=hunter2",
        "{{hunter2}}://user:hunter2@host",
    ] {
        let found = with_url(url);
        assert!(!found.is_empty(), "{url}");
        for reason in &found {
            assert_eq!(reason.field, "validation.probes[0].url");
        }
        let refusal = NotComplete::Invalid(found);
        for text in [refusal.to_string(), format!("{refusal:?}")] {
            assert!(!text.contains("hunter2"), "{url}: {text}");
        }
    }
    // Neither does a proposal that is refused for something else, or incomplete.
    let mut proposal = complete();
    proposal.validation.probes[0].url = Some("http://host/?token=hunter2".to_owned());
    proposal.id = "tgt-other".to_owned();
    proposal.resolution[5].source = target_proposal::Source::Missing;
    let refusal = proposal.clone().into_complete().expect_err("refused");
    assert!(!format!("{refusal} {refusal:?}").contains("hunter2"));
    proposal.id = proposal.expected_id();
    proposal.resolution[5].source = target_proposal::Source::Supplied;
    proposal.safety.allowed_environments.clear();
    let refusal = proposal.into_complete().expect_err("incomplete");
    assert!(!format!("{refusal} {refusal:?}").contains("hunter2"));
}

#[test]
fn header_on_a_probe_is_refused_and_not_printed() {
    assert!(fixture_text("invalid/probe-header").contains("not-a-real-token"));
    let reason = reason_of("invalid/probe-header");
    assert_eq!(reason.field, "validation.probes[0].headers");
    assert!(!format!("{reason} {reason:?}").contains("not-a-real-token"));
}

#[test]
fn two_probes_with_one_name() {
    let mut document = complete_value();
    let probe = document["validation"]["probes"][0].clone();
    document["validation"]["probes"]
        .as_array_mut()
        .expect("a list")
        .push(probe);
    document["resolution"]
        .as_array_mut()
        .expect("a list")
        .push(json!({"field": "validation.probes[1].url", "source": "supplied"}));
    let reason = only(reasons(Proposal::from_json(&document.to_string())));
    assert_eq!(
        (reason.field.as_str(), reason.problem),
        ("validation.probes[1].name", Problem::RepeatedName)
    );
    document["validation"]["probes"][1]["name"] = json!("another");
    assert_eq!(reasons(Proposal::from_json(&document.to_string())), []);
}

#[test]
fn more_probes_than_the_bound() {
    let with_probes = |count: usize| {
        let mut document = complete_value();
        let probe = document["validation"]["probes"][0].clone();
        for index in 1..count {
            let mut probe = probe.clone();
            probe["name"] = json!(format!("p{index}"));
            document["validation"]["probes"]
                .as_array_mut()
                .expect("a list")
                .push(probe);
            document["resolution"]
                .as_array_mut()
                .expect("a list")
                .push(json!({
                    "field": format!("validation.probes[{index}].url"), "source": "supplied",
                }));
        }
        reasons(Proposal::from_json(&document.to_string()))
    };
    assert_eq!(with_probes(20), []);
    let reason = only(with_probes(21));
    assert_eq!(
        reason.to_string(),
        "`validation.probes` holds more than the 20 probes a proposal may have"
    );
    assert_eq!(reason.field, "validation.probes");
}

/// A probe with no attempt or no time would pass or fail without a request.
#[test]
fn a_probe_that_cannot_observe() {
    for (pointer, field, least, most) in [
        ("expectedStatus", "expectedStatus", 100, 599),
        ("timeoutSeconds", "timeoutSeconds", 1, 65_535),
        ("intervalSeconds", "intervalSeconds", 1, 65_535),
        ("attempts", "attempts", 1, 255),
    ] {
        let pointer = format!("/validation/probes/0/{pointer}");
        assert_eq!(reasons_with(&pointer, json!(least)), []);
        assert_eq!(reasons_with(&pointer, json!(most)), []);
        for outside in [least - 1, most + 1] {
            let reason = only(reasons_with(&pointer, json!(outside)));
            assert_eq!(reason.field, format!("validation.probes[0].{field}"));
        }
    }
    let reason = only(reasons_with("/validation/recovery/withinSeconds", json!(0)));
    assert_eq!(reason.field, "validation.recovery.withinSeconds");
}

// ---------------------------------------------------------------------------------------
// Safety and execution requirements are declarations
// ---------------------------------------------------------------------------------------

/// The contract has no place for an approval, and nothing validation says speaks of one. The
/// output of `validate`, which says that TARGET records none, is task 1.9.
#[test]
fn approval_is_declared_not_recorded() {
    assert!(complete().safety.approval_required);
    for field in ["approved", "approvedBy", "approval"] {
        let reason = only(reasons_with(&format!("/safety/{field}"), json!("someone")));
        assert_eq!(reason.field, format!("safety.{field}"));
    }
    // The declaration changes no verdict.
    assert_eq!(reasons_with("/safety/approvalRequired", json!(false)), []);
    for name in fixture_names() {
        let Ok(proposal) = read_fixture(&name) else {
            continue;
        };
        if let Err(refusal) = proposal.into_complete() {
            assert!(
                !refusal.to_string().contains("approved"),
                "{name}: {refusal}"
            );
        }
    }
}

#[test]
fn requirements_of_the_complete_fixture() {
    let proposal = complete();
    assert_eq!(proposal.execution_requirements.litmus_version, "3.33.0");
    assert_eq!(
        proposal.execution_requirements.litmus_mode,
        LitmusMode::Operator
    );
    assert_eq!(proposal.safety.allowed_environments, ["kind-test"]);
}

#[test]
fn another_version_of_litmus_is_a_valid_proposal() {
    // The export refuses it, not the contract.
    let proposal = fixture("litmus-other-version");
    assert_eq!(proposal.execution_requirements.litmus_version, "3.32.0");
    assert_eq!(proposal.validate(), Ok(Completeness::Complete));
}

// ---------------------------------------------------------------------------------------
// Every reason
// ---------------------------------------------------------------------------------------

#[test]
fn every_reason_of_a_readable_document_in_the_order_of_the_contract() {
    let mut document = complete_value();
    document["id"] = json!("tgt-other");
    document["hypothesis"]["supportedBy"] = json!([]);
    document["workload"]["namespace"] = json!("shop-eu");
    document["fault"]["scope"] = json!({"kind": "percent", "percent": 100});
    document["fault"]["durationSeconds"] = json!(3600);
    document["fault"]["intervalSeconds"] = json!(1);
    document["validation"]["probes"][0]["url"] = json!("ftp://a:b@{{host}}/");
    document["validation"]["probes"][0]["attempts"] = json!(0);
    document["resolution"][0]["source"] = json!("missing");
    let found: Vec<String> = reasons(Proposal::from_json(&document.to_string()))
        .into_iter()
        .map(|reason| reason.field)
        .collect();
    assert_eq!(
        found,
        [
            "id",
            "hypothesis.supportedBy",
            "fault.scope.percent",
            "fault.durationSeconds",
            "fault.intervalSeconds",
            "validation.probes[0].url",
            "validation.probes[0].url",
            "validation.probes[0].url",
            "validation.probes[0].attempts",
            "workload.environment",
            "workload.namespace",
        ]
    );
}
