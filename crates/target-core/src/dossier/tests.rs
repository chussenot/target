//! The properties of a dossier on generated catalogs, and the corners the fixtures do not
//! hold. The scenarios of the spec run on the binary, in
//! `crates/target-cli/tests/dossier.rs`.
//!
//! The catalogs come from the seeded generator of the projection tests. What a dossier
//! counts is held to its definition read the slow way, from the projection.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::config::{AnalysisConfig, Thresholds};
use crate::model::{CATALOG_URL_FILE, Content, Meta};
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

/// A generated snapshot with declared systems and owners, and ownership and containment
/// edges beside its dependencies.
fn generated_snapshot(rng: &mut Rng) -> Snapshot {
    let mut content = generated(rng);
    for node in &mut content.nodes {
        if rng.chance(70) {
            node.system = Some(format!("system:default/s{}", rng.below(3)));
        }
        if rng.chance(70) {
            node.owner = Some(format!("group:default/g{}", rng.below(3)));
        }
    }
    let attributes = attribute_edges(rng, &content);
    content.edges.extend(attributes);
    snapshot(content)
}

fn low() -> AnalysisConfig {
    AnalysisConfig::default().with_thresholds(Thresholds {
        top_percent: 100,
        fan_in_floor: 1,
        fan_out_floor: 1,
        transit_floor: 1,
        potential_spof_floor: 1,
        separated_floor: 1,
    })
}

fn analyse(snapshot: &Snapshot, config: &AnalysisConfig) -> Analysis {
    Analysis::compute(&snapshot.content, config).expect("a projection")
}

fn made(snapshot: &Snapshot, analysis: &Analysis, entity_ref: &str) -> Dossier {
    dossier(snapshot, analysis, entity_ref, &DossierOptions::default()).expect("a target")
}

/// The unmasked nodes reached from `from` along `next`, masked nodes crossed: the slow way.
fn reached(
    projection: &Projection,
    from: NodeIx,
    next: impl Fn(NodeIx) -> Vec<NodeIx>,
) -> Vec<String> {
    let mut seen = BTreeSet::from([from]);
    let mut queue = vec![from];
    while let Some(at) = queue.pop() {
        for neighbour in next(at) {
            if seen.insert(neighbour) {
                queue.push(neighbour);
            }
        }
    }
    seen.remove(&from);
    seen.into_iter()
        .filter(|&ix| !projection.is_masked(ix))
        .map(|ix| projection.node(ix).id.clone())
        .collect()
}

fn refs(entities: &Entities) -> Vec<String> {
    entities
        .entities
        .iter()
        .map(|entity| entity.entity_ref.clone())
        .collect()
}

fn assert_ids(ids: &Ids, what: &str) {
    assert_eq!(ids.count, count(ids.ids.len()), "{what}");
    assert!(ids.ids.windows(2).all(|pair| pair[0] < pair[1]), "{what}");
}

