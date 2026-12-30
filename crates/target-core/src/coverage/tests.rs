use std::collections::BTreeMap;

use super::*;
use crate::document::{Block, Line, Span};
use crate::model::{
    ApiDefinition, CATALOG_URL_FILE, Finding, Meta, SCHEMA_VERSION, SOURCE_BACKSTAGE,
};

fn node(id: &str, entity_type: Option<&str>, owner: Option<&str>, system: Option<&str>) -> Node {
    let (kind, rest) = id.split_once(':').expect("a ref");
    let (namespace, name) = rest.split_once('/').expect("a ref");
    Node {
        id: id.to_owned(),
        kind: kind.to_owned(),
        entity_type: entity_type.map(str::to_owned),
        name: name.to_owned(),
        namespace: namespace.to_owned(),
        title: None,
        owner: owner.map(str::to_owned),
        system: system.map(str::to_owned),
        domain: None,
        lifecycle: None,
        tags: Vec::new(),
        source: SOURCE_BACKSTAGE.to_owned(),
    }
}

fn edge(source: &str, class: EdgeClass, target: &str, declared: &str) -> Edge {
    Edge::new(
        source,
        class,
        target,
        vec![declared.to_owned()],
        source,
        SOURCE_BACKSTAGE,
    )
}

fn snapshot(nodes: Vec<Node>, edges: Vec<Edge>, findings: Vec<Finding>) -> Snapshot {
    let mut kind_counts: BTreeMap<String, u64> = BTreeMap::new();
    for node in &nodes {
        *kind_counts.entry(node.kind.clone()).or_default() += 1;
    }
    let content = Content {
        schema_version: SCHEMA_VERSION,
        nodes,
        edges,
        definitions: BTreeMap::new(),
        findings,
        kind_counts,
    };
    let meta = Meta {
        catalog_url: CATALOG_URL_FILE.to_owned(),
        ingested_at: "2026-01-01T00:00:00.000Z".to_owned(),
        tool_version: TOOL_VERSION.to_owned(),
        kinds_ingested: vec!["api".to_owned(), "component".to_owned()],
        drift: false,
    };
    Snapshot::new(content, BTreeMap::new(), meta).expect("a valid content")
}

/// Three services in a chain, a library, and an API with two providers.
fn small() -> Snapshot {
    let team = Some("group:default/team");
    let system = Some("system:default/shop");
    snapshot(
        vec![
            node("component:default/a", Some("service"), team, system),
            node("component:default/b", Some("service"), team, None),
            node("component:default/c", Some("service"), None, system),
            node("component:default/lib", Some("library"), team, system),
            node("api:default/api", Some("openapi"), team, system),
        ],
        vec![
            edge(
                "component:default/a",
                EdgeClass::Technical,
                "component:default/b",
                "dependsOn",
            ),
            edge(
                "component:default/a",
                EdgeClass::Technical,
                "component:default/lib",
                "dependsOn",
            ),
            edge(
                "api:default/api",
                EdgeClass::ApiProvision,
                "component:default/a",
                "providesApi",
            ),
            edge(
                "api:default/api",
                EdgeClass::ApiProvision,
                "component:default/b",
                "providesApi",
            ),
            edge(
                "component:default/c",
                EdgeClass::Technical,
                "component:default/c",
                "dependsOn",
            ),
        ],
        vec![Finding {
            kind: finding::UNDECODABLE_ENTITY.to_owned(),
            subject: "component:default/broken".to_owned(),
            detail: finding::NOT_DECODED.to_owned(),
        }],
    )
}

fn refs(entities: &[EntityRef]) -> Vec<&str> {
    entities
        .iter()
        .map(|entity| entity.entity_ref.as_str())
        .collect()
}

fn flat(line: &Line) -> String {
    line.iter()
        .map(|span| match span {
            Span::Text(value) | Span::Catalog(value) => value.as_str(),
        })
        .collect()
}

/// Every line of a document, as plain text.
fn lines(document: &crate::document::Document) -> Vec<String> {
    let mut lines = Vec::new();
    for block in &document.blocks {
        match block {
            Block::Heading { line, .. } | Block::Paragraph(line) => lines.push(flat(line)),
            Block::Facts(facts) => {
                lines.extend(
                    facts
                        .iter()
                        .map(|(name, value)| format!("{name}: {}", flat(value))),
                );
            }
            Block::Table { rows, .. } => lines.extend(
                rows.iter()
                    .map(|row| row.iter().map(flat).collect::<Vec<_>>().join(" | ")),
            ),
            Block::List(items) => lines.extend(items.iter().map(flat)),
        }
    }
    lines
}

