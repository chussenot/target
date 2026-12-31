//! The scenarios of spec `proposal-generation` on the draft itself: "Hypothesis and defaults
//! of a draft", "Probe path candidates from the dossier surfaces", and what "Origin copied from
//! the dossier", "Inferred and missing facts" and "Wording of generated text" say of a whole
//! draft. One test per scenario, named after it, in a module named after its requirement. The
//! golden drafts and the command line are in `crates/target-cli/tests/proposal_draft.rs`.

mod common;

use serde_json::{Value, json};
use target_core::analysis::Analysis;
use target_core::dossier::{DossierOptions, dossier};
use target_core::dto::proposal::{Draft, DraftAnswer};
use target_core::dto::targets::LabelId;
use target_core::model::Snapshot;
use target_core::proposal::{DecisionError, PROBE_URL, answer};
use target_proposal::canonical_json::to_canonical_json;
use target_proposal::{
    Completeness, FaultKind, FaultScope, HypothesisKind, LabelEvidence, LabelId as DraftLabel,
    ProbeMethod, Proposal, ResolutionEntry, ResolutionEvidence, Source,
};

use common::{
    SHAPE_FIXTURES, analysis_with, api, component, entities, resource, snapshot, snapshot_of,
};

/// The documented Potential SPOF floor.
const FLOOR: u64 = 5;

fn ask(
    snapshot: &Snapshot,
    analysis: &Analysis,
    asked: &str,
    label: Option<LabelId>,
) -> DraftAnswer {
    answer(snapshot, analysis, asked, label).unwrap_or_else(|error| panic!("{asked}: {error}"))
}

#[track_caller]
fn drafted(answer: DraftAnswer) -> Draft {
    match answer {
        DraftAnswer::Draft(draft) => *draft,
        DraftAnswer::Refusal(refusal) => panic!("a refusal: {refusal:?}"),
    }
}

#[track_caller]
fn draft_of(snapshot: &Snapshot, asked: &str, label: Option<LabelId>, floor: u64) -> Draft {
    let analysis = analysis_with(snapshot, |t| t.potential_spof_floor = floor);
    drafted(ask(snapshot, &analysis, asked, label))
}

/// Every draft of every shape fixture, under each label and with two floors.
fn every_draft() -> Vec<Draft> {
    let mut drafts = Vec::new();
    for fixture in SHAPE_FIXTURES {
        let snapshot = snapshot(fixture);
        for floor in [2, FLOOR] {
            let analysis = analysis_with(&snapshot, |t| t.potential_spof_floor = floor);
            for (ix, _) in analysis.targets() {
                let id = &analysis.projection().node(ix).id;
                for label in LabelId::ALL {
                    if let DraftAnswer::Draft(draft) = ask(&snapshot, &analysis, id, Some(label)) {
                        drafts.push(*draft);
                    }
                }
            }
        }
    }
    assert!(drafts.len() > 40, "{} drafts", drafts.len());
    drafts
}

fn entry<'a>(proposal: &'a Proposal, field: &str) -> &'a ResolutionEntry {
    proposal
        .resolution
        .iter()
        .find(|entry| entry.field == field)
        .unwrap_or_else(|| panic!("{field} has an entry"))
}

fn url_evidence(proposal: &Proposal) -> &ResolutionEvidence {
    entry(proposal, PROBE_URL)
        .evidence
        .as_ref()
        .expect("the entry of the URL says why")
}

mod hypothesis_and_defaults_of_a_draft {
    use super::*;

    #[test]
    fn statement_of_a_potential_spof_draft() {
        let hub = component("hub-selector");
        let draft = draft_of(&snapshot("workload-hints"), &hub, None, FLOOR);
        assert_eq!(
            draft.proposal.hypothesis.statement,
            "`component:default/hub-selector` keeps answering while one of its pods is deleted. \
             `component:default/hub-selector` carries the label Potential SPOF: its blast radius \
             is 6, an upper bound over declared dependencies, with 2 declared systems and 2 \
             declared owners among the dependents. The catalog does not say whether several pods \
             run it: this is the unknown `runtime-redundancy` of the dossier."
        );
    }

