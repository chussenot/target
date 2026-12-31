//! What the export refuses, by reason id: the scenarios of "Typed export refusals that write
//! nothing" and "Two environment allow-lists" of the spec `litmus-export`. That a refusal
//! writes nothing is a property of the command, and of this crate having no IO.

use target_litmus::{ExportConfiguration, Exportable, Refusal};
use target_proposal::{MAX_DOCUMENT_BYTES, Proposal, Source};

mod common;

use common::{allowing, fixture, read_fixture};

fn export(name: &str, configuration: &ExportConfiguration) -> Result<Exportable, Refusal> {
    Exportable::from_document(read_fixture(name), configuration)
}

/// The fixture is refused with this id, for an exporter who allows `kind-test`, and the reason
/// holds these texts.
fn assert_refused(name: &str, id: &str, texts: &[&str]) {
    let refusal = export(name, &allowing(&["kind-test"])).expect_err(name);
    assert_words(name, &refusal, id, texts);
}

fn assert_words(name: &str, refusal: &Refusal, id: &str, texts: &[&str]) {
    let words = refusal.to_string();
    assert_eq!(refusal.id(), id, "{name}: {words}");
    for text in texts {
        assert!(words.contains(text), "{name}: {words}");
    }
    assert!(
        !words.contains("://") && !words.contains("not-a-real-token"),
        "{words}"
    );
}

#[test]
fn incomplete_proposal() {
    assert_refused(
        "draft-as-generated",
        "incomplete",
        &[
            "`workload.environment`",
            "`workload.kind`",
            "`workload.serviceAccount`",
            "`validation.probes[0].url`",
        ],
    );
}

#[test]
fn one_inferred_field() {
    assert_refused("one-inferred", "incomplete", &["`workload.selector`"]);

    let mut proposal = fixture("one-inferred");
    proposal.workload.selector = Some("app=hub-name".to_owned());
    for entry in &mut proposal.resolution {
        if entry.field == "workload.selector" {
            entry.source = Source::Supplied;
        }
    }
    let exportable = Exportable::from_document(Ok(proposal), &allowing(&["kind-test"]))
        .expect("the selector is supplied");
    assert!(
        exportable
            .chaos_engine()
            .expect("an engine")
            .contains("applabel: \"app=hub-name\"\n")
    );
}

#[test]
fn environment_off_the_list_of_the_proposal() {
    let configuration = allowing(&["kind-test", "prd-eu"]);
    let refusal = export("environment-unlisted", &configuration).expect_err("its own list");
    assert_words(
        "environment-unlisted",
        &refusal,
        "incomplete",
        &["`safety.allowedEnvironments`"],
    );
}

#[test]
fn unsupported_fault() {
    assert_refused(
        "fault-unknown",
        "unsupported-fault",
        &["`network-latency`", "`pod-delete` only"],
    );
}

#[test]
fn unsupported_parameter() {
    for name in ["selector-multi", "kind-statefulset"] {
        assert_refused(name, "unsupported-parameter", &["the export takes"]);
    }
}

/// The namespace is written in the commands of the README: only a name of a namespace gets there.
#[test]
fn namespace_that_is_no_name() {
    let export_to = |namespace: &str| {
        let mut proposal = fixture("complete");
        proposal.workload.namespace = Some(namespace.to_owned());
        for entry in &mut proposal.resolution {
            if entry.field == "workload.namespace" {
                entry.source = Source::Supplied;
                entry.rule = None;
                entry.evidence = None;
            }
        }
        Exportable::from_document(Ok(proposal), &allowing(&["kind-test"]))
    };
    let longest = "a".repeat(63);
    for namespace in ["shop", "s", "0-shop-1", longest.as_str()] {
        export_to(namespace).expect(namespace);
    }
    let too_long = "a".repeat(64);
    for namespace in [
        "",
        " ",
        "-n",
        "-shop",
        "shop-",
        "Shop",
        "shop.web",
        "shop web",
        "shop; true",
        "$(id)",
        "shop\n```\n",
        "é",
        too_long.as_str(),
    ] {
        let refusal = export_to(namespace).expect_err(namespace);
        assert_words(
            namespace,
            &refusal,
            "unsupported-parameter",
            &["`workload.namespace`"],
        );
        assert!(!refusal.to_string().contains('\n'));
    }
}

/// The engine names the account: only a name Kubernetes takes gets there.
#[test]
fn service_account_that_is_no_name() {
    let export_as = |account: &str| {
        let mut proposal = fixture("complete");
        proposal.workload.service_account = Some(account.to_owned());
        Exportable::from_document(Ok(proposal), &allowing(&["kind-test"]))
    };
    let longest = format!("{0}.{0}.{0}.{1}", "a".repeat(63), "a".repeat(61));
    for account in ["litmus-runner", "s", "0.runner", longest.as_str()] {
        export_as(account).expect(account);
    }
    let too_long = format!("{longest}a");
    for account in [
        "",
        " ",
        "-n",
        "runner-",
        "Runner",
        "litmus_runner",
        ".runner",
        "runner.",
        "a..b",
        "a.-b",
        "litmus runner",
        "runner\n",
        "é",
        too_long.as_str(),
    ] {
        let refusal = export_as(account).expect_err(account);
        assert_words(
            account,
            &refusal,
            "unsupported-parameter",
            &["`workload.serviceAccount`"],
        );
        assert!(!refusal.to_string().contains('\n'));
    }
}

