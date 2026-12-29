//! The targets document on small hand-made snapshots: the order, the filters, the platform
//! marking, the serialized form and the rendering of what the fixtures do not hold. The
//! scenarios of the spec run on the binary, in `crates/target-cli/tests/targets.rs`.

use std::collections::BTreeMap;

use super::*;
use crate::config::{AnalysisConfig, Thresholds};
use crate::dto::targets::{Evidence, FacetValue, Label, SAMPLE_SIZE};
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
            assert_eq!(owners.total, 2);
            assert_eq!(
                owners.sample,
                ["group:default/[x](http://x)", "group:default/blue"]
            );
        }
        other => panic!("{other:?}"),
    }
}

/// A seeded catalog of `nodes` services and `edges` declared dependencies that holds one
/// cycle of exactly `ring` members: the ring is the `ring` smallest ids, and every other
/// edge goes from a node to one of a smaller id, so nothing else closes a cycle. Systems
/// and owners are spread over the nodes.
fn large(seed: u64, nodes: usize, edges: usize, ring: usize) -> Snapshot {
    use crate::projection::tests::Rng;

    let mut rng = Rng(seed);
    let name = |position: usize| format!("n{position:05}");
    let services: Vec<Node> = (0..nodes)
        .map(|position| {
            let system = format!("s{:02}", rng.below(50));
            let owner = format!("g{:02}", rng.below(40));
            service(&name(position), Some(&system), Some(&owner))
        })
        .collect();
    let mut pairs: std::collections::BTreeSet<(usize, usize)> = (0..ring)
        .map(|position| (position, (position + 1) % ring))
        .collect();
    while pairs.len() < edges {
        let source = 1 + rng.below(nodes - 1);
        pairs.insert((source, rng.below(source)));
    }
    let names: Vec<(String, String)> = pairs
        .into_iter()
        .map(|(source, target)| (name(source), name(target)))
        .collect();
    let pairs: Vec<(&str, &str)> = names
        .iter()
        .map(|(source, target)| (source.as_str(), target.as_str()))
        .collect();
    snapshot(services, &pairs)
}

/// Bead 2.13: the document grows with the snapshot, not with its square. Before the groups
/// were listed once, this catalog gave hundreds of megabytes: every member of the cycle
/// repeated every member.
#[test]
fn the_document_of_a_large_cycle_grows_linearly_with_the_snapshot() {
    const NODES: usize = 10_000;
    const EDGES: usize = 40_000;
    const RING: usize = 2_500;
    /// The bytes of indented JSON the document may spend per node and per edge of the
    /// snapshot: 548 were measured, most of them the row of a target.
    const BYTES_PER_ELEMENT: usize = 800;

    let snapshot = large(13, NODES, EDGES, RING);
    let pool = rayon::ThreadPoolBuilder::new().build().expect("a pool");
    let analysis = Analysis::compute_in(&snapshot.content, &AnalysisConfig::default(), &pool)
        .expect("a projection");
    let cycles = analysis.structure().cycles();
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].members.len(), RING);

    let report = report(&snapshot, &analysis, &TargetsQuery::default());
    assert_eq!(report.data.targets.len(), NODES);
    // As `target targets --format json` prints it.
    let json = serde_json::to_string_pretty(&report).expect("JSON");
    println!(
        "targets JSON of {NODES} nodes and {EDGES} edges: {} bytes ({} compact)",
        json.len(),
        serde_json::to_string(&report).expect("JSON").len()
    );
    // The cycle is listed once, and no evidence repeats a member.
    assert_eq!(
        report
            .data
            .groups
            .iter()
            .filter(|group| group.size == 2_500)
            .count(),
        1
    );
    // An evidence is bounded, whatever the size of what it supports.
    let longest = report
        .data
        .targets
        .iter()
        .flat_map(|target| &target.labels)
        .chain(report.data.edges.iter().flat_map(|edge| &edge.labels))
        .map(|label| serde_json::to_string(&label.evidence).expect("JSON").len())
        .max()
        .expect("a label");
    assert!(longest < 2_048, "an evidence of {longest} bytes");
    assert!(json.len() < 50 * 1024 * 1024, "{} bytes", json.len());
    assert!(
        json.len() <= BYTES_PER_ELEMENT * (NODES + EDGES),
        "{} bytes for {} nodes and edges",
        json.len(),
        NODES + EDGES
    );
}

