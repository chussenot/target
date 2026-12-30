//! The scenarios of spec `proposal-generation` on what a draft reads from the Kubernetes
//! annotations of an entity, on the nine hubs of `workload-hints`. One test per scenario,
//! named after it, in a module named after its requirement.

mod common;

use std::collections::BTreeMap;

use serde_json::json;
use target_core::model::Snapshot;
use target_core::proposal::{WorkloadHints, workload_hints};
use target_proposal::{Annotation, ResolutionEntry, Source};

use common::{SHAPE_FIXTURES, component, entities, snapshot, snapshot_of};

const SELECTOR: &str = "backstage.io/kubernetes-label-selector";
const ID: &str = "backstage.io/kubernetes-id";
const NAMESPACE: &str = "backstage.io/kubernetes-namespace";
const CLUSTER: &str = "backstage.io/kubernetes-cluster";

fn hints(hub: &str) -> WorkloadHints {
    workload_hints(&snapshot("workload-hints"), &component(hub))
}

fn entry<'a>(hints: &'a WorkloadHints, field: &str) -> &'a ResolutionEntry {
    hints
        .resolution
        .iter()
        .find(|entry| entry.field == format!("workload.{field}"))
        .unwrap_or_else(|| panic!("{field} has an entry"))
}

fn annotation(entry: &ResolutionEntry) -> Option<(&str, &str)> {
    entry
        .evidence
        .as_ref()?
        .annotation
        .as_ref()
        .map(|Annotation { key, text }| (key.as_str(), text.as_str()))
}

fn reasoning(entry: &ResolutionEntry) -> String {
    entry
        .evidence
        .as_ref()
        .map(|evidence| evidence.reasoning.join(" "))
        .unwrap_or_default()
}

/// The value and its entry: declared by `rule` from the annotation `key`, which holds `text`.
#[track_caller]
fn assert_declared(entry: &ResolutionEntry, rule: &str, key: &str, text: &str) {
    assert_eq!(entry.source, Source::Declared);
    assert_eq!(entry.rule.as_deref(), Some(rule));
    assert_eq!(annotation(entry), Some((key, text)));
    assert_eq!(entry.suggestion, None);
}

/// A snapshot of one component `one` that carries these annotations.
fn annotated(annotations: &serde_json::Value) -> Snapshot {
    snapshot_of(&[json!({
        "apiVersion": "backstage.io/v1alpha1",
        "kind": "Component",
        "metadata": {"name": "One", "namespace": "default", "annotations": annotations},
        "spec": {"type": "service"},
        "relations": [],
    })])
}

mod workload_hints_by_a_fixed_rule_table {
    use super::*;

    #[test]
    fn selector_and_namespace_declared() {
        let hints = hints("hub-selector");
        assert_eq!(hints.workload.selector.as_deref(), Some("app=hub-selector"));
        assert_eq!(hints.workload.namespace.as_deref(), Some("shop"));
        assert_declared(
            entry(&hints, "selector"),
            "backstage-kubernetes/label-selector",
            SELECTOR,
            "app=hub-selector",
        );
        assert_declared(
            entry(&hints, "namespace"),
            "backstage-kubernetes/namespace",
            NAMESPACE,
            "shop",
        );
    }

    #[test]
    fn selector_from_the_id_annotation() {
        let hints = hints("hub-id");
        assert_eq!(
            hints.workload.selector.as_deref(),
            Some("backstage.io/kubernetes-id=hub-id-workload")
        );
        assert_declared(
            entry(&hints, "selector"),
            "backstage-kubernetes/id",
            ID,
            "hub-id-workload",
        );
        assert_eq!(hints.workload.namespace, None);
        assert_eq!(entry(&hints, "namespace").source, Source::Missing);
    }

