//! The targets document on small hand-made snapshots: the order, the filters, the platform
//! marking, the serialized form and the rendering of what the fixtures do not hold. The
//! scenarios of the spec run on the binary, in `crates/target-cli/tests/targets.rs`.

use std::collections::BTreeMap;

use super::*;
use crate::config::{AnalysisConfig, Thresholds};
use crate::dto::targets::{Evidence, Label};
use crate::model::{CATALOG_URL_FILE, Content, EdgeClass, Meta, SCHEMA_VERSION};
use crate::projection::tests::{edge, node};

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

fn snapshot(nodes: Vec<Node>, edges: &[(&str, &str)]) -> Snapshot {
    let content = Content {
        schema_version: SCHEMA_VERSION,
        nodes,
        edges: edges
            .iter()
            .map(|(source, target)| {
                edge(&component(source), EdgeClass::Technical, &component(target))
            })
            .collect(),
        definitions: BTreeMap::new(),
        findings: Vec::new(),
        kind_counts: BTreeMap::new(),
    };
    let meta = Meta {
        catalog_url: CATALOG_URL_FILE.to_owned(),
        ingested_at: "2026-01-01T00:00:00.000Z".to_owned(),
        tool_version: TOOL_VERSION.to_owned(),
        kinds_ingested: vec!["component".to_owned()],
        drift: false,
    };
    Snapshot::new(content, BTreeMap::new(), meta).expect("a valid content")
}

fn service(name: &str, system: Option<&str>, owner: Option<&str>) -> Node {
    let mut node = node(&component(name), Some("service"));
    node.system = system.map(|system| format!("system:default/{system}"));
    node.owner = owner.map(|owner| format!("group:default/{owner}"));
    node
}

/// `a → hub`, `b → hub`, `c → hub`, `hub → base`, in two systems and two teams, and a
/// library beside them.
fn catalog() -> Snapshot {
    snapshot(
        vec![
            service("a", Some("one"), Some("red")),
            service("b", Some("one"), Some("red")),
            service("c", Some("two"), Some("blue")),
            service("hub", Some("two"), Some("blue")),
            service("base", None, None),
            node(&component("lib"), Some("library")),
        ],
        &[("a", "hub"), ("b", "hub"), ("c", "hub"), ("hub", "base")],
    )
}

fn low() -> Thresholds {
    Thresholds {
        top_percent: 100,
        fan_in_floor: 1,
        fan_out_floor: 1,
        transit_floor: 1,
        potential_spof_floor: 1,
        separated_floor: 1,
    }
}

fn report_of(snapshot: &Snapshot, config: &AnalysisConfig, query: &TargetsQuery) -> TargetsReport {
    let analysis = Analysis::compute(&snapshot.content, config).expect("a projection");
    report(snapshot, &analysis, query)
}

fn refs(report: &TargetsReport) -> Vec<&str> {
    report
        .data
        .targets
        .iter()
        .map(|target| target.entity_ref.as_str())
        .collect()
}

#[test]
fn every_dimension_sorts_both_ways_with_ties_in_the_order_of_the_refs() {
    let snapshot = catalog();
    let config = AnalysisConfig::default();
    for dimension in Dimension::ALL {
        for descending in [true, false] {
            let query = TargetsQuery {
                sort: dimension,
                descending,
                ..TargetsQuery::default()
            };
            let report = report_of(&snapshot, &config, &query);
            assert_eq!(report.data.targets.len(), 5, "{dimension:?}");
            for pair in report.data.targets.windows(2) {
                let order = by_dimension(dimension, &pair[0], &pair[1]);
                let order = if descending { order.reverse() } else { order };
                assert!(
                    order == Ordering::Less
                        || (order == Ordering::Equal && pair[0].entity_ref < pair[1].entity_ref),
                    "{dimension:?}, descending {descending}"
                );
            }
        }
    }
    let by_default = report_of(&snapshot, &config, &TargetsQuery::default());
    assert_eq!(
        refs(&by_default),
        ["base", "hub", "a", "b", "c"].map(component)
    );
}

