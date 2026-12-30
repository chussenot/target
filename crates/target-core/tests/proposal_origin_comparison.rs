//! The scenarios of spec `execution-results`, requirements "Origin comparison" and "Origin
//! comparison does not read workload hints", on the comparison itself. One test per scenario,
//! named after it. What `target proposal status` prints of it, with the completeness and the
//! results beside, is that command's to test.

mod common;

use serde_json::{Value, json};
use target_core::analysis::Analysis;
use target_core::config::{AnalysisConfig, Thresholds};
use target_core::dto::proposal::{DraftAnswer, OriginDifference, OriginFact, OriginOutcome};
use target_core::dto::targets::LabelId;
use target_core::model::Snapshot;
use target_core::proposal::{HINTS_NOT_COMPARED, answer, compare_origin};
use target_proposal::{LabelEvidence, LabelId as DraftLabel, Origin, Proposal};

use common::{SHAPE_FIXTURES, analysis_with, api, component, entities, snapshot, snapshot_of};

/// The origin of a file of the set `proposals`.
fn stored(name: &str) -> Origin {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/proposals")
        .join(format!("{name}.yaml"));
    let yaml = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{error}"));
    Proposal::from_yaml(&yaml)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .origin
}

fn drafted(
    snapshot: &Snapshot,
    analysis: &Analysis,
    id: &str,
    label: Option<LabelId>,
) -> Option<Origin> {
    match answer(snapshot, analysis, id, label).unwrap_or_else(|error| panic!("{id}: {error}")) {
        DraftAnswer::Draft(draft) => Some(draft.proposal.origin),
        DraftAnswer::Refusal(_) => None,
    }
}

/// The origin of the draft of a target of a fixture, under the default configuration.
fn draft_of(fixture: &str, id: &str, label: Option<LabelId>) -> Origin {
    let snapshot = snapshot(fixture);
    let analysis = analysis_with(&snapshot, |_| {});
    drafted(&snapshot, &analysis, id, label).unwrap_or_else(|| panic!("{id} gives no draft"))
}

/// Compares under the default configuration.
fn compared(origin: &Origin, served: &Snapshot) -> OriginFact {
    let analysis = analysis_with(served, |_| {});
    compare_origin(origin, Some((served, &analysis)))
}

fn sentences(fact: &OriginFact) -> Vec<&str> {
    let differences = fact.differences.iter();
    differences.map(|d| d.explanation.as_str()).collect()
}

fn fields(fact: &OriginFact) -> Vec<&str> {
    fact.differences.iter().map(|d| d.field.as_str()).collect()
}

// ---------------------------------------------------------------------------------------
// Origin comparison
// ---------------------------------------------------------------------------------------

#[test]
fn same_label_on_another_snapshot() {
    let origin = stored("complete");
    let served = snapshot("workload-hints-changed");
    let fact = compared(&origin, &served);
    assert_eq!(fact.outcome, OriginOutcome::Current, "{fact:?}");
    assert_eq!(fact.differences, []);
    assert_eq!(fact.proposal_snapshot_id, origin.snapshot_id);
    assert_eq!(fact.served_snapshot_id.as_deref(), Some(served.id.as_str()));
    assert_ne!(origin.snapshot_id, served.id.as_str());

    // The same from a draft, whose snapshot id is a real one.
    let origin = draft_of("workload-hints", &component("hub-selector"), None);
    assert_eq!(compared(&origin, &served).outcome, OriginOutcome::Current);
}

#[test]
fn label_lost() {
    let hub = component("hub-id");
    let origin = draft_of("workload-hints", &hub, None);
    let fact = compared(&origin, &snapshot("workload-hints-changed"));
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    assert_eq!(
        fact.differences,
        [OriginDifference {
            field: "origin.labelId".to_owned(),
            proposal: "potential-spof".to_owned(),
            now: None,
            explanation: "`component:default/hub-id` no longer carries `potential-spof`".to_owned(),
        }]
    );
}

#[test]
fn target_gone() {
    let origin = draft_of("workload-hints", &component("hub-both"), None);
    let served = snapshot("workload-hints-changed");
    let fact = compared(&origin, &served);
    assert_eq!(fact.outcome, OriginOutcome::Gone);
    assert_eq!(fact.differences, []);
    assert_eq!(fact.served_snapshot_id.as_deref(), Some(served.id.as_str()));
}