/// `x → y → z → x` with `in → x`, and a hub with twelve dependents in thirteen systems.
fn cycle_and_hub() -> Snapshot {
    let mut nodes = vec![
        service("x", None, None),
        service("y", None, None),
        service("z", None, None),
        service("in", None, None),
        service("hub", None, None),
    ];
    let mut edges = vec![("x", "y"), ("y", "z"), ("z", "x"), ("in", "x")];
    let leaves: Vec<String> = (0..12)
        .map(|position| format!("leaf{position:02}"))
        .collect();
    for leaf in &leaves {
        nodes.push(service(leaf, Some(leaf), Some("red")));
        edges.push((leaf, "hub"));
    }
    snapshot(nodes, &edges)
}

#[test]
fn a_group_is_listed_once_and_the_evidence_names_it() {
    let snapshot = cycle_and_hub();
    let report = report_of(
        &snapshot,
        &AnalysisConfig::default(),
        &TargetsQuery::default(),
    );
    let groups = &report.data.groups;
    // The cycle, and the island the hub couples: by id.
    assert_eq!(
        groups
            .iter()
            .map(|group| group.id.as_str())
            .collect::<Vec<_>>(),
        ["cycle:component:default/x", "island:component:default/hub"]
    );
    let cycle = &groups[0];
    assert_eq!(cycle.kind, GroupKind::Cycle);
    assert_eq!(cycle.size, 3);
    assert_eq!(cycle.members, ["x", "y", "z"].map(component));
    assert_eq!(cycle.through_multi_provider_api, Some(false));
    let island = &groups[1];
    assert_eq!(island.kind, GroupKind::Island);
    assert_eq!(island.size, 13);
    assert_eq!(island.members.len(), 13);
    assert_eq!(island.through_multi_provider_api, None);

    // Every member names the group and holds no member.
    for member in ["x", "y", "z"] {
        let target = report
            .data
            .targets
            .iter()
            .find(|target| target.entity_ref == component(member))
            .expect("a target");
        assert_eq!(
            target.labels[0].evidence,
            Evidence::Cycle {
                group: cycle.id.clone(),
                size: 3,
                excluded_type_members: 0,
                through_multi_provider_api: false,
            }
        );
    }
    // In the rows, a member is named by its own row and by no evidence.
    let rows = serde_json::to_string(&report.data.targets).expect("JSON");
    assert_eq!(rows.matches("\"component:default/y\"").count(), 1);

    // A filter that keeps no label naming the cycle leaves the cycle out.
    let hubs = report_of(
        &snapshot,
        &AnalysisConfig::default(),
        &TargetsQuery {
            labels: vec![LabelId::FanInHub],
            ..TargetsQuery::default()
        },
    );
    assert_eq!(refs(&hubs), [component("hub")]);
    // The hub that is kept still names its island, by its other label.
    assert_eq!(hubs.data.groups, std::slice::from_ref(island));
}

#[test]
fn a_sample_states_the_total_and_never_reads_as_complete() {
    let snapshot = cycle_and_hub();
    let report = report_of(
        &snapshot,
        &AnalysisConfig::default(),
        &TargetsQuery::default(),
    );
    let hub = &report.data.targets[0];
    assert_eq!(hub.entity_ref, component("hub"));
    let Evidence::Rank { value, ids, .. } = &hub.labels[1].evidence else {
        panic!("{:?}", hub.labels);
    };
    assert_eq!(hub.labels[1].id, LabelId::FanInHub);
    assert_eq!((*value, ids.total), (12, 12));
    assert_eq!(ids.sample.len(), SAMPLE_SIZE);
    assert!(!ids.is_complete());
    assert_eq!(ids.sample[0], component("leaf00"));
    assert_eq!(ids.sample[9], component("leaf09"));
    let Evidence::BlastRadius {
        systems, owners, ..
    } = &hub.labels[2].evidence
    else {
        panic!("{:?}", hub.labels);
    };
    assert_eq!((systems.total, systems.sample.len()), (12, SAMPLE_SIZE));
    assert_eq!((owners.total, owners.is_complete()), (1, true));

    // The rendering counts what the sample leaves out, and caps the members of a group.
    let whole = document(&report, 0).to_markdown();
    assert!(
        whole.contains("`component:default/leaf09` and 2 more"),
        "{whole}"
    );
    assert!(whole.contains("12 declared systems ("));
    assert!(whole.contains("`system:default/leaf09` and 2 more"));
    assert!(whole.contains("`component:default/hub`, `component:default/leaf00`"));
    let capped = document(&report, 2).to_markdown();
    assert!(capped.contains("`component:default/leaf00`, `component:default/leaf01` and 10 more"));
    assert!(capped.contains(
        "`cycle:component:default/x`: declared dependencies form a cycle of 3 nodes: \
         `component:default/x`, `component:default/y` and 1 more"
    ));
    assert!(capped.contains("## Cycles and islands named by the evidence (2)"));
}