#[test]
fn the_query_is_stated_in_lower_case_sorted_and_once() {
    let query = TargetsQuery {
        kinds: vec!["Component".to_owned(), " component".to_owned()],
        systems: vec![
            "System:default/Two".to_owned(),
            "system:default/one".to_owned(),
        ],
        labels: vec![
            LabelId::TransitPoint,
            LabelId::CycleMember,
            LabelId::TransitPoint,
        ],
        ..TargetsQuery::default()
    };
    let report = report_of(&catalog(), &AnalysisConfig::default(), &query);
    assert_eq!(report.data.query.kinds, ["component"]);
    assert_eq!(
        report.data.query.systems,
        ["system:default/one", "system:default/two"]
    );
    assert_eq!(
        report.data.query.labels,
        [LabelId::CycleMember, LabelId::TransitPoint]
    );
}

#[test]
fn filters_combine_and_a_target_that_declares_nothing_passes_no_attribute_filter() {
    let snapshot = catalog();
    let config = AnalysisConfig::default();
    let with = |change: &dyn Fn(&mut TargetsQuery)| {
        let mut query = TargetsQuery::default();
        change(&mut query);
        report_of(&snapshot, &config, &query)
    };
    let two = with(&|query| query.systems = vec!["system:default/two".to_owned()]);
    assert_eq!(refs(&two), [component("hub"), component("c")]);
    let red_or_blue = with(&|query| {
        query.owners = vec![
            "group:default/red".to_owned(),
            "group:default/blue".to_owned(),
        ];
    });
    assert_eq!(red_or_blue.data.matched, 4);
    assert!(!refs(&red_or_blue).contains(&component("base").as_str()));
    let both = with(&|query| {
        query.systems = vec!["system:default/two".to_owned()];
        query.owners = vec!["group:default/red".to_owned()];
    });
    assert!(both.data.targets.is_empty());
    assert_eq!((both.data.matched, both.data.total), (0, 5));
    assert_eq!(both.data.excluded_nodes, 1);
}

#[test]
fn a_marked_entity_that_is_not_a_target_is_stated_and_marks_nothing() {
    let snapshot = catalog();
    let config = AnalysisConfig::default().with_platform_entities([
        "Component:default/Hub",
        "component:default/lib",
        "resource:default/nowhere",
    ]);
    let all = report_of(&snapshot, &config, &TargetsQuery::default());
    assert_eq!(all.data.platform.marked, 1);
    assert_eq!(
        all.data.platform.not_a_target,
        ["component:default/lib", "resource:default/nowhere"]
    );
    assert_eq!(
        all.analysis.platform_entities.as_deref(),
        Some(
            &[
                "component:default/hub".to_owned(),
                "component:default/lib".to_owned(),
                "resource:default/nowhere".to_owned()
            ][..]
        )
    );
    let marked: Vec<&str> = all
        .data
        .targets
        .iter()
        .filter(|target| target.platform)
        .map(|target| target.entity_ref.as_str())
        .collect();
    assert_eq!(marked, [component("hub")]);

    // A hidden marked target that another filter already left out is not counted twice.
    let hidden = report_of(
        &snapshot,
        &config,
        &TargetsQuery {
            systems: vec!["system:default/one".to_owned()],
            platform: PlatformFilter::Hide,
            ..TargetsQuery::default()
        },
    );
    assert_eq!(hidden.data.platform.filtered_out, 0);
    assert_eq!(hidden.data.matched, 2);
}