    /// The other three labels, each with the counts of its evidence.
    #[test]
    fn statement_of_a_draft_under_another_label() {
        for (fixture, target, label, parts) in [
            (
                "workload-hints",
                component("hub-selector"),
                LabelId::FanInHub,
                &[
                    "the label Fan-in hub: its direct fan-in is 6 over declared dependencies, rank 1 of",
                ][..],
            ),
            (
                "bridge",
                component("l1"),
                LabelId::TransitPoint,
                &[
                    "the label Transit point: its betweenness is 0.",
                    " over declared dependencies, rank 1 of ",
                ],
            ),
            (
                "proposal-rows",
                api("orders-api"),
                LabelId::SharedApi,
                &[
                    "`component:default/orders` keeps answering",
                    "It is the only declared provider of `api:default/orders-api`.",
                    "`api:default/orders-api` carries the label Shared API: it has 2 declared \
                     consumers, with 2 declared systems and 2 declared owners among them.",
                ],
            ),
        ] {
            let draft = draft_of(&snapshot(fixture), &target, Some(label), FLOOR);
            let statement = &draft.proposal.hypothesis.statement;
            for part in parts {
                assert!(statement.contains(part), "{part}\n{statement}");
            }
            assert!(statement.contains("`runtime-redundancy`"), "{statement}");
        }
    }

    #[test]
    fn defaults() {
        for draft in every_draft() {
            let proposal = &draft.proposal;
            assert_eq!(proposal.hypothesis.kind, HypothesisKind::ReplicaTolerance);
            assert_eq!(proposal.fault.kind, FaultKind::PodDelete);
            assert_eq!(proposal.fault.scope, FaultScope::OnePod {});
            assert_eq!(proposal.fault.duration_seconds, 30);
            assert_eq!(proposal.fault.interval_seconds, 10);
            let [probe] = proposal.validation.probes.as_slice() else {
                panic!("{:?}", proposal.validation.probes);
            };
            // The entity whose workload is described: the target, or the provider of an API.
            let described = match &proposal.origin.evidence {
                LabelEvidence::Sharing(evidence) => evidence
                    .provision_edge_id
                    .rsplit_once(' ')
                    .expect("an edge id")
                    .1
                    .to_owned(),
                _ => proposal.origin.target_ref.clone(),
            };
            assert_eq!(probe.observes, described);
            assert_eq!(probe.method, ProbeMethod::Get);
            assert_eq!(probe.expected_status, 200);
            assert_eq!(probe.timeout_seconds, 2);
            assert_eq!(probe.interval_seconds, 2);
            assert_eq!(probe.attempts, 1);
            assert_eq!(proposal.validation.recovery.within_seconds, 180);
            assert!(proposal.safety.approval_required);
        }
    }

    #[test]
    fn every_draft_is_a_valid_and_incomplete_proposal() {
        for draft in every_draft() {
            let yaml = draft.proposal.to_yaml().expect("a draft is written");
            let read = Proposal::from_yaml(&yaml).unwrap_or_else(|error| panic!("{error}\n{yaml}"));
            assert_eq!(read, draft.proposal);
            assert!(
                matches!(read.validate(), Ok(Completeness::Incomplete(_))),
                "{:?}",
                read.validate()
            );
            assert_eq!(read.digest().as_deref(), Ok(draft.digest.as_str()));
        }
    }

    /// The owner of the draft is that of the target, which is the API and not its provider.
    #[test]
    fn the_owner_is_the_one_the_target_declares() {
        let rows = snapshot("proposal-rows");
        let draft = draft_of(&rows, &api("orders-api"), None, FLOOR);
        assert_eq!(
            draft.proposal.owner.as_deref(),
            Some("group:default/team-web")
        );
        // Declared by either side: the API names its owner, and the group what it owns.
        let mut without = entities("proposal-rows");
        for entity in &mut without {
            let is_the_api = entity["metadata"]["name"] == "orders-api";
            if let Some(relations) = entity["relations"].as_array_mut() {
                relations.retain(|relation| {
                    !(is_the_api && relation["type"] == "ownedBy"
                        || relation["type"] == "ownerOf"
                            && relation["targetRef"] == api("orders-api"))
                });
            }
            if is_the_api {
                entity["spec"]
                    .as_object_mut()
                    .expect("a spec")
                    .remove("owner");
            }
        }
        let draft = draft_of(&snapshot_of(&without), &api("orders-api"), None, FLOOR);
        assert_eq!(draft.proposal.owner, None);
    }
}

mod default_label {
    use super::*;