fn facet(values: &[(&str, u64)]) -> Vec<FacetValue> {
    values
        .iter()
        .map(|&(value, count)| FacetValue {
            value: value.to_owned(),
            count,
        })
        .collect()
}

#[test]
fn the_facets_count_every_target_once_and_no_excluded_node() {
    let snapshot = catalog();
    let config = AnalysisConfig::default();
    let analysis = Analysis::compute(&snapshot.content, &config).expect("a projection");
    let facets = analysis.facets();
    // The library is of an excluded type: no target, in no count.
    assert_eq!(facets.kind, facet(&[("component", 5)]));
    assert_eq!(
        facets.system,
        facet(&[("system:default/one", 2), ("system:default/two", 2)])
    );
    // No system of this catalog declares a domain, and `base` declares no owner.
    assert_eq!(facets.domain, facet(&[]));
    assert_eq!(
        facets.owner,
        facet(&[("group:default/blue", 2), ("group:default/red", 2)])
    );

    // The labels: in the order of the identifiers, with the tally of each, none at zero.
    let config = AnalysisConfig {
        thresholds: low(),
        ..AnalysisConfig::default()
    };
    let analysis = Analysis::compute(&snapshot.content, &config).expect("a projection");
    let expected: Vec<FacetValue> = LabelId::ALL
        .into_iter()
        .map(|label| FacetValue {
            value: label.id().to_owned(),
            count: count(analysis.tally(label).nodes),
        })
        .filter(|value| value.count > 0)
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(analysis.facets().label, expected);
}

#[test]
fn a_page_holds_its_rows_their_groups_as_samples_and_the_facets_whatever_the_filter() {
    let snapshot = cycle_and_hub();
    let config = AnalysisConfig::default();
    let analysis = Analysis::compute(&snapshot.content, &config).expect("a projection");
    let whole = report(&snapshot, &analysis, &TargetsQuery::default());
    let rows = whole.data.targets.len();
    assert!(rows > 2);
    assert!(!whole.data.groups.is_empty());

    let mut paged = Vec::new();
    for offset in 0..rows {
        let one = page(whole.clone(), &analysis, offset, 1);
        assert_eq!(one.data.targets, whole.data.targets[offset..=offset]);
        assert_eq!(one.data.next_cursor, None);
        assert_eq!(&one.data.facets, analysis.facets());
        assert_eq!(one.data.matched, whole.data.matched);
        // The groups of the page: the ones the labels of its row name.
        let named: Vec<&str> = one.data.targets[0]
            .labels
            .iter()
            .filter_map(|label| match &label.evidence {
                Evidence::Cycle { group, .. } => Some(group.as_str()),
                Evidence::Separation { island, .. } => Some(island.as_str()),
                _ => None,
            })
            .collect();
        for group in &one.data.groups {
            assert!(named.contains(&group.id.as_str()), "{}", group.id);
            let listed = whole
                .data
                .groups
                .iter()
                .find(|listed| listed.id == group.id)
                .expect("a group of the document");
            assert_eq!(group.size, listed.size);
            assert_eq!(group.members, Sample::of(listed.members.clone()));
        }
        assert_eq!(one.data.groups.len(), {
            let mut ids = named.clone();
            ids.sort_unstable();
            ids.dedup();
            ids.len()
        });
        paged.extend(one.data.targets);
    }
    assert_eq!(paged, whole.data.targets);
    // Past the end: no row, no group.
    let past = page(whole.clone(), &analysis, rows, 5);
    assert!(past.data.targets.is_empty() && past.data.groups.is_empty());

    // A filter changes the rows and never the facets.
    let filtered = report(
        &snapshot,
        &analysis,
        &TargetsQuery {
            q: Some("hub".to_owned()),
            ..TargetsQuery::default()
        },
    );
    assert!(filtered.data.matched < whole.data.matched);
    assert_eq!(
        &page(filtered, &analysis, 0, 50).data.facets,
        analysis.facets()
    );
}
