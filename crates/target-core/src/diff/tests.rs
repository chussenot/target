//! The diff as set arithmetic over two contents, on small models and on generated ones. The
//! scenarios of the spec run on the binary, in `crates/target-cli/tests/diff.rs`.

use std::collections::BTreeMap;

use super::*;
use crate::model::{CATALOG_URL_FILE, DefinitionFormat, EdgeClass, Meta, Operation, ParseStatus};
use crate::projection::tests::{Rng, SEEDS, attribute_edges, content, edge, generated, node};

fn snapshot(content: Content) -> Snapshot {
    let meta = Meta {
        catalog_url: CATALOG_URL_FILE.to_owned(),
        ingested_at: "2026-01-01T00:00:00.000Z".to_owned(),
        tool_version: TOOL_VERSION.to_owned(),
        kinds_ingested: vec!["component".to_owned()],
        drift: false,
    };
    Snapshot::new(content, BTreeMap::new(), meta).expect("a valid content")
}

fn definition(status: ParseStatus, operations: &[(&str, &str)]) -> ApiDefinition {
    ApiDefinition {
        sha256: "0".repeat(64),
        bytes: 10,
        format: DefinitionFormat::Openapi,
        status,
        reason: String::new(),
        operations: operations
            .iter()
            .map(|(method, path)| Operation::OpenApi {
                method: (*method).to_owned(),
                path: (*path).to_owned(),
            })
            .collect(),
    }
}

fn finding(kind: &str, subject: &str) -> Finding {
    Finding {
        kind: kind.to_owned(),
        subject: subject.to_owned(),
        detail: "detail".to_owned(),
    }
}

fn small() -> Content {
    let mut small = content(
        vec![
            node("component:default/a", Some("service")),
            node("component:default/b", Some("service")),
            node("api:default/x", Some("openapi")),
        ],
        vec![
            edge(
                "component:default/a",
                EdgeClass::Technical,
                "component:default/b",
            ),
            edge(
                "api:default/x",
                EdgeClass::ApiProvision,
                "component:default/b",
            ),
        ],
    );
    small.definitions.insert(
        "api:default/x".to_owned(),
        definition(ParseStatus::Parsed, &[("GET", "/x"), ("POST", "/x")]),
    );
    small
        .findings
        .push(finding("dangling", "component:default/a"));
    small.kind_counts.insert("component".to_owned(), 2);
    small.kind_counts.insert("api".to_owned(), 1);
    small
}

fn swapped(diff: &Diff) -> Diff {
    Diff {
        same_snapshot: diff.same_snapshot,
        schema_version: diff.schema_version.map(|version| SchemaVersionChange {
            from: version.to,
            to: version.from,
        }),
        nodes: RecordChanges {
            added: diff.nodes.removed.clone(),
            removed: diff.nodes.added.clone(),
            changed: diff.nodes.changed.clone(),
        },
        edges: RecordChanges {
            added: diff.edges.removed.clone(),
            removed: diff.edges.added.clone(),
            changed: diff.edges.changed.clone(),
        },
        definitions: RecordChanges {
            added: diff.definitions.removed.clone(),
            removed: diff.definitions.added.clone(),
            changed: diff.definitions.changed.clone(),
        },
        findings: FindingChanges {
            added: diff.findings.removed.clone(),
            removed: diff.findings.added.clone(),
        },
        kind_counts: diff
            .kind_counts
            .iter()
            .map(|change| KindCountChange {
                kind: change.kind.clone(),
                from: change.to,
                to: change.from,
            })
            .collect(),
    }
}

#[test]
fn a_content_compared_with_itself_gives_an_empty_diff() {
    let diff = compare(&small(), &small());
    assert!(diff.is_empty());
    let snapshot = snapshot(small());
    let report = report(&snapshot, &snapshot);
    assert!(report.data.same_snapshot);
    assert!(report.data.is_empty());
    assert_eq!(report.from, report.to);
}