#[test]
fn shares_leave_excluded_types_and_self_relations_out() {
    let report = report(&small(), &AnalysisConfig::default());
    let edges = &report.data.dependency_edges;
    assert_eq!(edges.components_in_scope, 3);
    assert_eq!(refs(&edges.with_outgoing.entities), ["component:default/a"]);
    assert_eq!((edges.with_outgoing.count, edges.with_outgoing.of), (1, 3));
    assert_eq!(
        refs(&edges.with_incoming.entities),
        ["component:default/a", "component:default/b"]
    );
    // `c` depends on itself only: no dependency edge counts for it.
    assert_eq!(
        refs(&edges.components_without_edge.entities),
        ["component:default/c"]
    );
    assert_eq!(
        report.analysis.excluded_counts,
        BTreeMap::from([("library".to_owned(), 1)])
    );
    assert_eq!(
        refs(&report.data.type_filter[0].entities),
        ["component:default/lib"]
    );
}

#[test]
fn a_zero_denominator_is_not_applicable() {
    let report = report(&small(), &AnalysisConfig::excluding(["library", "service"]));
    let edges = &report.data.dependency_edges;
    assert_eq!(edges.components_in_scope, 0);
    for share in [&edges.with_outgoing, &edges.with_incoming] {
        assert!(!share.applicable);
        assert_eq!((share.count, share.of), (0, 0));
    }
    let lines = lines(&document(&report, 0));
    let shares: Vec<&String> = lines
        .iter()
        .filter(|line| line.starts_with("Components with at least one"))
        .collect();
    assert_eq!(shares.len(), 2);
    for line in shares {
        assert!(
            line.ends_with("| not applicable (no component in scope)"),
            "{line}"
        );
        assert!(!line.contains('%'), "{line}");
    }
}

#[test]
fn a_share_is_printed_over_its_denominator() {
    assert_eq!(document::share_text(1, 3), "1 of 3 (33.3%)");
    assert_eq!(document::share_text(2, 3), "2 of 3 (66.7%)");
    assert_eq!(document::share_text(0, 4), "0 of 4 (0.0%)");
    assert_eq!(document::share_text(4, 4), "4 of 4 (100.0%)");
    assert_eq!(
        document::share_text(0, 0),
        "not applicable (no component in scope)"
    );
}

#[test]
fn an_excluded_type_that_matches_nothing_shows_zero() {
    let report = report(&small(), &AnalysisConfig::excluding(["website"]));
    assert_eq!(report.analysis.excluded_types, ["website"]);
    assert_eq!(report.data.type_filter.len(), 1);
    assert_eq!(report.data.type_filter[0].count, 0);
    assert_eq!(report.data.dependency_edges.components_in_scope, 4);
}

#[test]
fn an_api_without_a_definition_record_is_counted_apart() {
    let report = report(&small(), &AnalysisConfig::default());
    let definitions = &report.data.apis.definitions;
    let total: u64 = definitions.by_status.iter().map(|row| row.count).sum();
    assert_eq!(total, report.data.apis.count);
    assert_eq!(definitions.by_status.len(), 9);
    assert_eq!(
        definitions.by_status.last().map(|row| row.name.as_str()),
        Some(STATUS_NOT_RECORDED)
    );
    assert_eq!(definitions.not_usable.count, 1);

    // With a record, the eight statuses of the model and no other row.
    let mut with_record = small();
    with_record.content.definitions.insert(
        "api:default/api".to_owned(),
        ApiDefinition {
            sha256: "0".repeat(64),
            bytes: 0,
            format: DefinitionFormat::Unknown,
            status: ParseStatus::Missing,
            reason: "no definition is declared".to_owned(),
            operations: Vec::new(),
        },
    );
    let report = super::report(&with_record, &AnalysisConfig::default());
    let names: Vec<&str> = report
        .data
        .apis
        .definitions
        .by_status
        .iter()
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "parsed",
            "partial",
            "no-operations",
            "unresolved-placeholder",
            "unsupported-format",
            "invalid",
            "limit-exceeded",
            "missing"
        ]
    );
    assert_eq!(
        report.data.apis.definitions.not_usable.apis[0].reason,
        "no definition is declared"
    );
}

