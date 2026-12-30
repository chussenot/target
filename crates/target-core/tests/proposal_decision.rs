//! The scenarios of spec `proposal-generation` on the answer to a request for a draft: a draft
//! or a typed refusal. One test per scenario, named after it, in a module named after its
//! requirement; between them they hold one fixture per row of the table "Which label gives
//! what" of the design of the change `experiment-proposals`.
//!
//! What a scenario says of the command line (the format, the exit status) is not decided here.

mod common;

use std::collections::BTreeSet;

use target_core::analysis::Analysis;
use target_core::dossier::DossierError;
use target_core::dto::proposal::{Refusal, RefusalReason};
use target_core::dto::targets::LabelId;
use target_core::model::Snapshot;
use target_core::proposal::{Decision, DecisionError, DraftBasis, decide};
use target_proposal::{
    FaultKind, HypothesisKind, LabelEvidence, LabelId as DraftLabel, Source, proposal_id,
};

use common::{analysis_with, api, component, resource, snapshot};

fn with_floor(fixture: &str, potential_spof_floor: u64) -> (Snapshot, Analysis) {
    let snapshot = snapshot(fixture);
    let analysis = analysis_with(&snapshot, |t| t.potential_spof_floor = potential_spof_floor);
    (snapshot, analysis)
}

fn answer(
    (snapshot, analysis): &(Snapshot, Analysis),
    asked: &str,
    label: Option<LabelId>,
) -> Decision {
    decide(snapshot, analysis, asked, label).unwrap_or_else(|error| panic!("{asked}: {error}"))
}

#[track_caller]
fn draft(decision: Decision) -> DraftBasis {
    match decision {
        Decision::Draft(basis) => *basis,
        Decision::Refusal(refusal) => panic!("a refusal: {refusal:?}"),
    }
}

/// The refusal, whose reason is `reason`.
#[track_caller]
fn refusal(decision: Decision, reason: RefusalReason) -> Refusal {
    match decision {
        Decision::Draft(basis) => panic!("a draft: {basis:?}"),
        Decision::Refusal(refusal) => {
            assert_eq!(refusal.reason, reason, "{refusal:?}");
            refusal
        }
    }
}

fn workload_sources(basis: &DraftBasis) -> (Source, Source) {
    let source = |field: &str| {
        basis
            .workload
            .resolution
            .iter()
            .find(|entry| entry.field == field)
            .unwrap_or_else(|| panic!("{field} has an entry"))
            .source
    };
    (source("workload.selector"), source("workload.namespace"))
}

mod labels_that_give_a_draft {
    use super::*;

    #[test]
    fn potential_spof_and_fan_in_hub() {
        let input = with_floor("workload-hints", 5);
        let hub = component("hub-selector");
        let mut ids = BTreeSet::new();
        for (asked, given) in [
            (LabelId::PotentialSpof, DraftLabel::PotentialSpof),
            (LabelId::FanInHub, DraftLabel::FanInHub),
        ] {
            let basis = draft(answer(&input, &hub, Some(asked)));
            assert_eq!(basis.origin.label_id, given);
            assert_eq!(basis.origin.target_ref, hub);
            assert_eq!(basis.observed_ref, hub);
            ids.insert(proposal_id(
                &basis.origin.target_ref,
                basis.origin.label_id,
                HypothesisKind::ReplicaTolerance,
                FaultKind::PodDelete,
            ));
        }
        assert_eq!(ids.len(), 2, "{ids:?}");
    }

    #[test]
    fn transit_point() {
        let basis = draft(answer(
            &with_floor("bridge", 5),
            &component("l1"),
            Some(LabelId::TransitPoint),
        ));
        let LabelEvidence::Transit(evidence) = &basis.origin.evidence else {
            panic!("{:?}", basis.origin.evidence);
        };
        assert!(evidence.betweenness.starts_with("0."), "{evidence:?}");
    }

    #[test]
    fn cycle_member() {
        let refusal = refusal(
            answer(
                &with_floor("cycle", 5),
                &component("x"),
                Some(LabelId::CycleMember),
            ),
            RefusalReason::CycleMember,
        );
        assert!(
            refusal.explanation.contains(
                "whether a member can start alone is not a question a pod deletion answers"
            ),
            "{refusal:?}"
        );
        assert_eq!(refusal.label, Some(LabelId::CycleMember));
    }

