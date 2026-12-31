//! The scenarios of `experiment-proposal-contract` on the facts about the world: "Resolution
//! section and the four sources", "Resolution consistency" and "Completeness is a function of
//! the document".

use serde_json::{Value, json};
use target_proposal::{
    CompleteProposal, Completeness, NotComplete, Problem, Proposal, Reason, Source, WorkloadKind,
};

mod common;

use common::{Rng, complete, complete_value, fixture, fixture_names, with};

/// The facts of `complete`, in the order of the contract, with the pointers to their values.
const FACTS: [(&str, &str); 6] = [
    ("workload.environment", "/workload/environment"),
    ("workload.namespace", "/workload/namespace"),
    ("workload.kind", "/workload/kind"),
    ("workload.selector", "/workload/selector"),
    ("workload.serviceAccount", "/workload/serviceAccount"),
    ("validation.probes[0].url", "/validation/probes/0/url"),
];

fn read(document: &Value) -> Proposal {
    Proposal::from_json(&document.to_string()).expect("the shape of a proposal")
}

fn invalid(proposal: &Proposal) -> Vec<Reason> {
    proposal.validate().expect_err("an invalid document")
}

fn only(mut reasons: Vec<Reason>) -> Reason {
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    reasons.remove(0)
}

fn incomplete(proposal: &Proposal) -> Vec<Reason> {
    match proposal.validate() {
        Ok(Completeness::Incomplete(reasons)) => reasons,
        other => panic!("expected an incomplete proposal, got {other:?}"),
    }
}

fn remove(document: &mut Value, pointer: &str) {
    let (parent, key) = pointer.rsplit_once('/').expect("a pointer");
    document
        .pointer_mut(parent)
        .and_then(Value::as_object_mut)
        .expect("a mapping")
        .remove(key);
}

/// `complete` with the entry of some facts set to another source and their value removed.
fn unresolved(sources: &[Option<Source>; 6]) -> Proposal {
    let mut document = complete_value();
    for (index, source) in sources.iter().enumerate() {
        if let Some(source) = source {
            document["resolution"][index]["source"] = json!(source);
            remove(&mut document, FACTS[index].1);
        }
    }
    read(&document)
}

// ---------------------------------------------------------------------------------------
// Resolution section and the four sources
// ---------------------------------------------------------------------------------------

#[test]
fn entries_of_the_complete_fixture() {
    let entries = complete().resolution;
    let sources: Vec<(&str, Source)> = entries
        .iter()
        .map(|entry| (entry.field.as_str(), entry.source))
        .collect();
    assert_eq!(
        sources,
        [
            ("workload.environment", Source::Supplied),
            ("workload.namespace", Source::Declared),
            ("workload.kind", Source::Supplied),
            ("workload.selector", Source::Declared),
            ("workload.serviceAccount", Source::Supplied),
            ("validation.probes[0].url", Source::Supplied),
        ]
    );
    for (index, rule, key, text) in [
        (
            1,
            "backstage-kubernetes/namespace",
            "backstage.io/kubernetes-namespace",
            "shop",
        ),
        (
            3,
            "backstage-kubernetes/label-selector",
            "backstage.io/kubernetes-label-selector",
            "app=hub-selector",
        ),
    ] {
        let entry = &entries[index];
        assert_eq!(entry.rule.as_deref(), Some(rule));
        let annotation = entry
            .evidence
            .as_ref()
            .and_then(|evidence| evidence.annotation.as_ref())
            .expect("the annotation the rule read");
        assert_eq!(
            (annotation.key.as_str(), annotation.text.as_str()),
            (key, text)
        );
    }
}

#[test]
fn a_guess_stays_out_of_the_values() {
    let proposal = fixture("one-inferred");
    assert_eq!(proposal.workload.selector, None);
    let entry = &proposal.resolution[3];
    assert_eq!(entry.field, "workload.selector");
    assert_eq!(entry.source, Source::Inferred);
    assert_eq!(
        entry.rule.as_deref(),
        Some("backstage-kubernetes/entity-name")
    );
    assert!(
        entry
            .evidence
            .as_ref()
            .is_some_and(|evidence| !evidence.reasoning.is_empty())
    );
    assert_eq!(
        entry.suggestion.as_deref(),
        Some("backstage.io/kubernetes-id=hub-name")
    );
}