/// A selector the API server would refuse is not given to Litmus, whatever its form.
#[test]
fn selector_that_is_no_label() {
    let export_with = |selector: &str| {
        let mut proposal = fixture("complete");
        proposal.workload.selector = Some(selector.to_owned());
        for entry in &mut proposal.resolution {
            if entry.field == "workload.selector" {
                entry.source = Source::Supplied;
                entry.rule = None;
                entry.evidence = None;
            }
        }
        Exportable::from_document(Ok(proposal), &allowing(&["kind-test"]))
    };
    let prefix = format!("{0}.{0}.{0}.{1}", "a".repeat(63), "a".repeat(61));
    let name = "a".repeat(63);
    let longest = format!("{prefix}/{name}={name}");
    for selector in ["app=hub", "example.com/App_1.x=Hub_1.x", longest.as_str()] {
        export_with(selector).expect(selector);
    }
    for selector in [
        "-app=a".to_owned(),
        "app=a-".to_owned(),
        "app=_a".to_owned(),
        "a/b/c=d".to_owned(),
        "/app=a".to_owned(),
        "Example.com/app=a".to_owned(),
        "app/=a".to_owned(),
        format!("{name}a=a"),
        format!("app={name}a"),
        format!("{prefix}a/app=a"),
    ] {
        let refusal = export_with(&selector).expect_err(&selector);
        assert_words(
            &selector,
            &refusal,
            "unsupported-parameter",
            &["`workload.selector`"],
        );
    }
}

#[test]
fn version_mismatch() {
    assert_refused(
        "litmus-other-version",
        "litmus-version-mismatch",
        &["3.32.0", "3.33.0"],
    );
}

#[test]
fn invalid_file() {
    assert_refused(
        "invalid/unknown-field",
        "invalid",
        &["is not a field the contract defines here"],
    );
    // Refused by the shape of the document, by its rules, and by what a refusal must not print.
    for name in [
        "invalid/probe-post",
        "invalid/probe-header",
        "invalid/probe-userinfo",
        "invalid/probe-template",
        "invalid/share-100",
        "invalid/wrong-id",
    ] {
        assert_refused(name, "invalid", &[]);
    }
}

#[test]
fn a_file_that_is_not_a_document_is_invalid() {
    for text in ["a: [", "", &" ".repeat(MAX_DOCUMENT_BYTES + 1)] {
        let refusal = Exportable::from_document(Proposal::from_yaml(text), &allowing(&[]))
            .expect_err("no proposal");
        assert_eq!(refusal.id(), "invalid", "{refusal}");
    }
}

/// Every one of the 3^6 - 1 ways to leave facts of `complete` to a person: each fact kept,
/// `inferred` or `missing`.
#[test]
fn every_incomplete_proposal_refuses() {
    let complete = fixture("complete");
    let facts = complete.resolution.len();
    assert_eq!(facts, 6);
    for combination in 1..3_u32.pow(6) {
        let mut proposal = complete.clone();
        let mut left = Vec::new();
        let mut digits = combination;
        for entry in &mut proposal.resolution {
            let source = match digits % 3 {
                0 => None,
                1 => Some(Source::Inferred),
                _ => Some(Source::Missing),
            };
            digits /= 3;
            if let Some(source) = source {
                entry.source = source;
                entry.rule = None;
                entry.evidence = None;
                left.push(entry.field.clone());
            }
        }
        for field in &left {
            let workload = &mut proposal.workload;
            match field.as_str() {
                "workload.environment" => workload.environment = None,
                "workload.namespace" => workload.namespace = None,
                "workload.kind" => workload.kind = None,
                "workload.selector" => workload.selector = None,
                "workload.serviceAccount" => workload.service_account = None,
                "validation.probes[0].url" => proposal.validation.probes[0].url = None,
                other => panic!("an unknown fact: {other}"),
            }
        }
        let refusal = Exportable::from_document(Ok(proposal), &allowing(&["kind-test"]))
            .expect_err("incomplete");
        let Refusal::Incomplete(reasons) = &refusal else {
            panic!("{left:?}: {refusal}");
        };
        assert_eq!(refusal.id(), "incomplete");
        let mut named: Vec<&str> = reasons.iter().map(|reason| reason.field.as_str()).collect();
        named.sort_unstable();
        left.sort_unstable();
        assert_eq!(named, left);
    }
}

#[test]
fn default_list_is_empty() {
    let refusal = export("complete", &ExportConfiguration::default()).expect_err("no list");
    assert_words(
        "complete",
        &refusal,
        "environment-not-allowed",
        &["`kind-test`", "is empty"],
    );
}

#[test]
fn environment_off_the_list() {
    // The name is compared as text, exactly.
    for other in ["staging", "Kind-test", "kind-test ", "kind", "*", ""] {
        let refusal = export("complete", &allowing(&[other])).expect_err(other);
        assert_words(
            "complete",
            &refusal,
            "environment-not-allowed",
            &["`kind-test`"],
        );
        assert!(!refusal.to_string().contains("is empty"));
        // The list belongs to whoever exports: a refusal does not print it.
        assert!(!refusal.to_string().contains("staging"));
    }
}

#[test]
fn environment_on_the_list() {
    for list in [&["kind-test"][..], &["another", "kind-test"]] {
        export("complete", &allowing(list)).expect("allowed");
    }
}

#[test]
fn a_long_value_of_the_document_is_cut_and_on_one_line() {
    let mut proposal = fixture("complete");
    proposal.execution_requirements.litmus_version = format!("3\n{}", "9".repeat(500));
    let refusal = Exportable::from_document(Ok(proposal), &allowing(&["kind-test"]))
        .expect_err("another version");
    let words = refusal.to_string();
    assert_eq!(refusal.id(), "litmus-version-mismatch");
    assert!(
        words.len() < 200 && !words.contains('\n') && words.contains('…'),
        "{words}"
    );
}