    #[test]
    fn labels_that_are_not_about_being_required() {
        for (fixture, name, label) in [
            ("fan-out", "g", LabelId::FanOutHub),
            ("bridge", "l1", LabelId::ClusterCoupling),
        ] {
            let refusal = refusal(
                answer(&with_floor(fixture, 5), &component(name), Some(label)),
                RefusalReason::LabelNotSupported,
            );
            assert_eq!(refusal.label, Some(label));
            assert!(refusal.explanation.contains(label.id()), "{refusal:?}");
            assert_eq!(refusal.target_ref, Some(component(name)));
        }
    }

    #[test]
    fn no_label_and_a_label_not_carried() {
        let none = refusal(
            answer(&with_floor("linear-chain", 5), &component("a"), None),
            RefusalReason::NoLabel,
        );
        assert_eq!(none.target_ref, Some(component("a")));
        assert_eq!(none.label, None);
        let other = refusal(
            answer(
                &with_floor("star", 5),
                &resource("h"),
                Some(LabelId::PotentialSpof),
            ),
            RefusalReason::LabelNotCarried,
        );
        assert_eq!(other.label, Some(LabelId::PotentialSpof));
        assert!(other.explanation.contains("fan-in-hub"), "{other:?}");
    }
}

mod default_label {
    use super::*;

    #[test]
    fn two_labels_on_one_hub() {
        let basis = draft(answer(
            &with_floor("workload-hints", 5),
            &component("hub-selector"),
            None,
        ));
        assert_eq!(basis.origin.label_id, DraftLabel::PotentialSpof);
        assert_eq!(basis.other_labels, [DraftLabel::FanInHub]);
    }

    #[test]
    fn only_an_unsupported_label() {
        let refusal = refusal(
            answer(&with_floor("fan-out", 5), &component("g"), None),
            RefusalReason::LabelNotSupported,
        );
        assert_eq!(refusal.label, Some(LabelId::FanOutHub));
    }

    /// `l1` of `bridge` also carries `cluster-coupling`, first in the order of the
    /// identifiers: a label that gives a draft goes before it.
    #[test]
    fn a_label_that_gives_a_draft_goes_before_one_that_does_not() {
        let basis = draft(answer(&with_floor("bridge", 5), &component("l1"), None));
        assert_eq!(basis.origin.label_id, DraftLabel::TransitPoint);
        assert!(basis.other_labels.is_empty(), "{:?}", basis.other_labels);
    }

    #[test]
    fn the_other_labels_are_those_beside_the_label_asked() {
        let basis = draft(answer(
            &with_floor("workload-hints", 5),
            &component("hub-selector"),
            Some(LabelId::FanInHub),
        ));
        assert_eq!(basis.other_labels, [DraftLabel::PotentialSpof]);
    }
}

mod single_provider_api_draft_on_the_provider {
    use super::*;

    #[test]
    fn shared_api_with_one_provider() {
        let basis = draft(answer(
            &with_floor("proposal-rows", 5),
            &api("orders-api"),
            None,
        ));
        assert_eq!(basis.origin.target_ref, api("orders-api"));
        assert_eq!(basis.origin.label_id, DraftLabel::SharedApi);
        let LabelEvidence::Sharing(evidence) = &basis.origin.evidence else {
            panic!("{:?}", basis.origin.evidence);
        };
        assert_eq!(
            evidence.provision_edge_id,
            "api:default/orders-api api-provision component:default/orders"
        );
        // What the probes observe, and whose annotations are read.
        assert_eq!(basis.observed_ref, component("orders"));
        assert_eq!(
            workload_sources(&basis),
            (Source::Declared, Source::Declared)
        );
        let workload = &basis.workload.workload;
        assert_eq!(workload.selector.as_deref(), Some("app=orders"));
        assert_eq!(workload.namespace.as_deref(), Some("shop"));
    }

    #[test]
    fn two_providers() {
        let refusal = refusal(
            answer(&with_floor("proposal-rows", 5), &api("pay-api"), None),
            RefusalReason::MultiProviderApi,
        );
        let providers = [component("pay-a"), component("pay-b")];
        assert_eq!(refusal.ids, providers);
        for provider in &providers {
            assert!(refusal.explanation.contains(provider), "{refusal:?}");
        }
        assert!(
            refusal
                .explanation
                .contains("The catalog does not say whether either one suffices"),
            "{refusal:?}"
        );
        assert_eq!(refusal.label, Some(LabelId::SharedApi));
    }

    #[test]
    fn no_provider() {
        let refusal = refusal(
            answer(&with_floor("proposal-rows", 5), &api("orphan-api"), None),
            RefusalReason::ApiWithoutProvider,
        );
        assert_eq!(refusal.target_ref, Some(api("orphan-api")));
        assert!(refusal.ids.is_empty(), "{refusal:?}");
    }