    /// The YAML of a draft is the proposal alone: it says the two itself.
    #[test]
    fn the_proposal_names_the_label_chosen_and_the_others() {
        let hints = snapshot("workload-hints");
        let hub = component("hub-selector");
        let chosen = draft_of(&hints, &hub, None, FLOOR);
        assert_eq!(chosen.label, LabelId::PotentialSpof);
        assert_eq!(chosen.other_labels, [LabelId::FanInHub]);
        assert_eq!(chosen.proposal.origin.label_id, DraftLabel::PotentialSpof);
        assert!(
            chosen.proposal.description.contains(
                "under the label Potential SPOF (`potential-spof`). The target also carries \
                 Fan-in hub (`fan-in-hub`), which gives another draft."
            ),
            "{}",
            chosen.proposal.description
        );
        let alone = draft_of(&hints, &component("hub-name"), None, FLOOR);
        assert!(alone.other_labels.is_empty());
        assert!(
            !alone.proposal.description.contains("also carries"),
            "{}",
            alone.proposal.description
        );
    }
}

mod probe_path_candidates_from_the_dossier_surfaces {
    use super::*;

    #[test]
    fn candidates_of_a_provider() {
        let draft = draft_of(
            &snapshot("workload-hints"),
            &component("hub-selector"),
            None,
            FLOOR,
        );
        let proposal = &draft.proposal;
        assert_eq!(
            url_evidence(proposal).path_candidates,
            ["/health", "/orders"]
        );
        assert_eq!(proposal.validation.probes[0].url, None);
        assert_eq!(entry(proposal, PROBE_URL).source, Source::Missing);
        let text = proposal.to_yaml().expect("a draft is written");
        for host in ["://", ".svc", ".local", "localhost"] {
            assert!(!text.contains(host), "{host}");
        }
    }

    /// The draft of an API lists every path of its provider, not those of the API alone.
    #[test]
    fn candidates_of_the_single_provider_of_an_api() {
        let rows = snapshot("proposal-rows");
        let draft = draft_of(&rows, &api("orders-api"), None, FLOOR);
        assert_eq!(url_evidence(&draft.proposal).path_candidates, ["/health"]);

        let mut entities = entities("proposal-rows");
        let mut second = entities
            .iter()
            .find(|entity| entity["metadata"]["name"] == "orders-api")
            .expect("the API")
            .clone();
        second["metadata"]["name"] = json!("status-api");
        second["spec"]["definition"] = json!(
            "openapi: 3.0.3\ninfo: {title: s, version: '1'}\npaths: {/status: {get: {responses: \
             {'200': {description: OK}}}}}\n"
        );
        second["relations"] = json!([
            {"type": "apiProvidedBy", "targetRef": component("orders")},
        ]);
        entities.push(second);
        let draft = draft_of(&snapshot_of(&entities), &api("orders-api"), None, FLOOR);
        assert_eq!(
            url_evidence(&draft.proposal).path_candidates,
            ["/health", "/status"]
        );
    }

    #[test]
    fn no_candidate_from_an_api_with_two_providers() {
        let mut entities = entities("workload-hints");
        for entity in &mut entities {
            if entity["metadata"]["name"] == "hub-api" {
                entity["relations"]
                    .as_array_mut()
                    .expect("relations")
                    .push(json!({"type": "apiProvidedBy", "targetRef": component("hub-name")}));
            }
        }
        let draft = draft_of(
            &snapshot_of(&entities),
            &component("hub-selector"),
            None,
            FLOOR,
        );
        assert!(url_evidence(&draft.proposal).path_candidates.is_empty());
    }

    #[test]
    fn no_provided_api() {
        let draft = draft_of(
            &snapshot("workload-hints"),
            &component("hub-name"),
            None,
            FLOOR,
        );
        let evidence = url_evidence(&draft.proposal);
        assert!(evidence.path_candidates.is_empty(), "{evidence:?}");
        assert!(
            evidence
                .reasoning
                .iter()
                .any(|text| text.starts_with("No path candidate is declared")),
            "{evidence:?}"
        );
    }

    #[test]
    fn token_cannot_be_sent() {
        for draft in every_draft() {
            let evidence = url_evidence(&draft.proposal);
            assert!(
                evidence.reasoning.iter().any(|text| text
                    == "A probe sends no header: an endpoint that needs a token cannot be probed."),
                "{evidence:?}"
            );
        }
    }

    /// The candidates are read from the dossier: each is a path it states.
    #[test]
    fn every_candidate_is_in_the_dossier_of_the_entity_observed() {
        let snapshot = snapshot("workload-hints");
        let analysis = analysis_with(&snapshot, |_| {});
        let hub = component("hub-selector");
        let dossier = dossier(&snapshot, &analysis, &hub, &DossierOptions::default())
            .unwrap_or_else(|error| panic!("{error}"));
        let surfaces = serde_json::to_string(&dossier.surfaces).expect("surfaces serialize");
        let draft = drafted(ask(&snapshot, &analysis, &hub, None));
        for path in &url_evidence(&draft.proposal).path_candidates {
            assert!(surfaces.contains(&format!("\"path\":\"{path}\"")), "{path}");
        }
    }
}