#[test]
fn fault_and_timings_have_no_entry() {
    for entry in complete().resolution {
        assert!(!entry.field.starts_with("fault"), "{}", entry.field);
        assert!(
            !entry.field.starts_with("validation") || entry.field.ends_with(".url"),
            "{}",
            entry.field
        );
    }
    // And one is refused: these are defaults reviewed with the file, not facts.
    for field in [
        "fault.durationSeconds",
        "validation.probes[0].timeoutSeconds",
    ] {
        let mut proposal = complete();
        proposal.resolution[0].field = field.to_owned();
        let reasons = invalid(&proposal);
        assert!(
            reasons
                .iter()
                .any(|reason| reason.to_string().contains(field)),
            "{reasons:?}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Resolution consistency
// ---------------------------------------------------------------------------------------

#[test]
fn value_under_an_inferred_entry() {
    let reason = only(invalid(&fixture("invalid/value-under-inferred")));
    assert_eq!(reason.field, "workload.selector");
    assert_eq!(reason.problem, Problem::ValueUnder(Source::Inferred));
    assert!(reason.to_string().contains("`inferred`"), "{reason}");
    // The same under `missing`, for every fact.
    for (index, (field, _)) in FACTS.iter().enumerate() {
        let mut proposal = complete();
        proposal.resolution[index].source = Source::Missing;
        let reason = only(invalid(&proposal));
        assert_eq!(reason.field, *field);
        assert!(reason.to_string().contains("`missing`"), "{reason}");
    }
}

#[test]
fn value_without_an_entry() {
    let reason = only(invalid(&fixture("invalid/value-without-entry")));
    assert_eq!(
        (reason.field.as_str(), reason.problem),
        ("workload.namespace", Problem::NoEntry)
    );
}

/// "Exactly one entry for each fact": a fact with neither a value nor an entry would else
/// leave a proposal complete.
#[test]
fn a_fact_with_neither_a_value_nor_an_entry() {
    for (index, (field, pointer)) in FACTS.iter().enumerate() {
        let mut document = complete_value();
        remove(&mut document, pointer);
        document["resolution"]
            .as_array_mut()
            .expect("a list")
            .remove(index);
        let reason = only(invalid(&read(&document)));
        assert_eq!(
            (reason.field.as_str(), reason.problem),
            (*field, Problem::NoEntry)
        );
    }
}

#[test]
fn field_absent_under_a_declared_or_supplied_entry() {
    for (field, pointer) in FACTS {
        for source in [Source::Declared, Source::Supplied] {
            let mut document = complete_value();
            remove(&mut document, pointer);
            let mut proposal = read(&document);
            let entry = proposal
                .resolution
                .iter_mut()
                .find(|entry| entry.field == field)
                .expect("an entry");
            entry.source = source;
            let reason = only(invalid(&proposal));
            assert_eq!(
                (reason.field.as_str(), reason.problem),
                (field, Problem::NoValueUnder(source))
            );
        }
    }
}

#[test]
fn declared_value_edited_by_hand() {
    let reason = only(invalid(&fixture("invalid/declared-not-following")));
    assert_eq!(reason.field, "workload.namespace");
    assert!(
        reason
            .to_string()
            .contains("does not follow from its evidence"),
        "{reason}"
    );
}

#[test]
fn a_declared_value_follows_from_its_rule_and_its_annotation() {
    let selector = |rule: Value, key: &str, text: &str, value: &str| {
        let mut document = with("/workload/selector", json!(value));
        document["resolution"][3]["rule"] = rule;
        document["resolution"][3]["evidence"]["annotation"] = json!({"key": key, "text": text});
        read(&document).validate()
    };
    const LABEL: &str = "backstage.io/kubernetes-label-selector";
    const ID: &str = "backstage.io/kubernetes-id";
    let by_label = json!("backstage-kubernetes/label-selector");
    let by_id = json!("backstage-kubernetes/id");
    for (rule, key, text, value) in [
        (&by_label, LABEL, "app=x,tier=web", "app=x,tier=web"),
        (&by_id, ID, "hub", "backstage.io/kubernetes-id=hub"),
    ] {
        assert_eq!(
            selector(rule.clone(), key, text, value),
            Ok(Completeness::Complete)
        );
    }
    let by_namespace = json!("backstage-kubernetes/namespace");
    let by_name = json!("backstage-kubernetes/entity-name");
    for (rule, key, text, value) in [
        // Another value than the text gives.
        (&by_label, LABEL, "app=x", "app=x "),
        (&by_id, ID, "hub", "hub"),
        // An empty annotation counts as absent.
        (&by_label, LABEL, "", ""),
        (&by_id, ID, "", "backstage.io/kubernetes-id="),
        // The annotation of another rule.
        (&by_label, ID, "app=x", "app=x"),
        // A rule of another field, the rule of a guess, and a rule nobody wrote.
        (&by_namespace, "backstage.io/kubernetes-namespace", "x", "x"),
        (&by_name, ID, "hub", "backstage.io/kubernetes-id=hub"),
        (&json!("by-hand"), LABEL, "app=x", "app=x"),
    ] {
        let reason = only(selector(rule.clone(), key, text, value).expect_err("refused"));
        assert_eq!(reason.field, "workload.selector");
        assert!(
            matches!(reason.problem, Problem::NotFollowing { .. }),
            "{reason}"
        );
    }
}

#[test]
fn a_declared_entry_without_a_rule_or_its_evidence() {
    for key in ["rule", "evidence"] {
        let mut document = complete_value();
        remove(&mut document, &format!("/resolution/1/{key}"));
        let reason = only(invalid(&read(&document)));
        assert_eq!(reason.field, "workload.namespace");
        assert!(matches!(reason.problem, Problem::NotFollowing { .. }));
    }
}

/// The environment, the workload kind, the service account and the URL of a probe are in no
/// catalog: no rule gives them.
#[test]
fn a_fact_no_catalog_holds_is_never_declared() {
    for index in [0, 2, 4, 5] {
        let mut proposal = complete();
        proposal.resolution[index].source = Source::Declared;
        proposal.resolution[index].rule = proposal.resolution[1].rule.clone();
        proposal.resolution[index].evidence = proposal.resolution[1].evidence.clone();
        let reason = only(invalid(&proposal));
        assert_eq!(reason.field, FACTS[index].0);
        assert!(matches!(reason.problem, Problem::NotFollowing { .. }));
    }
}

#[test]
fn entry_for_a_field_that_does_not_exist() {
    let reason = only(invalid(&fixture("invalid/entry-without-field")));
    assert_eq!(reason.field, "resolution[5].field");
    assert!(
        reason.to_string().contains("`workload.cluster`"),
        "{reason}"
    );
    // A probe the document does not hold, and a path in another form.
    for field in [
        "validation.probes[1].url",
        "/workload/selector",
        "workload",
        "",
    ] {
        let mut proposal = complete();
        proposal.resolution.push(proposal.resolution[0].clone());
        proposal.resolution[6].field = field.to_owned();
        let reason = only(invalid(&proposal));
        assert_eq!(reason.field, "resolution[6].field");
        assert!(matches!(reason.problem, Problem::NotAFact { .. }));
    }
}

#[test]
fn two_entries_for_one_field() {
    for source in [Source::Declared, Source::Missing] {
        let mut proposal = complete();
        proposal.resolution.push(proposal.resolution[3].clone());
        proposal.resolution[6].source = source;
        let reason = only(invalid(&proposal));
        assert_eq!(
            (reason.field.as_str(), reason.problem),
            ("workload.selector", Problem::SeveralEntries)
        );
    }
}

#[test]
fn every_reason_is_given_in_the_order_of_the_contract() {
    let mut document = complete_value();
    remove(&mut document, "/validation/probes/0/url");
    let mut proposal = read(&document);
    proposal.workload.namespace = Some("shop-eu".to_owned());
    proposal.resolution[0].source = Source::Missing;
    proposal.resolution[2].field = "workload.cluster".to_owned();
    let expected = [
        "workload.environment",
        "workload.namespace",
        "workload.kind",
        "validation.probes[0].url",
        "resolution[2].field",
    ];
    let fields = |proposal: &Proposal| -> Vec<String> {
        invalid(proposal)
            .into_iter()
            .map(|reason| reason.field)
            .collect()
    };
    assert_eq!(fields(&proposal), expected);
    // Whatever the order of the entries, but for the path of the one that names no fact.
    proposal.resolution.reverse();
    assert_eq!(fields(&proposal)[..4], expected[..4]);
}

// ---------------------------------------------------------------------------------------
// Completeness is a function of the document
// ---------------------------------------------------------------------------------------

#[test]
fn complete_fixture() {
    assert_eq!(complete().validate(), Ok(Completeness::Complete));
}

#[test]
fn draft_as_generated() {
    let reasons = incomplete(&fixture("draft-as-generated"));
    let fields: Vec<&str> = reasons.iter().map(|reason| reason.field.as_str()).collect();
    assert_eq!(
        fields,
        [
            "workload.environment",
            "workload.kind",
            "workload.serviceAccount",
            "validation.probes[0].url",
        ]
    );
    for reason in &reasons {
        assert_eq!(reason.problem, Problem::Unresolved(Source::Missing));
        assert!(reason.to_string().contains("`missing`"), "{reason}");
    }
}

#[test]
fn one_inferred_field() {
    let reason = only(incomplete(&fixture("one-inferred")));
    assert_eq!(reason.field, "workload.selector");
    assert!(reason.to_string().contains("`inferred`"), "{reason}");
}

#[test]
fn one_inferred_field_supplied_by_a_person() {
    // What the entry said of the guess may stay: a person changes the value and the source.
    let mut proposal = fixture("one-inferred");
    proposal.workload.selector = Some("app=hub-name".to_owned());
    proposal.resolution[3].source = Source::Supplied;
    assert_eq!(proposal.validate(), Ok(Completeness::Complete));
}

#[test]
fn environment_outside_the_proposals_own_list() {
    let reason = only(incomplete(&fixture("environment-unlisted")));
    assert_eq!(
        reason.to_string(),
        "`workload.environment` is `prd-eu`, which is not in `safety.allowedEnvironments`: \
         it holds `kind-test`"
    );
    let mut proposal = complete();
    proposal.safety.allowed_environments.clear();
    let reason = only(incomplete(&proposal));
    assert!(reason.to_string().ends_with("it holds nothing"), "{reason}");
}

/// The reason stays short however long the list is.
#[test]
fn long_list_of_environments() {
    let mut proposal = fixture("environment-unlisted");
    proposal.safety.allowed_environments = (0..10_000)
        .map(|n| format!("{n:05}{}", "x".repeat(95)))
        .collect();
    let text = only(incomplete(&proposal)).to_string();
    let first = format!("it holds `00000{}…`, `00001", "x".repeat(59));
    assert!(text.contains(&first), "{text}");
    assert!(text.ends_with("…` and 9990 more"), "{text}");
    assert_eq!(text.matches('…').count(), 10);

    proposal.safety.allowed_environments.truncate(10);
    let text = only(incomplete(&proposal)).to_string();
    assert!(text.ends_with("…`"), "{text}");
}

#[test]
fn a_proposal_without_a_probe() {
    let mut proposal = complete();
    proposal.validation.probes.clear();
    proposal.resolution.pop();
    let reason = only(incomplete(&proposal));
    assert_eq!(reason.to_string(), "`validation.probes` holds no probe");
}

/// Every combination of the three states of the six facts, not a sample of them.
#[test]
fn any_defect_makes_it_incomplete() {
    let states = [None, Some(Source::Inferred), Some(Source::Missing)];
    for combination in 0..3_usize.pow(6) {
        let mut left = combination;
        let sources = [(); 6].map(|()| {
            let state = states[left % 3];
            left /= 3;
            state
        });
        let proposal = unresolved(&sources);
        let expected: Vec<Reason> = sources
            .iter()
            .zip(FACTS)
            .filter_map(|(source, (field, _))| {
                source.map(|source| Reason {
                    field: field.to_owned(),
                    problem: Problem::Unresolved(source),
                })
            })
            .collect();
        if combination == 0 {
            assert_eq!(proposal.validate(), Ok(Completeness::Complete));
            assert!(proposal.into_complete().is_ok());
        } else {
            assert_eq!(incomplete(&proposal), expected);
            assert_eq!(
                proposal.into_complete(),
                Err(NotComplete::Incomplete(expected))
            );
        }
    }
}

#[test]
fn the_order_of_the_entries_changes_no_verdict() {
    for name in fixture_names() {
        let Ok(proposal) = common::read_fixture(&name) else {
            continue;
        };
        let Ok(expected) = proposal.validate() else {
            continue;
        };
        for seed in 0..20 {
            let mut shuffled = proposal.clone();
            Rng(seed).shuffle(&mut shuffled.resolution);
            assert_eq!(shuffled.validate(), Ok(expected.clone()), "{name} {seed}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// The type of a complete proposal (ADR 0026)
// ---------------------------------------------------------------------------------------

#[test]
fn a_complete_proposal_gives_every_fact() {
    let complete_proposal: CompleteProposal = complete().into_complete().expect("complete");
    let workload = complete_proposal.workload();
    assert_eq!(workload.environment, "kind-test");
    assert_eq!(workload.namespace, "shop");
    assert_eq!(workload.kind, WorkloadKind::Deployment);
    assert_eq!(workload.selector, "app=hub-selector");
    assert_eq!(workload.service_account, "litmus-runner");
    let urls: Vec<&str> = complete_proposal.probes().map(|(_, url)| url).collect();
    assert_eq!(
        urls,
        ["http://hub-selector.shop.svc.cluster.local:8080/health"]
    );
    assert_eq!(complete_proposal.proposal(), &complete());
}

#[test]
fn an_invalid_document_is_not_reported_incomplete() {
    let mut proposal = fixture("draft-as-generated");
    proposal.resolution.remove(1);
    let Err(NotComplete::Invalid(reasons)) = proposal.into_complete() else {
        panic!("expected an invalid document");
    };
    assert_eq!(only(reasons).field, "workload.namespace");
}