#[test]
fn every_unmasked_node_has_a_dossier_and_its_counts_are_the_slow_ones() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let snapshot = generated_snapshot(&mut rng);
        let analysis = analyse(&snapshot, &low());
        let projection = analysis.projection();
        for ix in projection.node_indices() {
            let id = projection.node(ix).id.clone();
            let result = dossier(&snapshot, &analysis, &id, &DossierOptions::default());
            if projection.is_masked(ix) {
                assert!(
                    matches!(result, Err(DossierError::ExcludedType { .. })),
                    "seed {seed}, {id}"
                );
                continue;
            }
            let made = result.expect("an unmasked node is a target");
            let context = format!("seed {seed}, {id}");

            // Impact and exposure: the two closures, masked nodes crossed and not counted.
            let dependents = reached(projection, ix, |at| projection.dependents(at).collect());
            let requirements = reached(projection, ix, |at| projection.requirements(at).collect());
            assert_eq!(refs(&made.impact.transitive), dependents, "{context}");
            assert_eq!(made.impact.transitive.count, count(dependents.len()));
            assert_eq!(refs(&made.exposure.transitive), requirements, "{context}");
            assert_eq!(made.exposure.transitive.count, count(requirements.len()));

            // The breakdowns count the transitive dependents, each once.
            let by_kind: u64 = made.impact.by_kind.values().sum();
            assert_eq!(by_kind, made.impact.transitive.count, "{context}");
            let by_system: u64 = made.impact.by_system.values().sum();
            assert_eq!(
                by_system + made.impact.undeclared_system,
                made.impact.transitive.count,
                "{context}"
            );
            let by_owner: u64 = made.impact.by_owner.values().sum();
            assert_eq!(
                by_owner + made.impact.undeclared_owner,
                made.impact.transitive.count,
                "{context}"
            );
            let systems: Vec<String> = made.impact.by_system.keys().cloned().collect();
            assert_eq!(made.impact.systems.ids, systems, "{context}");
            let owners: Vec<String> = made.impact.by_owner.keys().cloned().collect();
            assert_eq!(made.impact.owners.ids, owners, "{context}");

            // Direct and through an excluded type never overlap, and both are transitive.
            for ids in [
                &made.impact.direct,
                &made.impact.via_excluded_type,
                &made.impact.systems,
                &made.impact.domains,
                &made.impact.owners,
                &made.impact.through_excluded_type,
                &made.exposure.direct,
                &made.exposure.via_excluded_type,
                &made.exposure.shared_resources,
                &made.exposure.through_excluded_type,
            ] {
                assert_ids(ids, &context);
            }
            for direct in &made.impact.direct.ids {
                assert!(!made.impact.via_excluded_type.ids.contains(direct));
                assert!(dependents.contains(direct), "{context}");
            }
            for crossed in &made.impact.through_excluded_type.ids {
                let crossed = projection.index_of(crossed).expect("a node");
                assert!(projection.is_masked(crossed), "{context}");
            }

            // Why: the labels of the analysis, no other, each with whole lists.
            let labels = &analysis.node(ix).expect("unmasked").labels;
            assert_eq!(made.why.len(), labels.len(), "{context}");
            for (why, label) in made.why.iter().zip(labels) {
                assert_eq!(&why.label, label, "{context}");
                assert_ids(&why.supporting.nodes, &context);
                match &label.evidence {
                    Evidence::Rank { value, .. } => {
                        assert_eq!(why.supporting.nodes.count, *value, "{context}");
                    }
                    Evidence::BlastRadius { value, .. } => {
                        assert_eq!(why.supporting.nodes.count, *value, "{context}");
                        assert_eq!(why.supporting.nodes.ids, dependents, "{context}");
                    }
                    Evidence::Cycle { size, .. } => {
                        assert_eq!(why.supporting.nodes.count, *size, "{context}");
                        assert!(why.supporting.nodes.ids.contains(&id), "{context}");
                    }
                    Evidence::Sharing {
                        ids,
                        systems,
                        owners,
                    } => {
                        assert_eq!(why.supporting.nodes.count, ids.total, "{context}");
                        assert_eq!(why.supporting.systems.count, systems.total, "{context}");
                        assert_eq!(why.supporting.owners.count, owners.total, "{context}");
                    }
                    Evidence::Transit { .. } | Evidence::Separation { .. } => {
                        assert_eq!(why.supporting, Supporting::default(), "{context}");
                    }
                }
            }

            // Edges: every pair at the node, the first of them by betweenness then id.
            let touching = projection.incoming(ix).len() + projection.outgoing(ix).len();
            assert_eq!(made.surfaces.edges.total, count(touching), "{context}");
            assert_eq!(
                made.surfaces.edges.listed.len(),
                touching.min(DEFAULT_EDGE_LIMIT),
                "{context}"
            );
            for pair in made.surfaces.edges.listed.windows(2) {
                let (first, second) = (&pair[0], &pair[1]);
                assert!(
                    first.betweenness.value > second.betweenness.value
                        || (first.betweenness.value == second.betweenness.value
                            && first.edge_ids < second.edge_ids),
                    "{context}"
                );
            }
            for listed in &made.surfaces.edges.listed {
                assert!(listed.source == id || listed.target == id, "{context}");
                assert_eq!(listed.classes.len(), listed.edge_ids.len(), "{context}");
            }

            // The four fixed unknowns, first and in order.
            let fixed: Vec<&str> = made
                .unknowns
                .iter()
                .take(4)
                .map(|u| u.id.as_str())
                .collect();
            assert_eq!(
                fixed,
                [
                    "runtime-redundancy",
                    "dependency-criticality",
                    "operation-usage",
                    "undeclared-dependencies"
                ],
                "{context}"
            );

            // The level is the number of failed checks.
            let confidence = &made.confidence;
            let failed = [
                confidence.owner_declared.passed,
                confidence.system_declared.passed,
                confidence.definitions_parsed.passed,
                confidence.neighbors_declaring.passed,
            ]
            .iter()
            .filter(|passed| !**passed)
            .count();
            assert_eq!(confidence.failed_checks, count(failed), "{context}");
            assert_eq!(
                confidence.level,
                match failed {
                    0 => ConfidenceLevel::High,
                    1 => ConfidenceLevel::Medium,
                    _ => ConfidenceLevel::Low,
                },
                "{context}"
            );
        }
    }
}