mod single_provider_api_draft_on_the_provider {
    use super::*;

    /// A `library` is no target and has no dossier. It is still the single declared provider:
    /// the draft is given, and its candidates are those of the API asked.
    #[test]
    fn a_single_provider_of_an_excluded_type_gives_a_draft() {
        let mut entities = entities("proposal-rows");
        for entity in &mut entities {
            if entity["metadata"]["name"] == "orders" {
                entity["spec"]["type"] = json!("library");
            }
        }
        let draft = draft_of(&snapshot_of(&entities), &api("orders-api"), None, FLOOR);
        let proposal = &draft.proposal;
        assert_eq!(proposal.origin.target_ref, api("orders-api"));
        assert_eq!(proposal.validation.probes[0].observes, component("orders"));
        assert_eq!(proposal.workload.selector.as_deref(), Some("app=orders"));
        assert_eq!(url_evidence(proposal).path_candidates, ["/health"]);
    }
}

mod inferred_and_missing_facts {
    use super::*;

    #[test]
    fn facts_no_catalog_holds() {
        for draft in every_draft() {
            let proposal = &draft.proposal;
            for field in [
                "workload.environment",
                "workload.kind",
                "workload.serviceAccount",
                PROBE_URL,
            ] {
                assert_eq!(entry(proposal, field).source, Source::Missing, "{field}");
            }
            assert!(proposal.safety.allowed_environments.is_empty());
        }
    }
}

mod origin_copied_from_the_dossier {
    use super::*;

    fn assert_no_fraction(value: &Value) {
        match value {
            Value::Number(number) => assert!(number.is_u64(), "{number}"),
            Value::Array(items) => items.iter().for_each(assert_no_fraction),
            Value::Object(members) => members.values().for_each(assert_no_fraction),
            _ => {}
        }
    }

    #[test]
    fn betweenness_as_text() {
        let draft = draft_of(
            &snapshot("bridge"),
            &component("l1"),
            Some(LabelId::TransitPoint),
            FLOOR,
        );
        let canonical = to_canonical_json(&draft.proposal).expect("a draft has a canonical form");
        assert_no_fraction(&serde_json::from_slice(&canonical).expect("JSON"));
    }

    #[test]
    fn thresholds_are_part_of_the_origin() {
        let hints = snapshot("workload-hints");
        let [default, lower] =
            [FLOOR, 4].map(|floor| draft_of(&hints, &component("hub-selector"), None, floor));
        assert_eq!(default.proposal.id, lower.proposal.id);
        assert_ne!(default.proposal.origin, lower.proposal.origin);
        assert_ne!(default.digest, lower.digest);
    }

    /// The contract holds no count beyond 2^53 - 1: no draft is given rather than one that
    /// cannot be read back.
    #[test]
    fn a_threshold_no_proposal_can_hold_is_an_invalid_request() {
        let hints = snapshot("workload-hints");
        let analysis = analysis_with(&hints, |t| t.fan_out_floor = u64::MAX);
        let error = answer(&hints, &analysis, &component("hub-selector"), None)
            .expect_err("no document holds this threshold");
        assert!(matches!(error, DecisionError::Proposal(_)), "{error:?}");
        assert!(!error.is_not_found());
    }
}

mod wording_of_generated_text {
    use super::*;

    /// Under every label, the ones no golden file holds included. A resource with a selector
    /// under a lower floor is among them.
    #[test]
    fn forbidden_words_on_every_draft() {
        let drafts = every_draft();
        let cache = resource("cache");
        assert!(drafts.iter().any(|d| d.proposal.origin.target_ref == cache));
        for draft in drafts {
            let text = draft.proposal.to_yaml().expect("a draft is written");
            let lower = text.to_lowercase();
            for word in [
                "redundant",
                "alternative path",
                "fallback",
                "proves",
                "proof",
            ] {
                assert!(!lower.contains(word), "{word}: {text}");
            }
            assert_eq!(
                lower.matches("redundancy").count(),
                text.matches("`runtime-redundancy`").count(),
                "{text}"
            );
            for (position, _) in text.match_indices("SPOF") {
                assert!(text[..position].ends_with("Potential "), "{text}");
            }
            if lower.contains("blast radius") {
                assert!(
                    lower.contains(", an upper bound over declared dependencies"),
                    "{text}"
                );
            }
        }
    }
}