#[test]
fn the_document_survives_serialization_and_holds_no_float_but_a_betweenness() {
    let snapshot = catalog();
    let config = AnalysisConfig::default().with_thresholds(low());
    let report = report_of(&snapshot, &config, &TargetsQuery::default());
    let json = serde_json::to_string_pretty(&report).expect("JSON");
    let back: TargetsReport = serde_json::from_str(&json).expect("the same document");
    assert_eq!(back, report);
    assert_eq!(serde_json::to_string_pretty(&back).expect("JSON"), json);

    // Every label kind of the catalog went through.
    let carried: std::collections::BTreeSet<LabelId> = report
        .data
        .targets
        .iter()
        .flat_map(|target| target.labels.iter().map(|label| label.id))
        .collect();
    for label in [
        LabelId::ClusterCoupling,
        LabelId::FanInHub,
        LabelId::FanOutHub,
        LabelId::PotentialSpof,
        LabelId::TransitPoint,
    ] {
        assert!(carried.contains(&label), "{label:?}");
    }
    assert!(!report.data.edges.is_empty());

    fn floats(value: &serde_json::Value, path: &str, found: &mut Vec<String>) {
        match value {
            serde_json::Value::Number(number) if number.is_f64() => found.push(path.to_owned()),
            serde_json::Value::Object(map) => {
                for (key, value) in map {
                    floats(value, &format!("{path}/{key}"), found);
                }
            }
            serde_json::Value::Array(list) => {
                for value in list {
                    floats(value, path, found);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    floats(
        &serde_json::to_value(&report).expect("JSON"),
        "",
        &mut found,
    );
    assert!(!found.is_empty());
    for path in found {
        assert!(
            path.ends_with("/betweenness/value")
                || path.ends_with("/betweenness/beforeNormalization")
                || path.ends_with("/evidence/betweenness")
                || path.ends_with("/evidence/beforeNormalization"),
            "{path}"
        );
    }
}

#[test]
fn the_identifiers_and_the_display_texts_are_those_of_the_spec() {
    let expected = [
        ("cluster-coupling", "Cluster coupling"),
        ("cycle-member", "Cycle member"),
        ("fan-in-hub", "Fan-in hub"),
        ("fan-out-hub", "Fan-out hub"),
        ("potential-spof", "Potential SPOF"),
        ("shared-api", "Shared API"),
        ("shared-resource", "Shared resource"),
        ("transit-point", "Transit point"),
    ];
    let found: Vec<(&str, &str)> = LabelId::ALL
        .into_iter()
        .map(|label| (label.id(), label.display_text()))
        .collect();
    assert_eq!(found, expected);
    for label in LabelId::ALL {
        assert_eq!(LabelId::parse(label.id()), Some(label));
        assert_eq!(
            serde_json::to_value(label).expect("JSON"),
            serde_json::Value::String(label.id().to_owned())
        );
        assert_eq!(LabelId::parse(label.display_text()), None);
        assert_eq!(LabelId::parse(&label.id().to_uppercase()), None);
        // Sorted as their identifiers sort.
    }
    assert!(LabelId::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(
        LabelId::ALL
            .windows(2)
            .all(|pair| pair[0].id() < pair[1].id())
    );
    for dimension in Dimension::ALL {
        assert_eq!(Dimension::parse(dimension.id()), Some(dimension));
        assert_eq!(
            serde_json::to_value(dimension).expect("JSON"),
            serde_json::Value::String(dimension.id().to_owned())
        );
    }
    assert_eq!(Dimension::parse("score"), None);
}

#[test]
fn the_document_caps_rows_and_ids_and_says_how_many_it_leaves_out() {
    let snapshot = catalog();
    let config = AnalysisConfig::default().with_thresholds(low());
    let report = report_of(&snapshot, &config, &TargetsQuery::default());
    let whole = document(&report, 0).to_markdown();
    assert!(!whole.contains("not shown"));
    assert!(!whole.contains(" and 1 more"));
    let capped = document(&report, 2).to_markdown();
    assert!(capped.contains("3 more targets not shown (5 in total)"));
    // The three direct dependents of the hub: two shown, one counted.
    assert!(capped.contains("`component:default/a`, `component:default/b` and 1 more"));
    assert!(whole.contains("`component:default/a`, `component:default/b`, `component:default/c`"));
    // The counts are never cut.
    assert!(capped.contains("## Targets (5)"));
}

#[test]
fn catalog_text_stays_text_in_markdown() {
    // A type and an owner that try to be markup.
    let mut hostile = service("a", None, Some("red"));
    hostile.entity_type = Some("ser|vice".to_owned());
    hostile.owner = Some("group:default/[x](http://x)".to_owned());
    let snapshot = snapshot(
        vec![
            hostile,
            service("b", None, Some("blue")),
            service("c", None, None),
        ],
        &[("a", "c"), ("b", "c")],
    );
    let config = AnalysisConfig::excluding(["lib`rary|<b>"]).with_thresholds(low());
    let report = report_of(&snapshot, &config, &TargetsQuery::default());
    let markdown = document(&report, 0).to_markdown();
    // The excluded type is a code span fenced by more backticks than it holds.
    assert!(markdown.contains("``lib`rary|<b>`` (0 excluded)"));
    // The owner of the evidence is a code span: no link is made of it.
    assert!(markdown.contains("`group:default/[x](http://x)`"));
    let label: &Label = report.data.targets[0]
        .labels
        .iter()
        .find(|label| label.id == LabelId::PotentialSpof)
        .expect("c is required across two owners");
    match &label.evidence {
        Evidence::BlastRadius { owners, .. } => {
            assert_eq!(
                owners,
                &["group:default/[x](http://x)", "group:default/blue"]
            );
        }
        other => panic!("{other:?}"),
    }
}
