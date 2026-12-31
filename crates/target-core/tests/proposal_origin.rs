//! The scenarios of spec `proposal-generation`, requirement "Origin copied from the dossier".
//! One test per scenario, named after it. The scenarios that compare whole drafts, their id
//! and their digest, are held here to the part an origin decides.

mod common;

use std::collections::BTreeSet;

use serde_json::Value;
use target_core::analysis::Analysis;
use target_core::dossier::{DossierOptions, dossier};
use target_core::dto::dossier::Dossier;
use target_core::model::Snapshot;
use target_core::proposal::{OriginError, origin};
use target_proposal::canonical_json::to_canonical_json;
use target_proposal::{
    FaultKind, HypothesisKind, LabelEvidence, LabelId, Origin, Sample, proposal_id,
};

use common::{analysis_with, api, component, resource, snapshot};

fn whole_dossier(snapshot: &Snapshot, analysis: &Analysis, id: &str) -> Dossier {
    let options = DossierOptions {
        edge_limit: usize::MAX,
        ..DossierOptions::default()
    };
    dossier(snapshot, analysis, id, &options).unwrap_or_else(|error| panic!("{error}"))
}

/// The dossier of a target and its origin under a label.
fn made(fixture: &str, id: &str, label: LabelId, potential_spof_floor: u64) -> (Dossier, Origin) {
    let snapshot = snapshot(fixture);
    let analysis = analysis_with(&snapshot, |t| t.potential_spof_floor = potential_spof_floor);
    let dossier = whole_dossier(&snapshot, &analysis, id);
    let origin = origin(&dossier, label).unwrap_or_else(|error| panic!("{id}: {error}"));
    (dossier, origin)
}

fn sample(ids: &[&str]) -> Sample {
    Sample {
        total: ids.len() as u64,
        sample: ids.iter().map(|&id| id.to_owned()).collect(),
    }
}

/// Every string and every number of a document, as text.
fn leaves(value: &Value, into: &mut BTreeSet<String>) {
    match value {
        Value::Null => {}
        Value::Bool(value) => {
            into.insert(value.to_string());
        }
        Value::Number(number) => {
            into.insert(number.to_string());
        }
        Value::String(text) => {
            into.insert(text.clone());
        }
        Value::Array(items) => items.iter().for_each(|item| leaves(item, into)),
        Value::Object(members) => members.values().for_each(|member| leaves(member, into)),
    }
}

#[test]
fn origin_of_a_potential_spof_draft() {
    let hub = component("hub-selector");
    let (dossier, origin) = made("workload-hints", &hub, LabelId::PotentialSpof, 5);

    assert_eq!(origin.snapshot_id, snapshot("workload-hints").id.as_str());
    assert_eq!(origin.tool_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(origin.target_ref, hub);
    assert_eq!(origin.label_id, LabelId::PotentialSpof);
    assert_eq!(origin.analysis.excluded_types, ["library"]);
    let thresholds = &origin.analysis.thresholds;
    assert_eq!(thresholds.top_percent, 5);
    for floor in [
        thresholds.fan_in_floor,
        thresholds.fan_out_floor,
        thresholds.transit_floor,
        thresholds.potential_spof_floor,
        thresholds.separated_floor,
    ] {
        assert_eq!(floor, 5);
    }
    assert_eq!(origin.dossier.target_ref, hub);
    assert_eq!(origin.dossier.snapshot_id, origin.snapshot_id);

    let LabelEvidence::BlastRadius(evidence) = &origin.evidence else {
        panic!("{:?}", origin.evidence);
    };
    // Five consumers, and the API it alone provides.
    assert_eq!(evidence.value, 6);
    assert_eq!(evidence.value, dossier.impact.transitive.count);
    assert_eq!(evidence.qualifier, "upper bound over declared dependencies");
    assert_eq!(evidence.floor, 5);
    assert_eq!(
        evidence.systems,
        sample(&["system:default/mobile", "system:default/web"])
    );
    assert_eq!(
        evidence.owners,
        sample(&["group:default/team-mobile", "group:default/team-web"])
    );
    assert_eq!(evidence.through_multi_provider_api, sample(&[]));
}

/// The hand-written `complete` of the set `proposals` states the origin of `hub-selector`: all
/// of it but the snapshot, which is a placeholder there, and the tool version, which is the one
/// the file was written at, is what the fixture gives. A proposal keeps the version of the
/// tool that made it: a version bump changes no proposal and no digest.
#[test]
fn the_origin_the_proposal_files_state_is_the_one_of_the_fixture() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/proposals/complete-json.json");
    let json = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{error}"));
    let file: Value = serde_json::from_str(&json).unwrap_or_else(|error| panic!("{error}"));
    let (_, origin) = made(
        "workload-hints",
        &component("hub-selector"),
        LabelId::PotentialSpof,
        5,
    );
    let mut found = serde_json::to_value(&origin).unwrap_or_else(|error| panic!("{error}"));
    let placeholder = &file["origin"]["snapshotId"];
    found["snapshotId"] = placeholder.clone();
    found["dossier"]["snapshotId"] = placeholder.clone();
    found["toolVersion"] = file["origin"]["toolVersion"].clone();
    assert_eq!(found, file["origin"]);
}

