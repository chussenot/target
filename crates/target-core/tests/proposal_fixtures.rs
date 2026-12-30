//! The catalog fixtures of the change `experiment-proposals` under the analysis: the labels
//! its design states are the labels the analysis gives. Under the default configuration, the
//! whole label set of each is held by `label_fixtures.rs`; this file holds the readings with
//! another Potential SPOF floor, which no `expected.json` records.

mod common;

use target_core::analysis::Analysis;
use target_core::config::{AnalysisConfig, Thresholds};
use target_core::dto::targets::LabelId;

use common::{api, component, content, resource};

fn labels(fixture: &str, potential_spof_floor: u64, id: &str) -> Vec<LabelId> {
    let config = AnalysisConfig::default().with_thresholds(Thresholds {
        potential_spof_floor,
        ..Thresholds::default()
    });
    let analysis =
        Analysis::compute(&content(fixture), &config).unwrap_or_else(|error| panic!("{error}"));
    analysis
        .node_by_id(id)
        .unwrap_or_else(|| panic!("{id} is a target"))
        .labels
        .iter()
        .map(|label| label.id)
        .collect()
}

#[test]
fn proposal_rows_with_the_potential_spof_floor_set_to_2() {
    for name in ["orders-api", "pay-api", "orphan-api"] {
        assert_eq!(
            labels("proposal-rows", 2, &api(name)),
            [LabelId::PotentialSpof, LabelId::SharedApi],
            "{name}"
        );
    }
    for name in ["cache", "ledger"] {
        assert_eq!(
            labels("proposal-rows", 2, &resource(name)),
            [LabelId::PotentialSpof, LabelId::SharedResource],
            "{name}"
        );
    }
    for name in ["orders", "pay-a", "pay-b"] {
        assert_eq!(
            labels("proposal-rows", 2, &component(name)),
            [LabelId::PotentialSpof],
            "{name}"
        );
    }
}

#[test]
fn hub_selector_keeps_its_labels_with_the_potential_spof_floor_set_to_4() {
    assert_eq!(
        labels("workload-hints", 4, &component("hub-selector")),
        [LabelId::FanInHub, LabelId::PotentialSpof]
    );
}