#[test]
fn the_same_inputs_give_the_same_document_and_it_survives_json() {
    for seed in SEEDS.step_by(20) {
        let mut rng = Rng(seed);
        let snapshot = generated_snapshot(&mut rng);
        let analysis = analyse(&snapshot, &low());
        let again = analyse(&snapshot, &low());
        for ix in analysis.projection().node_indices() {
            if analysis.projection().is_masked(ix) {
                continue;
            }
            let id = &analysis.projection().node(ix).id;
            let first = made(&snapshot, &analysis, id);
            let second = made(&snapshot, &again, id);
            let json = serde_json::to_string_pretty(&first).expect("serializable");
            assert_eq!(
                json,
                serde_json::to_string_pretty(&second).expect("serializable")
            );
            // The Markdown needs nothing but the JSON document.
            let read: Dossier = serde_json::from_str(&json).expect("the document is read back");
            assert_eq!(read, first);
            assert_eq!(
                document(&read, DEFAULT_LIST_LIMIT).to_markdown(),
                document(&first, DEFAULT_LIST_LIMIT).to_markdown()
            );
        }
    }
}

/// `hub` is required by eight components; `hub` requires `store`; `team` owns `hub`.
fn hub() -> Snapshot {
    let mut nodes = vec![
        node("component:default/hub", Some("service")),
        node("resource:default/store", Some("database")),
        node("group:default/team", None),
        node("component:default/shared-lib", Some("library")),
    ];
    let mut edges = vec![edge(
        "component:default/hub",
        EdgeClass::Infrastructure,
        "resource:default/store",
    )];
    for index in 0..8 {
        let id = format!("component:default/user-{index}");
        nodes.push(node(&id, Some("service")));
        edges.push(edge(&id, EdgeClass::Technical, "component:default/hub"));
    }
    snapshot(content(nodes, edges))
}

#[test]
fn a_ref_that_is_not_a_target_gives_no_document() {
    let snapshot = hub();
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let ask =
        |entity_ref: &str| dossier(&snapshot, &analysis, entity_ref, &DossierOptions::default());

    let missing = ask("component:default/nope").expect_err("not in the snapshot");
    assert!(missing.is_not_found());
    assert!(missing.to_string().contains("component:default/nope"));
    assert!(missing.to_string().contains(snapshot.id.as_str()));

    let group = ask("group:default/team").expect_err("a Group");
    assert!(!group.is_not_found());
    assert!(group.to_string().contains("is a Group"), "{group}");

    let excluded = ask("component:default/shared-lib").expect_err("an excluded type");
    assert!(!excluded.is_not_found());
    assert!(
        excluded
            .to_string()
            .contains("`library` is an excluded type"),
        "{excluded}"
    );

    // Not a ref at all: not found, under the text as it was given.
    assert!(ask("hub").expect_err("no kind").is_not_found());
}

#[test]
fn the_ref_is_read_as_the_catalog_model_reads_one() {
    let snapshot = hub();
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let expected = made(&snapshot, &analysis, "component:default/hub");
    for written in ["Component:default/HUB", "component:hub", " COMPONENT:Hub "] {
        assert_eq!(made(&snapshot, &analysis, written), expected, "{written}");
    }
}