    #[test]
    fn api_that_also_carries_a_label_about_being_required() {
        let input = with_floor("proposal-rows", 2);
        let basis = draft(answer(&input, &api("orders-api"), None));
        assert_eq!(basis.origin.label_id, DraftLabel::SharedApi);
        assert_eq!(basis.observed_ref, component("orders"));
        assert!(basis.other_labels.is_empty(), "{:?}", basis.other_labels);
        // Whatever its providers.
        for name in ["orders-api", "pay-api", "orphan-api"] {
            let refusal = refusal(
                answer(&input, &api(name), Some(LabelId::PotentialSpof)),
                RefusalReason::LabelNotSupported,
            );
            assert!(
                refusal.explanation.contains("potential-spof"),
                "{refusal:?}"
            );
        }
    }
}

mod resource_draft_only_with_declared_workload_hints {
    use super::*;

    #[test]
    fn resource_that_declares_a_selector() {
        let basis = draft(answer(
            &with_floor("proposal-rows", 2),
            &resource("cache"),
            None,
        ));
        assert_eq!(basis.origin.label_id, DraftLabel::PotentialSpof);
        assert_eq!(basis.observed_ref, resource("cache"));
        assert_eq!(
            workload_sources(&basis),
            (Source::Declared, Source::Declared)
        );
        assert!(basis.other_labels.is_empty(), "{:?}", basis.other_labels);
    }

    #[test]
    fn shared_resource_gives_no_draft() {
        for (floor, label) in [(5, None), (2, Some(LabelId::SharedResource))] {
            let refusal = refusal(
                answer(
                    &with_floor("proposal-rows", floor),
                    &resource("cache"),
                    label,
                ),
                RefusalReason::LabelNotSupported,
            );
            assert_eq!(refusal.label, Some(LabelId::SharedResource));
            assert!(
                refusal.explanation.contains("shared-resource"),
                "{refusal:?}"
            );
        }
    }

    #[test]
    fn resource_without_annotation() {
        for (fixture, name) in [("proposal-rows", "ledger"), ("shared-database", "db")] {
            let refusal = refusal(
                answer(&with_floor(fixture, 5), &resource(name), None),
                RefusalReason::ResourceWithoutHints,
            );
            assert!(
                refusal.explanation.contains(
                    "Deleting a pod says nothing of a resource not declared to run as pods"
                ),
                "{refusal:?}"
            );
        }
    }

    /// The hints are judged before the label: the reason is the same under each label of a
    /// Resource that is about being required.
    #[test]
    fn a_resource_without_a_declared_selector_gets_one_reason_under_every_label() {
        let input = with_floor("proposal-rows", 2);
        for label in [LabelId::PotentialSpof, LabelId::SharedResource] {
            let refusal = refusal(
                answer(&input, &resource("ledger"), Some(label)),
                RefusalReason::ResourceWithoutHints,
            );
            assert_eq!(refusal.label, Some(label));
        }
    }
}

mod edge_refusal {
    use super::*;

    const EDGE: &str = "component:default/l1 technical component:default/r1";

    #[test]
    fn labelled_edge_of_the_bridge() {
        let input = with_floor("bridge", 5);
        for asked in [
            EDGE,
            "  Component:default/L1 technical component:default/r1 ",
        ] {
            let refusal = refusal(answer(&input, asked, None), RefusalReason::EdgeTarget);
            assert_eq!(refusal.edge_id.as_deref(), Some(EDGE));
            assert_eq!(refusal.target_ref, None);
            assert!(refusal.explanation.contains(EDGE), "{refusal:?}");
            assert!(
                refusal
                    .explanation
                    .contains("needs a network fault, which is not built"),
                "{refusal:?}"
            );
        }
        // Always: a label changes nothing.
        let labelled = refusal(
            answer(&input, EDGE, Some(LabelId::TransitPoint)),
            RefusalReason::EdgeTarget,
        );
        assert_eq!(labelled.label, Some(LabelId::TransitPoint));
    }

    #[test]
    fn unknown_edge() {
        let (snapshot, analysis) = with_floor("bridge", 5);
        let id = "component:default/r1 technical component:default/l1";
        let error = decide(&snapshot, &analysis, id, None);
        assert_eq!(error, Err(DecisionError::EdgeNotFound(id.to_owned())));
        assert!(error.is_err_and(|error| error.is_not_found()));
    }