    #[test]
    fn both_selector_annotations() {
        let hints = hints("hub-both");
        assert_eq!(hints.workload.selector.as_deref(), Some("app=hub-both"));
        let entry = entry(&hints, "selector");
        assert_declared(
            entry,
            "backstage-kubernetes/label-selector",
            SELECTOR,
            "app=hub-both",
        );
        assert!(
            reasoning(entry).contains(&format!("`{ID}` is ignored")),
            "{}",
            reasoning(entry)
        );
    }

    #[test]
    fn selector_the_export_cannot_express() {
        for (hub, selector) in [
            ("hub-set", "app in (hub-set, hub-set-canary)"),
            ("hub-multi", "app=hub-multi,tier=web"),
        ] {
            let hints = hints(hub);
            assert_eq!(hints.workload.selector.as_deref(), Some(selector));
            let entry = entry(&hints, "selector");
            assert_declared(
                entry,
                "backstage-kubernetes/label-selector",
                SELECTOR,
                selector,
            );
            assert!(
                reasoning(entry).contains("The Litmus export takes one equality requirement only"),
                "{hub}: {}",
                reasoning(entry)
            );
        }
        // And nothing of it where the export takes the selector.
        for hub in ["hub-selector", "hub-id"] {
            assert_eq!(reasoning(entry(&hints(hub), "selector")), "", "{hub}");
        }
    }
}

mod inferred_and_missing_facts {
    use super::*;

    #[test]
    fn entity_name_is_a_suggestion() {
        let hints = hints("hub-name");
        assert_eq!(hints.workload.selector, None);
        let selector = entry(&hints, "selector");
        assert_eq!(selector.source, Source::Inferred);
        assert_eq!(
            selector.rule.as_deref(),
            Some("backstage-kubernetes/entity-name")
        );
        assert_eq!(
            selector.suggestion.as_deref(),
            Some("backstage.io/kubernetes-id=hub-name")
        );
        assert_ne!(reasoning(selector), "");
        assert_eq!(hints.workload.namespace, None);
        let namespace = entry(&hints, "namespace");
        assert_eq!(namespace.source, Source::Missing);
        assert_eq!(namespace.suggestion, None);
    }

    #[test]
    fn empty_annotations() {
        let hints = hints("hub-empty");
        assert_eq!(hints.workload.selector, None);
        let selector = entry(&hints, "selector");
        assert_eq!(selector.source, Source::Inferred);
        assert_eq!(
            selector.suggestion.as_deref(),
            Some("backstage.io/kubernetes-id=hub-empty")
        );
        assert_eq!(hints.workload.namespace, None);
        assert_eq!(entry(&hints, "namespace").source, Source::Missing);
    }

    #[test]
    fn text_that_is_not_a_selector() {
        let hints = hints("hub-invalid");
        assert_eq!(hints.workload.selector, None);
        let selector = entry(&hints, "selector");
        assert_eq!(selector.source, Source::Missing);
        assert_eq!(annotation(selector), Some((SELECTOR, "app=hub invalid!")));
        assert_eq!(selector.suggestion, None);
        assert!(
            reasoning(selector).contains("not a valid label selector"),
            "{}",
            reasoning(selector)
        );
    }

    #[test]
    fn cluster_annotation() {
        let hints = hints("hub-cluster");
        assert_eq!(hints.workload.environment, None);
        let environment = entry(&hints, "environment");
        assert_eq!(environment.source, Source::Missing);
        assert_eq!(
            environment.rule.as_deref(),
            Some("backstage-kubernetes/cluster-not-environment")
        );
        assert_eq!(annotation(environment), Some((CLUSTER, "prd-eu")));
        // The other annotations are read as on any hub.
        assert_eq!(hints.workload.selector.as_deref(), Some("app=hub-cluster"));
        assert_eq!(hints.workload.namespace.as_deref(), Some("shop"));
    }