#[test]
fn the_edge_limit_cuts_the_list_and_never_the_total() {
    let snapshot = hub();
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let options = DossierOptions {
        edge_limit: 3,
        ..DossierOptions::default()
    };
    let made = dossier(&snapshot, &analysis, "component:default/hub", &options).expect("a target");
    assert_eq!(made.surfaces.edges.total, 9);
    assert_eq!(made.surfaces.edges.limit, 3);
    assert_eq!(made.surfaces.edges.listed.len(), 3);
    assert_eq!(made.analysis.edge_limit, 3);
    let rendered = document(&made, DEFAULT_LIST_LIMIT).to_markdown();
    assert!(
        rendered.contains("9 declared dependency edges touch the target, on both sides; 3 listed"),
        "{rendered}"
    );
}

/// Every list of `whole` that stands beside its count, with where it is, checked against
/// the same place of `cut`: the same count, and the first `limit` items. Everything else is
/// equal. Gives the number of lists that were cut.
fn assert_cut(whole: &serde_json::Value, cut: &serde_json::Value, limit: usize, at: &str) -> usize {
    use serde_json::Value;
    match (whole, cut) {
        (Value::Object(whole), Value::Object(cut)) => {
            assert_eq!(
                whole.keys().collect::<Vec<_>>(),
                cut.keys().collect::<Vec<_>>(),
                "{at}"
            );
            let counted = ["ids", "entities", "operations"]
                .into_iter()
                .find(|list| whole.contains_key("count") && whole.contains_key(*list));
            let mut cuts = 0;
            for (name, value) in whole {
                let at = format!("{at}/{name}");
                if Some(name.as_str()) == counted {
                    let all = value.as_array().expect("a list");
                    let held = cut[name].as_array().expect("a list");
                    assert_eq!(
                        whole["count"],
                        all.len(),
                        "{at}: the count of the whole list"
                    );
                    assert_eq!(cut["count"], whole["count"], "{at}: the count is kept");
                    assert_eq!(held.as_slice(), &all[..all.len().min(limit)], "{at}");
                    cuts += usize::from(all.len() > limit);
                } else {
                    cuts += assert_cut(value, &cut[name], limit, &at);
                }
            }
            cuts
        }
        (Value::Array(whole), Value::Array(cut)) => {
            assert_eq!(
                whole.len(),
                cut.len(),
                "{at}: a list without a count is whole"
            );
            whole
                .iter()
                .zip(cut)
                .enumerate()
                .map(|(position, (whole, cut))| {
                    assert_cut(whole, cut, limit, &format!("{at}/{position}"))
                })
                .sum()
        }
        _ => {
            assert_eq!(whole, cut, "{at}");
            0
        }
    }
}

#[test]
fn a_bounded_dossier_cuts_every_counted_list_and_keeps_every_count() {
    let snapshot = hub();
    let analysis = analyse(&snapshot, &low());
    for target in ["component:default/hub", "resource:default/store"] {
        let whole = made(&snapshot, &analysis, target);
        for limit in [1, 3, 8, 500] {
            let cut = bounded(whole.clone(), limit);
            let cuts = assert_cut(
                &serde_json::to_value(&whole).expect("a document"),
                &serde_json::to_value(&cut).expect("a document"),
                limit,
                target,
            );
            match limit {
                1 => assert!(cuts > 0, "{target}: nothing was cut at 1"),
                500 => assert_eq!(cut, whole, "{target}: no list is that long"),
                _ => {}
            }
        }
    }
    let hub = bounded(made(&snapshot, &analysis, "component:default/hub"), 3);
    assert_eq!(hub.impact.direct.count, 8);
    assert_eq!(
        hub.impact.direct.ids,
        [
            "component:default/user-0",
            "component:default/user-1",
            "component:default/user-2"
        ]
    );
    assert_eq!(hub.impact.transitive.count, 8);
    assert_eq!(hub.impact.transitive.entities.len(), 3);
}

#[test]
fn bounding_holds_on_generated_catalogs() {
    for seed in SEEDS.step_by(20) {
        let mut rng = Rng(seed);
        let snapshot = generated_snapshot(&mut rng);
        let analysis = analyse(&snapshot, &low());
        for node in &snapshot.content.nodes {
            let Ok(whole) = dossier(&snapshot, &analysis, &node.id, &DossierOptions::default())
            else {
                continue;
            };
            assert_cut(
                &serde_json::to_value(&whole).expect("a document"),
                &serde_json::to_value(bounded(whole.clone(), 2)).expect("a document"),
                2,
                &node.id,
            );
        }
    }
}