#[test]
fn added_and_removed_records_are_set_differences_by_id() {
    let from = small();
    let mut to = small();
    to.nodes.push(node("component:default/c", Some("service")));
    to.edges.push(edge(
        "component:default/c",
        EdgeClass::Technical,
        "component:default/a",
    ));
    to.nodes.retain(|node| node.id != "api:default/x");
    to.edges.retain(|edge| edge.source != "api:default/x");
    to.definitions.clear();
    to.findings.clear();
    to.findings
        .push(finding("unknown-relation", "component:default/c"));
    to.kind_counts.insert("component".to_owned(), 3);
    to.kind_counts.remove("api");
    to.kind_counts.insert("location".to_owned(), 1);

    let diff = compare(&from, &to);
    assert_eq!(diff.nodes.added, ["component:default/c"]);
    assert_eq!(diff.nodes.removed, ["api:default/x"]);
    assert_eq!(
        diff.edges.added,
        ["component:default/c technical component:default/a"]
    );
    assert_eq!(
        diff.edges.removed,
        ["api:default/x api-provision component:default/b"]
    );
    assert_eq!(diff.definitions.removed, ["api:default/x"]);
    assert!(diff.definitions.added.is_empty());
    assert_eq!(
        diff.findings.added,
        [finding("unknown-relation", "component:default/c")]
    );
    assert_eq!(
        diff.findings.removed,
        [finding("dangling", "component:default/a")]
    );
    let counts: Vec<(&str, u64, u64)> = diff
        .kind_counts
        .iter()
        .map(|change| (change.kind.as_str(), change.from, change.to))
        .collect();
    assert_eq!(
        counts,
        [("api", 1, 0), ("component", 2, 3), ("location", 0, 1)]
    );
    assert!(diff.nodes.changed.is_empty() && diff.edges.changed.is_empty());

    // Arguments swapped: added and removed are exchanged, and nothing else moves.
    assert_eq!(compare(&to, &from), swapped(&diff));
}

#[test]
fn a_changed_record_names_the_fields_that_differ() {
    let from = small();
    let mut to = small();
    for node in &mut to.nodes {
        if node.id == "component:default/a" {
            node.owner = Some("group:default/other".to_owned());
            node.title = Some("A".to_owned());
            node.tags = vec!["x".to_owned()];
        }
    }
    for edge in &mut to.edges {
        if edge.class == EdgeClass::Technical {
            edge.declared = vec!["dependencyOf".to_owned(), "dependsOn".to_owned()];
            edge.declared_by = "component:default/b".to_owned();
        }
    }
    to.definitions.insert(
        "api:default/x".to_owned(),
        ApiDefinition {
            sha256: "1".repeat(64),
            ..definition(ParseStatus::Partial, &[("GET", "/x")])
        },
    );

    let diff = compare(&from, &to);
    let changed = |changes: &RecordChanges| -> Vec<(String, Vec<String>)> {
        changes
            .changed
            .iter()
            .map(|record| (record.id.clone(), record.fields.clone()))
            .collect()
    };
    assert_eq!(
        changed(&diff.nodes),
        [(
            "component:default/a".to_owned(),
            ["title", "owner", "tags"].map(str::to_owned).to_vec()
        )]
    );
    assert_eq!(
        changed(&diff.edges),
        [(
            "component:default/a technical component:default/b".to_owned(),
            ["declared", "declaredBy"].map(str::to_owned).to_vec()
        )]
    );
    assert_eq!(
        changed(&diff.definitions),
        [(
            "api:default/x".to_owned(),
            ["sha256", "status", "operations"]
                .map(str::to_owned)
                .to_vec()
        )]
    );
    for changes in [&diff.nodes, &diff.edges, &diff.definitions] {
        assert!(changes.added.is_empty() && changes.removed.is_empty());
    }
    assert!(diff.findings.is_empty() && diff.kind_counts.is_empty());
}

#[test]
fn the_order_of_a_set_like_array_is_no_difference() {
    let mut from = small();
    let mut to = small();
    from.nodes[0].tags = vec!["a".to_owned(), "b".to_owned()];
    to.nodes[0].tags = vec!["b".to_owned(), "a".to_owned(), "a".to_owned()];
    to.nodes.reverse();
    to.edges.reverse();
    if let Some(definition) = to.definitions.get_mut("api:default/x") {
        definition.operations.reverse();
    }
    assert!(compare(&from, &to).is_empty());
}