#[test]
fn betweenness_as_text() {
    let (dossier, origin) = made("bridge", &component("l1"), LabelId::TransitPoint, 5);
    let LabelEvidence::Transit(evidence) = &origin.evidence else {
        panic!("{:?}", origin.evidence);
    };
    let printed = serde_json::to_string_pretty(&dossier).unwrap_or_else(|error| panic!("{error}"));
    for (member, text) in [
        ("betweenness", &evidence.betweenness),
        ("beforeNormalization", &evidence.before_normalization),
    ] {
        assert!(
            printed.contains(&format!("\"{member}\": {text},\n")),
            "{member}: {text}"
        );
    }
    let canonical = to_canonical_json(&origin).unwrap_or_else(|error| panic!("{error}"));
    let canonical: Value =
        serde_json::from_slice(&canonical).unwrap_or_else(|error| panic!("{error}"));
    assert_no_fraction(&canonical);
}

fn assert_no_fraction(value: &Value) {
    match value {
        Value::Number(number) => assert!(number.is_u64(), "{number}"),
        Value::Array(items) => items.iter().for_each(assert_no_fraction),
        Value::Object(members) => members.values().for_each(assert_no_fraction),
        _ => {}
    }
}

#[test]
fn thresholds_are_part_of_the_origin() {
    let hub = component("hub-selector");
    let (_, default) = made("workload-hints", &hub, LabelId::PotentialSpof, 5);
    let (_, lower) = made("workload-hints", &hub, LabelId::PotentialSpof, 4);
    assert_ne!(default, lower);
    assert_eq!(lower.analysis.thresholds.potential_spof_floor, 4);
    assert_eq!(default.snapshot_id, lower.snapshot_id);
    let id = |origin: &Origin| {
        proposal_id(
            &origin.target_ref,
            origin.label_id,
            HypothesisKind::ReplicaTolerance,
            FaultKind::PodDelete,
        )
    };
    assert_eq!(id(&default), id(&lower));
    // The id the hand-written proposal files hold.
    assert_eq!(id(&default), "tgt-hub-selector-97126965a5");
    // The digest of a draft covers its origin.
    let bytes = |origin: &Origin| to_canonical_json(origin).expect("an origin serializes");
    assert_ne!(bytes(&default), bytes(&lower));
}

/// Every value of an origin is one the JSON dossier of the same target states, for every label
/// that gives a draft.
#[test]
fn every_value_of_an_origin_is_in_the_json_dossier() {
    for (fixture, id, label, floor) in [
        (
            "workload-hints",
            component("hub-selector"),
            LabelId::PotentialSpof,
            5,
        ),
        (
            "workload-hints",
            component("hub-selector"),
            LabelId::FanInHub,
            5,
        ),
        ("bridge", component("l1"), LabelId::TransitPoint, 5),
        ("proposal-rows", api("orders-api"), LabelId::SharedApi, 5),
        (
            "proposal-rows",
            resource("cache"),
            LabelId::PotentialSpof,
            2,
        ),
    ] {
        let (dossier, origin) = made(fixture, &id, label, floor);
        let json = |value: Result<String, serde_json::Error>| -> Value {
            serde_json::from_str(&value.expect("a document serializes")).expect("JSON")
        };
        let mut stated = BTreeSet::new();
        leaves(&json(serde_json::to_string(&dossier)), &mut stated);
        let mut origin = json(serde_json::to_string(&origin));
        // The name of the variant is the contract's: every other value is copied.
        origin["evidence"]
            .as_object_mut()
            .expect("an object")
            .remove("kind");
        let mut copied = BTreeSet::new();
        leaves(&origin, &mut copied);
        let unknown: Vec<&String> = copied.difference(&stated).collect();
        assert!(unknown.is_empty(), "{id}, {label:?}: {unknown:?}");
    }
}

#[test]
fn the_shared_api_evidence_cites_the_provision_edge() {
    let (_, origin) = made("proposal-rows", &api("orders-api"), LabelId::SharedApi, 5);
    let LabelEvidence::Sharing(evidence) = &origin.evidence else {
        panic!("{:?}", origin.evidence);
    };
    assert_eq!(
        evidence.provision_edge_id,
        "api:default/orders-api api-provision component:default/orders"
    );
    assert_eq!(
        evidence.ids,
        sample(&["component:default/mobile", "component:default/web"])
    );
}

#[test]
fn an_origin_that_cannot_be_copied_is_an_error() {
    let snapshot = snapshot("proposal-rows");
    let analysis = analysis_with(&snapshot, |_| {});
    let orders_api = whole_dossier(&snapshot, &analysis, &api("orders-api"));
    assert_eq!(
        origin(&orders_api, LabelId::PotentialSpof),
        Err(OriginError::LabelNotCarried("potential-spof"))
    );
    // Two providers: no edge is the one to cite.
    let pay_api = whole_dossier(&snapshot, &analysis, &api("pay-api"));
    assert_eq!(
        origin(&pay_api, LabelId::SharedApi),
        Err(OriginError::NoProvisionEdge)
    );
    // A dossier whose lists were cut.
    let options = DossierOptions {
        edge_limit: 0,
        ..DossierOptions::default()
    };
    let cut = dossier(&snapshot, &analysis, &api("orders-api"), &options)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        origin(&cut, LabelId::SharedApi),
        Err(OriginError::NoProvisionEdge)
    );
    // `topPercent` has 8 bits in the contract and 32 in the core.
    let analysis = analysis_with(&snapshot, |t| t.top_percent = 256);
    let wide = whole_dossier(&snapshot, &analysis, &api("orders-api"));
    assert_eq!(
        origin(&wide, LabelId::SharedApi),
        Err(OriginError::TopPercent(256))
    );
}