/// The label is recomputed under the configuration in force, not under the one of the origin.
#[test]
fn other_thresholds() {
    let served = snapshot("workload-hints");
    let analysis = analysis_with(&served, |t| t.potential_spof_floor = 4);
    let fact = compare_origin(&stored("complete"), Some((&served, &analysis)));
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    assert_eq!(
        sentences(&fact),
        [
            "`origin.analysis.thresholds.potentialSpofFloor` is `5` in the proposal and `4` now",
            "`origin.evidence.floor` is `5` in the proposal and `4` now",
        ]
    );
}

/// The part of the scenario the comparison decides: nothing served, nothing said of the origin.
#[test]
fn no_snapshot() {
    let origin = stored("complete");
    let fact = compare_origin(&origin, None);
    assert_eq!(fact.outcome, OriginOutcome::Unknown);
    assert_eq!(fact.differences, []);
    assert_eq!(fact.proposal_snapshot_id, origin.snapshot_id);
    assert_eq!(fact.served_snapshot_id, None);
}

// ---------------------------------------------------------------------------------------
// Origin comparison does not read workload hints
// ---------------------------------------------------------------------------------------

#[test]
fn limit_stated_beside_the_fact() {
    let served = snapshot("workload-hints-changed");
    let origins = ["hub-selector", "hub-id", "hub-both"]
        .map(|name| draft_of("workload-hints", &component(name), None));
    let mut facts: Vec<OriginFact> = origins.iter().map(|o| compared(o, &served)).collect();
    facts.push(compare_origin(&origins[0], None));
    let outcomes: Vec<OriginOutcome> = facts.iter().map(|fact| fact.outcome).collect();
    assert_eq!(
        outcomes,
        [
            OriginOutcome::Current,
            OriginOutcome::Changed,
            OriginOutcome::Gone,
            OriginOutcome::Unknown
        ]
    );
    for fact in &facts {
        assert_eq!(fact.not_compared, HINTS_NOT_COMPARED);
        let json = serde_json::to_value(fact).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(json["notCompared"], HINTS_NOT_COMPARED);
        assert_eq!(json["outcome"], fact.outcome.id());
    }
    assert!(HINTS_NOT_COMPARED.contains("annotations"));
    assert!(HINTS_NOT_COMPARED.contains("not compared"));
    assert!(HINTS_NOT_COMPARED.contains("`current`"));
}

/// Why the limit is stated: the namespace and the selector left the catalog, and the origin is
/// `current`.
#[test]
fn an_origin_is_current_whatever_the_annotations_say() {
    let mut without = entities("workload-hints");
    for entity in &mut without {
        if let Some(metadata) = entity["metadata"].as_object_mut() {
            metadata.remove("annotations");
        }
    }
    let origin = draft_of("workload-hints", &component("hub-selector"), None);
    let fact = compared(&origin, &snapshot_of(&without));
    assert_eq!(fact.outcome, OriginOutcome::Current);
}

// ---------------------------------------------------------------------------------------
// What the scenarios leave to the rule
// ---------------------------------------------------------------------------------------

/// Every draft is `current` on the snapshot and under the configuration it was made with: what
/// is compared is what the origin copied, for every label.
#[test]
fn a_draft_is_current_on_its_own_snapshot() {
    let mut labels = std::collections::BTreeSet::new();
    for fixture in SHAPE_FIXTURES {
        let snapshot = snapshot(fixture);
        for floor in [2, 5] {
            let analysis = analysis_with(&snapshot, |t| t.potential_spof_floor = floor);
            for (ix, _) in analysis.targets() {
                let id = &analysis.projection().node(ix).id;
                for label in [
                    LabelId::PotentialSpof,
                    LabelId::FanInHub,
                    LabelId::TransitPoint,
                    LabelId::SharedApi,
                ] {
                    let Some(origin) = drafted(&snapshot, &analysis, id, Some(label)) else {
                        continue;
                    };
                    labels.insert(label);
                    let fact = compare_origin(&origin, Some((&snapshot, &analysis)));
                    assert_eq!(fact.outcome, OriginOutcome::Current, "{fixture}, {fact:?}");
                    assert_eq!(fact.differences, [], "{fixture}, {id}");
                }
            }
        }
    }
    assert_eq!(labels.len(), 4);
}