#[test]
fn a_schema_version_and_a_count_alone_are_reported() {
    let from = small();
    let mut to = small();
    to.schema_version += 1;
    to.kind_counts.insert("location".to_owned(), 4);
    let diff = compare(&from, &to);
    assert!(!diff.is_empty());
    assert_eq!(
        diff.schema_version,
        Some(SchemaVersionChange {
            from: from.schema_version,
            to: from.schema_version + 1
        })
    );
    assert_eq!(diff.kind_counts.len(), 1);
    assert!(diff.nodes.is_empty() && diff.edges.is_empty());
}

/// On generated catalogs: the diff is empty exactly when the ids are equal, every list is
/// sorted, and each id of a list is where the list says it is.
#[test]
fn the_diff_is_empty_exactly_when_the_ids_are_equal() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let mut first = generated(&mut rng);
        let attributes = attribute_edges(&mut rng, &first);
        first.edges.extend(attributes);
        let mut second = first.clone();
        // Some records go, some change, some arrive.
        second.nodes.retain(|_| !rng.chance(10));
        second.edges.retain(|_| !rng.chance(10));
        for node in &mut second.nodes {
            if rng.chance(10) {
                node.lifecycle = Some("deprecated".to_owned());
            }
        }
        if rng.chance(50) {
            second.nodes.push(node("component:default/zz-new", None));
        }
        let (a, b) = (snapshot(first), snapshot(second));
        let report = report(&a, &b);
        let diff = &report.data;
        assert_eq!(diff.is_empty(), a.id == b.id, "seed {seed}");
        assert_eq!(diff.same_snapshot, a.id == b.id, "seed {seed}");

        let ids_a: BTreeSet<&str> = a
            .content
            .nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect();
        let ids_b: BTreeSet<&str> = b
            .content
            .nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect();
        let added: Vec<&str> = ids_b.difference(&ids_a).copied().collect();
        let removed: Vec<&str> = ids_a.difference(&ids_b).copied().collect();
        assert_eq!(diff.nodes.added, added, "seed {seed}");
        assert_eq!(diff.nodes.removed, removed, "seed {seed}");
        for record in &diff.nodes.changed {
            assert!(ids_a.contains(record.id.as_str()) && ids_b.contains(record.id.as_str()));
            assert_eq!(record.fields, ["lifecycle"], "seed {seed}");
        }
        assert!(diff.edges.added.is_empty(), "seed {seed}");
        assert!(diff.edges.removed.is_sorted(), "seed {seed}");
        assert_eq!(
            diff.edges.removed.len(),
            a.content.edges.len() - b.content.edges.len(),
            "seed {seed}"
        );
        assert_eq!(compare(&b.content, &a.content), swapped_ignoring_same(diff));
    }
}

fn swapped_ignoring_same(diff: &Diff) -> Diff {
    Diff {
        same_snapshot: false,
        ..swapped(diff)
    }
}

#[test]
fn the_rendering_holds_the_counts_and_caps_the_lists() {
    let from = small();
    let mut to = small();
    to.nodes.push(node("component:default/c", None));
    to.nodes.push(node("component:default/d", None));
    to.nodes[0].title = Some("<b>bold</b> | [link](http://x)".to_owned());
    let report = report(&snapshot(from), &snapshot(to));
    let whole = document(&report, 0).to_markdown();
    assert!(whole.contains("| Nodes | 2 | 0 | 1 |"), "{whole}");
    assert!(whole.contains("### Added (2)"));
    assert!(whole.contains("- `component:default/c`"));
    assert!(whole.contains(": title"));
    assert!(!whole.contains("not shown"));
    // A title is never printed: a diff names ids and fields.
    assert!(!whole.contains("<b>"));
    let capped = document(&report, 1).to_markdown();
    assert!(capped.contains("1 more not shown (2 in total)"));
    assert!(capped.contains("### Added (2)"));
}