    /// `partOf` and `ownedBy` are attributes: their edges are not dependency edges.
    #[test]
    fn an_edge_outside_the_dependency_projection_is_an_invalid_request() {
        let (snapshot, analysis) = with_floor("workload-hints", 5);
        let id = analysis
            .projection()
            .dropped()
            .first()
            .map(|dropped| dropped.id.clone())
            .expect("the fixture declares systems and owners");
        let error =
            decide(&snapshot, &analysis, &id, None).expect_err("a containment edge has no answer");
        assert!(!error.is_not_found());
        assert!(error.to_string().contains(&id), "{error}");
    }
}

mod refusal_is_a_typed_answer {
    use super::*;

    #[test]
    fn refusal_in_json() {
        let refusal = refusal(
            answer(&with_floor("proposal-rows", 5), &resource("ledger"), None),
            RefusalReason::ResourceWithoutHints,
        );
        let json = serde_json::to_value(&refusal).expect("a refusal serializes");
        assert_eq!(json["reason"], "resource-without-hints");
        assert_eq!(json["targetRef"], "resource:default/ledger");
        assert_eq!(json["label"], "shared-resource");
        assert_eq!(json["ids"], serde_json::json!([]));
        assert_eq!(json.get("edgeId"), None);
        assert_eq!(json.get("proposal"), None);
        let read: Refusal = serde_json::from_value(json).expect("a refusal reads back");
        assert_eq!(read, refusal);
    }

    #[test]
    fn two_runs() {
        for (fixture, asked) in [
            ("proposal-rows", api("pay-api")),
            ("proposal-rows", resource("ledger")),
            (
                "bridge",
                "component:default/l1 technical component:default/r1".to_owned(),
            ),
            ("cycle", component("x")),
        ] {
            let run = || {
                let Decision::Refusal(refusal) = answer(&with_floor(fixture, 5), &asked, None)
                else {
                    panic!("{asked} gives a draft");
                };
                serde_json::to_vec(&refusal).expect("a refusal serializes")
            };
            assert_eq!(run(), run(), "{asked}");
        }
    }

    #[test]
    fn the_reason_ids_are_the_eight_of_the_spec() {
        let ids: Vec<&str> = RefusalReason::ALL
            .into_iter()
            .map(RefusalReason::id)
            .collect();
        assert_eq!(
            ids,
            [
                "multi-provider-api",
                "api-without-provider",
                "resource-without-hints",
                "edge-target",
                "cycle-member",
                "label-not-supported",
                "label-not-carried",
                "no-label",
            ]
        );
        for reason in RefusalReason::ALL {
            assert_eq!(
                serde_json::to_value(reason).expect("a reason serializes"),
                reason.id()
            );
        }
    }

    /// Every answer over every node of every shape, with and without a label: no error, and
    /// none of the words the product never says.
    #[test]
    fn every_target_of_every_shape_has_an_answer_in_allowed_words() {
        let mut reached = BTreeSet::new();
        for fixture in common::SHAPE_FIXTURES {
            for floor in [2, 5] {
                let input = with_floor(fixture, floor);
                let projection = input.1.projection();
                for ix in projection.node_indices() {
                    if projection.is_masked(ix) {
                        continue;
                    }
                    let id = &projection.node(ix).id;
                    for label in std::iter::once(None).chain(LabelId::ALL.map(Some)) {
                        let Decision::Refusal(refusal) = answer(&input, id, label) else {
                            continue;
                        };
                        reached.insert(refusal.reason.id());
                        let text = refusal.explanation.to_lowercase();
                        for word in [
                            "redundan",
                            "alternative path",
                            "fallback",
                            "proves",
                            "proof",
                        ] {
                            assert!(!text.contains(word), "{refusal:?}");
                        }
                    }
                }
            }
        }
        // All of them but the one of an edge.
        assert_eq!(reached.len(), RefusalReason::ALL.len() - 1, "{reached:?}");
    }
}

#[test]
fn a_ref_that_is_no_target_fails_as_for_the_dossier() {
    let (snapshot, analysis) = with_floor("proposal-rows", 5);
    let error =
        decide(&snapshot, &analysis, "component:default/nobody", None).expect_err("no such entity");
    assert!(error.is_not_found());
    let error = decide(&snapshot, &analysis, "component:default/extra-lib", None)
        .expect_err("an excluded type");
    assert!(!error.is_not_found());
    assert!(
        matches!(
            error,
            DecisionError::Dossier(DossierError::ExcludedType { .. })
        ),
        "{error:?}"
    );
}