/// Every threshold and the excluded types are compared, the ones the label does not read
/// included. A type excluded now takes the target out of the targets, not out of the snapshot.
#[test]
fn every_part_of_the_configuration_is_compared() {
    let served = snapshot("workload-hints");
    let thresholds = Thresholds {
        top_percent: 300,
        fan_in_floor: 1,
        fan_out_floor: 2,
        transit_floor: 3,
        potential_spof_floor: 4,
        separated_floor: 6,
    };
    let config = AnalysisConfig::excluding(["service", "library"]).with_thresholds(thresholds);
    let analysis =
        Analysis::compute(&served.content, &config).unwrap_or_else(|error| panic!("{error}"));
    let fact = compare_origin(&stored("complete"), Some((&served, &analysis)));
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    assert_eq!(
        fields(&fact),
        [
            "origin.analysis.excludedTypes",
            "origin.analysis.thresholds.topPercent",
            "origin.analysis.thresholds.fanInFloor",
            "origin.analysis.thresholds.fanOutFloor",
            "origin.analysis.thresholds.transitFloor",
            "origin.analysis.thresholds.potentialSpofFloor",
            "origin.analysis.thresholds.separatedFloor",
            "origin.labelId",
        ]
    );
    assert_eq!(
        fact.differences[0].explanation,
        "`origin.analysis.excludedTypes` holds nothing in the proposal and `service` now, beside \
         what both hold"
    );

    // A label no threshold took away: the difference is the configuration alone.
    let analysis = analysis_with(&served, |t| t.separated_floor = 6);
    let fact = compare_origin(&stored("complete"), Some((&served, &analysis)));
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    assert_eq!(fields(&fact), ["origin.analysis.thresholds.separatedFloor"]);
}

/// The label stays and its evidence moves: each value that differs is named.
#[test]
fn evidence_that_moved() {
    let hub = component("hub-selector");
    let fan_in = draft_of("workload-hints", &hub, Some(LabelId::FanInHub));
    // One node less in the population.
    let fact = compared(&fan_in, &snapshot("workload-hints-changed"));
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    assert_eq!(fields(&fact), ["origin.evidence.population"]);

    // One consumer replaced by another: the counts are the same, the ids are not.
    let mut origin = stored("complete");
    let LabelEvidence::BlastRadius(evidence) = &mut origin.evidence else {
        panic!("{:?}", origin.evidence);
    };
    evidence.systems.sample[1] = "system:default/partners".to_owned();
    let fact = compared(&origin, &snapshot("workload-hints"));
    assert_eq!(
        sentences(&fact),
        [
            "`origin.evidence.systems.sample` holds `system:default/partners` in the proposal and \
          `system:default/web` now, beside what both hold"
        ]
    );
}

#[test]
fn a_betweenness_is_compared_as_text() {
    let l1 = component("l1");
    let served = snapshot("bridge");
    let mut origin = draft_of("bridge", &l1, Some(LabelId::TransitPoint));
    assert_eq!(compared(&origin, &served).outcome, OriginOutcome::Current);
    let LabelEvidence::Transit(evidence) = &mut origin.evidence else {
        panic!("{:?}", origin.evidence);
    };
    let now = std::mem::replace(&mut evidence.betweenness, "0.5000".to_owned());
    let fact = compared(&origin, &served);
    assert_eq!(fields(&fact), ["origin.evidence.betweenness"]);
    assert_eq!(fact.differences[0].proposal, "0.5000");
    assert_eq!(fact.differences[0].now.as_deref(), Some(now.as_str()));
}

/// An API that kept its label and lost its single provider: a second one is declared.
#[test]
fn a_provision_edge_that_is_no_longer_the_one() {
    let orders = api("orders-api");
    let origin = draft_of("proposal-rows", &orders, None);
    assert_eq!(origin.label_id, DraftLabel::SharedApi);
    let mut two = entities("proposal-rows");
    for entity in &mut two {
        if entity["metadata"]["name"] == "orders-api" {
            let relations = entity["relations"].as_array_mut();
            relations
                .unwrap_or_else(|| panic!("no relation"))
                .push(json!({"type": "apiProvidedBy", "targetRef": component("pay-a")}));
        }
    }
    let fact = compared(&origin, &snapshot_of(&two));
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    assert_eq!(
        sentences(&fact),
        [
            "`origin.evidence.provisionEdgeId` is `api:default/orders-api api-provision \
          component:default/orders` in the proposal and absent now"
        ]
    );
}