#[test]
fn every_measure_adds_up_by_owner_and_by_system() {
    let report = report(&small(), &AnalysisConfig::default());
    let breakdown = &report.data.breakdown;
    assert!(breakdown.measures.len() > 20);
    for groups in [&breakdown.by_owner, &breakdown.by_system] {
        for measure in &breakdown.measures {
            let sum: u64 = groups
                .iter()
                .map(|group| group.counts.get(&measure.id).copied().unwrap_or(0))
                .sum();
            assert_eq!(sum, measure.overall, "{}", measure.id);
        }
        // No zero is stored, and no count of a measure that does not exist.
        for group in groups {
            for (id, count) in &group.counts {
                assert!(*count > 0, "{id}");
                assert!(breakdown.measures.iter().any(|measure| &measure.id == id));
            }
        }
    }
    let memberships: Vec<(Membership, Option<&str>)> = breakdown
        .by_owner
        .iter()
        .map(|group| (group.membership, group.group_ref.as_deref()))
        .collect();
    assert_eq!(
        memberships,
        [
            (Membership::Declared, Some("group:default/team")),
            (Membership::NoneDeclared, None),
            (Membership::OutsideSnapshot, None),
        ]
    );
    // The subject of the finding is no entity of the snapshot: its owner is not known.
    assert_eq!(
        breakdown.by_owner[2].counts,
        BTreeMap::from([("findings.undecodable-entity".to_owned(), 1)])
    );
}

#[test]
fn every_known_finding_kind_is_shown_even_with_no_finding() {
    let report = report(&small(), &AnalysisConfig::default());
    let kinds: Vec<(&str, u64)> = report
        .data
        .findings
        .iter()
        .map(|kind| (kind.kind.as_str(), kind.count))
        .collect();
    assert_eq!(kinds.len(), FINDING_KINDS.len());
    for (kind, count) in kinds {
        assert_eq!(
            count,
            u64::from(kind == finding::UNDECODABLE_ENTITY),
            "{kind}"
        );
    }
    let dangling = &report.data.findings[0];
    assert_eq!(dangling.kind, finding::DANGLING);
    assert!(
        dangling
            .note
            .as_deref()
            .is_some_and(|note| note.contains("may have failed catalog processing"))
    );
}

#[test]
fn a_multi_provider_api_is_worded_as_declared_and_ambiguous() {
    let report = report(&small(), &AnalysisConfig::default());
    let several = &report.data.apis.with_several_providers;
    assert_eq!(several.count, 1);
    assert_eq!(
        several.apis[0].providers,
        ["component:default/a", "component:default/b"]
    );
    let text = lines(&document(&report, 0)).join("\n").to_lowercase();
    assert!(text.contains("apis declared with several providers (1)"));
    assert!(text.contains("ambiguous"));
    for word in ["redundan", "alternative", "fallback"] {
        assert!(!text.contains(word), "{word}");
    }
}

#[test]
fn a_list_is_capped_and_says_how_many_it_holds() {
    let report = report(&small(), &AnalysisConfig::default());
    assert_eq!(report.data.attributes.without_system.count, 1);
    let all = lines(&document(&report, 0));
    assert!(!all.iter().any(|line| line.contains("more not shown")));

    // A table is never cut: only lists are.
    let capped = lines(&document(&report, 1));
    assert!(
        capped
            .iter()
            .any(|line| line.starts_with("component | 4 | 4"))
    );

    let report = super::report(
        &snapshot(
            vec![
                node("component:default/a", None, None, None),
                node("component:default/b", None, None, None),
                node("component:default/c", None, None, None),
            ],
            Vec::new(),
            Vec::new(),
        ),
        &AnalysisConfig::default(),
    );
    let capped = lines(&document(&report, 2));
    let heading = capped
        .iter()
        .position(|line| line == "Components with no dependency edge (3)")
        .expect("the heading states the total");
    assert_eq!(
        capped[heading + 1..heading + 4],
        [
            "component:default/a",
            "component:default/b",
            "1 more not shown (3 in total). The JSON document lists them all."
        ]
    );
}

#[test]
fn the_report_does_not_depend_on_the_order_of_the_input() {
    let first = small();
    let mut content = first.content.clone();
    content.nodes.reverse();
    content.edges.reverse();
    let second =
        Snapshot::new(content, BTreeMap::new(), first.meta.clone()).expect("a valid content");
    let config = AnalysisConfig::default();
    let json = |snapshot: &Snapshot| {
        serde_json::to_string_pretty(&report(snapshot, &config)).expect("the report serializes")
    };
    assert_eq!(json(&first), json(&second));
    assert_eq!(
        document(&report(&first, &config), DEFAULT_LIST_LIMIT),
        document(&report(&second, &config), DEFAULT_LIST_LIMIT)
    );
}

#[test]
fn the_report_survives_a_round_trip_through_json() {
    let report = report(&small(), &AnalysisConfig::default());
    let json = serde_json::to_string(&report).expect("the report serializes");
    let read: CoverageReport = serde_json::from_str(&json).expect("the report parses");
    assert_eq!(read, report);
}