    /// Of the facts no catalog holds, the probe URL and the allowed environments belong to the
    /// whole draft: here, the environment, the workload kind and the service account of every
    /// node of every shape.
    #[test]
    fn facts_no_catalog_holds() {
        for fixture in SHAPE_FIXTURES {
            let snapshot = snapshot(fixture);
            for node in &snapshot.content.nodes {
                let hints = workload_hints(&snapshot, &node.id);
                let context = format!("{fixture}, {}", node.id);
                assert_eq!(hints.workload.environment, None, "{context}");
                assert_eq!(hints.workload.kind, None, "{context}");
                assert_eq!(hints.workload.service_account, None, "{context}");
                for field in ["environment", "kind", "serviceAccount"] {
                    let entry = entry(&hints, field);
                    assert_eq!(entry.source, Source::Missing, "{context}, {field}");
                    assert_eq!(entry.suggestion, None, "{context}, {field}");
                }
            }
        }
    }
}

#[test]
fn every_fact_of_the_workload_has_one_entry_in_the_order_of_the_contract() {
    let fields: Vec<String> = hints("hub-selector")
        .resolution
        .into_iter()
        .map(|entry| entry.field)
        .collect();
    assert_eq!(
        fields,
        [
            "workload.environment",
            "workload.namespace",
            "workload.kind",
            "workload.selector",
            "workload.serviceAccount",
        ]
    );
}

/// A snapshot made from a canonical graph file holds no raw entity (ADR 0024).
#[test]
fn a_snapshot_from_a_canonical_graph_file_gives_every_hint_missing() {
    let mut snapshot = snapshot("workload-hints");
    snapshot.raw = BTreeMap::new();
    for hub in ["hub-selector", "hub-id", "hub-name", "hub-cluster"] {
        let hints = workload_hints(&snapshot, &component(hub));
        assert_eq!(hints.workload.selector, None, "{hub}");
        assert_eq!(hints.workload.namespace, None, "{hub}");
        for entry in &hints.resolution {
            assert_eq!(entry.source, Source::Missing, "{hub}: {entry:?}");
            assert_eq!(entry.suggestion, None, "{hub}: {entry:?}");
            assert_eq!(annotation(entry), None, "{hub}: {entry:?}");
        }
        assert!(
            reasoning(entry(&hints, "selector")).contains("holds no catalog entity"),
            "{hub}"
        );
    }
}

#[test]
fn an_id_that_no_label_holds_gives_no_selector() {
    let hints = workload_hints(
        &annotated(&json!({ID: "two words"})),
        "component:default/one",
    );
    assert_eq!(hints.workload.selector, None);
    let selector = entry(&hints, "selector");
    assert_eq!(selector.source, Source::Missing);
    assert_eq!(annotation(selector), Some((ID, "two words")));
}

/// An invalid selector is what Backstage would send: the id does not take its place.
#[test]
fn an_invalid_selector_beside_an_id_gives_no_selector() {
    let hints = workload_hints(
        &annotated(&json!({ID: "one", SELECTOR: "app=a b"})),
        "component:default/one",
    );
    assert_eq!(hints.workload.selector, None);
    let selector = entry(&hints, "selector");
    assert_eq!(selector.source, Source::Missing);
    assert_eq!(annotation(selector), Some((SELECTOR, "app=a b")));
    assert!(reasoning(selector).contains("is ignored"));
}

#[test]
fn the_suggestion_keeps_the_case_of_the_name() {
    for annotations in [
        json!({}),
        json!(null),
        json!({SELECTOR: 3, NAMESPACE: null}),
    ] {
        let hints = workload_hints(&annotated(&annotations), "component:default/one");
        assert_eq!(
            entry(&hints, "selector").suggestion.as_deref(),
            Some("backstage.io/kubernetes-id=One"),
            "{annotations}"
        );
        assert_eq!(entry(&hints, "namespace").source, Source::Missing);
    }
}

/// The table of annotations is in the fixture alone: a new hub would not go unread.
#[test]
fn every_hub_of_the_fixture_is_read_by_a_test() {
    let hubs = entities("workload-hints")
        .iter()
        .filter_map(|entity| entity["metadata"]["name"].as_str().map(str::to_owned))
        .filter(|name| name.starts_with("hub-") && name != "hub-api")
        .count();
    assert_eq!(hubs, 9);
}