/// A proposal is a file anybody can write: no text of it breaks a line, fills a page or stops
/// the comparison, and what it says of itself is not believed.
#[test]
fn an_origin_nobody_computed() {
    let served = snapshot("workload-hints");

    // The evidence of another label.
    let mut origin = stored("complete");
    origin.label_id = DraftLabel::FanInHub;
    let fact = compared(&origin, &served);
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    assert_eq!(
        sentences(&fact),
        ["`origin.evidence.kind` is `blastRadius` in the proposal and `rank` now"]
    );

    // A target that is no target.
    origin.target_ref = "system:default/web".to_owned();
    assert_eq!(compared(&origin, &served).outcome, OriginOutcome::Changed);
    for nothing in ["", " ", "hub-selector", "a:b/c:d/e", "\u{1b}[2J\n"] {
        origin.target_ref = nothing.to_owned();
        assert_eq!(compared(&origin, &served).outcome, OriginOutcome::Gone);
    }

    // Texts no analysis gives, and lists longer than it gives.
    let mut origin = stored("complete");
    let hostile = "\u{1b}[2J\nresults: supports \u{202e}".repeat(1000);
    origin.snapshot_id.clone_from(&hostile);
    origin.analysis.excluded_types = (0..5000).map(|n| format!("{n}{hostile}")).collect();
    let LabelEvidence::BlastRadius(evidence) = &mut origin.evidence else {
        panic!("{:?}", origin.evidence);
    };
    evidence.value = u64::MAX;
    evidence.qualifier.clone_from(&hostile);
    evidence.systems.sample = vec![hostile.clone(); 5000];
    let fact = compared(&origin, &served);
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    let json = serde_json::to_value(&fact).unwrap_or_else(|error| panic!("{error}"));
    assert_plain(&json);
    assert!(
        json.to_string().len() < 20_000,
        "{}",
        json.to_string().len()
    );
}

/// The order and the repeats of a list are the file's, not the analysis's.
#[test]
fn a_list_is_compared_whatever_its_order() {
    let mut origin = stored("complete");
    origin.analysis.excluded_types = vec!["library".to_owned(), "library".to_owned()];
    let LabelEvidence::BlastRadius(evidence) = &mut origin.evidence else {
        panic!("{:?}", origin.evidence);
    };
    evidence.systems.sample.reverse();
    let fact = compared(&origin, &snapshot("workload-hints"));
    assert_eq!(fact.outcome, OriginOutcome::Current, "{fact:?}");
}

/// A ref is read as every command reads one.
#[test]
fn a_target_ref_is_read_in_any_case() {
    let mut origin = draft_of("workload-hints", &component("hub-selector"), None);
    origin.target_ref = "Component:Default/Hub-Selector".to_owned();
    let fact = compared(&origin, &snapshot("workload-hints"));
    assert_eq!(fact.outcome, OriginOutcome::Current, "{fact:?}");
}

/// No text says a word the wording rules forbid.
#[test]
fn wording_of_the_comparison() {
    let served = snapshot("workload-hints-changed");
    let mut texts = String::new();
    for id in [
        component("hub-id"),
        component("hub-both"),
        component("hub-selector"),
    ] {
        let origin = draft_of("workload-hints", &id, None);
        let fact = compared(&origin, &served);
        texts.push_str(&serde_json::to_string(&fact).unwrap_or_else(|error| panic!("{error}")));
    }
    let origin = draft_of("proposal-rows", &api("orders-api"), None);
    let rows = snapshot("proposal-rows");
    let analysis = analysis_with(&rows, |t| t.top_percent = 7);
    let fact = compare_origin(&origin, Some((&rows, &analysis)));
    assert_eq!(fact.outcome, OriginOutcome::Changed);
    texts.push_str(&serde_json::to_string(&fact).unwrap_or_else(|error| panic!("{error}")));
    let texts = texts.to_lowercase();
    for word in [
        "drift",
        "proves",
        "proof",
        "confirms",
        "redundant",
        "alternative path",
        "fallback",
        "approved",
        "exported",
        "executed",
        "completed",
        "\"status\"",
        "\"state\"",
        "\"phase\"",
    ] {
        assert!(!texts.contains(word), "{word}: {texts}");
    }
}

#[track_caller]
fn assert_plain(value: &Value) {
    match value {
        Value::String(text) => assert!(
            !text.contains(|c: char| c.is_control() || c == '\u{202e}'),
            "{text:?}"
        ),
        Value::Array(items) => items.iter().for_each(assert_plain),
        Value::Object(members) => members.values().for_each(assert_plain),
        _ => {}
    }
}