#[test]
fn a_question_shows_five_ids_and_carries_them_all() {
    let snapshot = hub();
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let made = made(&snapshot, &analysis, "component:default/hub");
    let mitigation = made
        .questions
        .iter()
        .find(|question| question.template == QuestionTemplate::Mitigation)
        .expect("the hub has direct dependents");
    assert_eq!(
        mitigation.text,
        "`component:default/hub` has 8 declared direct dependents: `component:default/user-0`, \
         `component:default/user-1`, `component:default/user-2`, `component:default/user-3`, \
         `component:default/user-4` and 3 more direct dependents. Which of them fail open, \
         serve cached data or treat `component:default/hub` as optional?"
    );
    // The target and its eight dependents.
    assert_eq!(mitigation.ids.len(), 9);
    assert_eq!(made.impact.direct.count, 8);
    // The text is the parts, ids between backticks.
    let rebuilt: String = mitigation
        .parts
        .iter()
        .map(|part| match part {
            Part::Text(wording) => wording.clone(),
            Part::Id(id) => format!("`{id}`"),
        })
        .collect();
    assert_eq!(rebuilt, mitigation.text);
}

#[test]
fn the_entity_page_link_is_built_from_the_base_url_and_the_ref() {
    let page = |base: Option<&str>, id: &str| entity_page(base, id);
    assert_eq!(
        page(Some("https://backstage.example.com"), "resource:default/db")
            .url
            .as_deref(),
        Some("https://backstage.example.com/catalog/default/resource/db")
    );
    // A trailing slash is not doubled, and what a path cannot hold is encoded.
    assert_eq!(
        page(Some("https://b.example/app/"), "component:team a/x?y#z")
            .url
            .as_deref(),
        Some("https://b.example/app/catalog/team%20a/component/x%3Fy%23z")
    );
    for none in [None, Some(""), Some("  ")] {
        let absent = page(none, "resource:default/db");
        assert_eq!(absent.url, None);
        assert_eq!(absent.note, NO_BASE_URL);
    }
}

#[test]
fn the_neighbour_threshold_is_configurable_and_bounded() {
    let snapshot = hub();
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let with = |threshold: f64| {
        let options = DossierOptions {
            neighbor_share_threshold: threshold,
            ..DossierOptions::default()
        };
        dossier(&snapshot, &analysis, "component:default/hub", &options)
            .expect("a target")
            .confidence
            .neighbors_declaring
    };
    // The eight users declare their edge to the hub; the store declares nothing.
    let default = with(DEFAULT_NEIGHBOR_SHARE);
    assert_eq!(default.neighbors.count, 9);
    assert_eq!(default.declaring.count, 8);
    assert!(
        !default
            .declaring
            .ids
            .contains(&"resource:default/store".to_owned())
    );
    assert!(default.passed);
    assert!(!with(0.9).passed);
    assert!(with(0.88).passed);
    // Outside its bounds a threshold is read as the nearest one.
    assert_eq!(with(-3.0).threshold, 0.0);
    assert_eq!(with(7.0).threshold, 1.0);
    assert!(!with(7.0).passed);
    assert_eq!(with(f64::NAN).threshold, DEFAULT_NEIGHBOR_SHARE);
}

#[test]
fn a_platform_entity_is_marked_and_nothing_else_changes() {
    let snapshot = hub();
    let plain = analyse(&snapshot, &AnalysisConfig::default());
    let config = AnalysisConfig::default().with_platform_entities(["component:default/hub"]);
    let marked_analysis = analyse(&snapshot, &config);
    let plain = made(&snapshot, &plain, "component:default/hub");
    let marked = made(&snapshot, &marked_analysis, "component:default/hub");
    assert!(marked.target.platform);
    assert!(!plain.target.platform);
    assert_eq!(marked.impact, plain.impact);
    assert_eq!(marked.exposure, plain.exposure);
    assert_eq!(marked.surfaces, plain.surfaces);
}
