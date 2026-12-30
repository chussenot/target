//! The properties of a what-if on generated catalogs, and the corners the fixtures do not
//! hold. The scenarios of the spec run on the binary, in
//! `crates/target-cli/tests/whatif.rs`.
//!
//! The catalogs come from the seeded generator of the projection tests. What a what-if
//! lists is held to its definition read the slow way, from the two projections.

use std::collections::BTreeSet;

use rayon::ThreadPoolBuilder;

use super::*;
use crate::config::{AnalysisConfig, Thresholds};
use crate::model::{CATALOG_URL_FILE, EdgeClass, Meta};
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

/// A random removal: some nodes of the projection and some edges of D that have no removed
/// end.
fn random_request(rng: &mut Rng, projection: &Projection) -> WhatIfRequest {
    let mut remove = BTreeSet::new();
    for _ in 0..rng.below(3) {
        remove.insert(rng.pick(projection.nodes()).id.clone());
    }
    let mut remove_edges = BTreeSet::new();
    if !projection.edges().is_empty() {
        for _ in 0..rng.below(3) {
            let edge = rng.pick(projection.edges());
            let ends = [edge.source, edge.target].map(|end| projection.node(end).id.clone());
            if ends.iter().all(|end| !remove.contains(end)) {
                remove_edges.insert(edge.id.clone());
            }
        }
    }
    WhatIfRequest {
        remove: remove.into_iter().collect(),
        remove_edges: remove_edges.into_iter().collect(),
        recompute_betweenness: rng.chance(50),
    }
}

fn ids(projection: &Projection, nodes: &[NodeIx]) -> BTreeSet<String> {
    nodes
        .iter()
        .map(|&ix| projection.node(ix).id.clone())
        .collect()
}

/// Spec `graph-analytics`, scenario "Removal never enlarges an exposure", on the generated
/// catalogs: the exposure and the blast radius of every remaining node are subsets of what
/// they were. The same scenario on `generated-large` itself is in
/// `crates/target-cli/tests/generated_large.rs`.
#[test]
fn removal_never_enlarges_an_exposure() {
    let config = AnalysisConfig::default();
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let snapshot = generated_snapshot(&mut rng);
        let analysis = analyse(&snapshot, &config);
        let request = random_request(&mut rng, analysis.projection());
        let removal = Removal::resolve(&snapshot.content, analysis.projection(), &request)
            .expect("a removal of what the projection holds");
        let reduced = removal.reduced(&snapshot.content, &analysis, None);

        let (whole, part) = (analysis.projection(), reduced.projection());
        assert_eq!(
            part.node_count(),
            whole.node_count() - removal.nodes().len(),
            "seed {seed}"
        );
        let (mut before, mut after) = (analysis.reach(), reduced.reach());
        for ix in part.node_indices() {
            let id = &part.node(ix).id;
            let was = whole.index_of(id).expect("a node of the whole graph");
            assert_eq!(part.is_masked(ix), whole.is_masked(was));
            let Some(exposure) = after.transitive_requirements(ix) else {
                continue;
            };
            let context = format!("seed {seed}, {id}, {request:?}");
            let exposure_before = before.transitive_requirements(was).expect("unmasked");
            assert!(
                ids(part, &exposure).is_subset(&ids(whole, &exposure_before)),
                "exposure: {context}"
            );
            let dependents = after.transitive_dependents(ix).expect("unmasked");
            let dependents_before = before.transitive_dependents(was).expect("unmasked");
            assert!(
                ids(part, &dependents).is_subset(&ids(whole, &dependents_before)),
                "blast radius: {context}"
            );
            // The counts the document compares are those of the two analyses.
            let (node, node_before) = (
                reduced.node(ix).expect("a target"),
                analysis.node(was).expect("a target"),
            );
            assert!(node.exposure <= node_before.exposure, "{context}");
            assert!(node.blast_radius <= node_before.blast_radius, "{context}");
        }
    }
}

#[test]
fn removing_nothing_gives_an_empty_difference() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let snapshot = generated_snapshot(&mut rng);
        let config = low();
        let analysis = analyse(&snapshot, &config);
        for recompute_betweenness in [false, true] {
            let request = WhatIfRequest {
                recompute_betweenness,
                ..WhatIfRequest::default()
            };
            let removal = Removal::resolve(&snapshot.content, analysis.projection(), &request)
                .expect("nothing to refuse");
            assert!(removal.is_empty());
            if recompute_betweenness {
                assert_eq!(
                    removal.reduced(&snapshot.content, &analysis, None),
                    analysis,
                    "seed {seed}"
                );
            }
            let data = report(&snapshot, &analysis, &request, None)
                .expect("a result")
                .data;
            assert_eq!(data.removed.nodes, []);
            assert_eq!(data.removed.edges, []);
            assert_eq!(data.removed.edges_of_removed_nodes, 0);
            assert_eq!(data.impact.count, 0);
            assert_eq!(data.impact.direct, [] as [String; 0]);
            assert_eq!(data.impact.transitive, [] as [String; 0]);
            assert!(data.impact.by_system.is_empty() && data.impact.by_owner.is_empty());
            assert_eq!(data.islands.before, data.islands.after);
            assert_eq!(data.islands.changed, []);
            assert_eq!(data.cycles.before, data.cycles.after);
            assert_eq!(data.cycles.changed, []);
            assert_eq!(data.blast_radius.changed, []);
            assert_eq!(data.labels.targets, [], "seed {seed}");
            assert_eq!(data.labels.edges, [], "seed {seed}");
            assert_eq!(data.betweenness.recomputed, recompute_betweenness);
            assert_eq!(data.betweenness.nodes, []);
            assert_eq!(data.betweenness.edges, []);
        }
    }
}

/// What the document lists, against its definition read from the two projections.
#[test]
fn the_lists_are_those_of_the_definition() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let snapshot = generated_snapshot(&mut rng);
        let config = low();
        let analysis = analyse(&snapshot, &config);
        let whole = analysis.projection();
        let request = random_request(&mut rng, whole);
        let context = format!("seed {seed}, {request:?}");
        let removal = Removal::resolve(&snapshot.content, whole, &request).expect("a removal");
        let reduced = removal.reduced(&snapshot.content, &analysis, None);
        let part = reduced.projection();
        let data = report(&snapshot, &analysis, &request, None)
            .expect("a result")
            .data;

        // Directly: an edge of D to a removed node, or a removed edge, starts there.
        let removed: BTreeSet<&str> = request.remove.iter().map(String::as_str).collect();
        let named: BTreeSet<&str> = request.remove_edges.iter().map(String::as_str).collect();
        let mut seeds = BTreeSet::new();
        for edge in whole.edges() {
            let (source, target) = (&whole.node(edge.source).id, &whole.node(edge.target).id);
            if removed.contains(source.as_str()) {
                continue;
            }
            if removed.contains(target.as_str()) || named.contains(edge.id.as_str()) {
                seeds.insert(source.clone());
            }
        }
        // Every node that reaches one of them in the reduced graph, itself included.
        let mut reach = reduced.reach();
        let mut all = seeds.clone();
        for ix in part.node_indices() {
            // A masked node has no traversal of its own: read its requirements by hand.
            let mut seen = BTreeSet::from([ix]);
            let mut queue = vec![ix];
            while let Some(node) = queue.pop() {
                for next in part.requirements(node) {
                    if seen.insert(next) {
                        queue.push(next);
                    }
                }
            }
            if seen.iter().any(|&node| seeds.contains(&part.node(node).id)) {
                all.insert(part.node(ix).id.clone());
            }
        }
        let masked = |id: &String| whole.is_masked(whole.index_of(id).expect("a node"));
        let direct: Vec<String> = seeds.iter().filter(|id| !masked(id)).cloned().collect();
        let transitive: Vec<String> = all
            .iter()
            .filter(|id| !seeds.contains(*id) && !masked(id))
            .cloned()
            .collect();
        assert_eq!(data.impact.direct, direct, "{context}");
        assert_eq!(data.impact.transitive, transitive, "{context}");
        assert_eq!(
            data.impact.count,
            (direct.len() + transitive.len()) as u64,
            "{context}"
        );
        assert_eq!(
            data.impact.through_excluded_type,
            all.iter()
                .filter(|id| masked(id))
                .cloned()
                .collect::<Vec<_>>(),
            "{context}"
        );
        assert_eq!(data.impact.qualifier, UPPER_BOUND);
        assert_eq!(
            data.impact.by_kind.values().sum::<u64>(),
            data.impact.count,
            "{context}"
        );
        assert_eq!(
            data.impact.by_system.values().sum::<u64>() + data.impact.undeclared_system,
            data.impact.count,
            "{context}"
        );
        assert_eq!(
            data.impact.by_owner.values().sum::<u64>() + data.impact.undeclared_owner,
            data.impact.count,
            "{context}"
        );
        // No removed node is listed anywhere.
        for id in data.impact.direct.iter().chain(&data.impact.transitive) {
            assert!(!removed.contains(id.as_str()), "{context}");
        }

        // The blast radius counts that change are exactly those that differ.
        let mut changed = BTreeSet::new();
        for ix in part.node_indices() {
            let Some(after) = reach.transitive_dependents(ix) else {
                continue;
            };
            let id = &part.node(ix).id;
            let before = analysis.node_by_id(id).expect("a target").blast_radius;
            if before != after.len() {
                changed.insert((id.clone(), before as u64, after.len() as u64));
            }
        }
        assert_eq!(
            data.blast_radius
                .changed
                .iter()
                .map(|change| (change.entity_ref.clone(), change.before, change.after))
                .collect::<BTreeSet<_>>(),
            changed,
            "{context}"
        );
        assert!(
            data.blast_radius.changed.windows(2).all(|pair| {
                let drop = |change: &CountChange| change.before - change.after;
                drop(&pair[0]) > drop(&pair[1])
                    || (drop(&pair[0]) == drop(&pair[1]) && pair[0].entity_ref < pair[1].entity_ref)
            }),
            "{context}"
        );

        // Islands and cycles: the counts are those of the two structures, and a group that
        // is listed lost a member or broke.
        assert_eq!(
            data.islands.before,
            analysis.structure().islands().len() as u64
        );
        assert_eq!(
            data.islands.after,
            reduced.structure().islands().len() as u64
        );
        assert_eq!(
            data.cycles.before,
            analysis.structure().cycles().len() as u64
        );
        assert_eq!(data.cycles.after, reduced.structure().cycles().len() as u64);
        for change in data.islands.changed.iter().chain(&data.cycles.changed) {
            let remaining: u64 = change.after.iter().map(|part| part.size).sum();
            assert!(
                remaining <= change.before.size - change.removed_members,
                "{context}"
            );
            assert_eq!(change.gone, change.after.is_empty(), "{context}");
            assert!(
                change.removed_members > 0
                    || change.after.len() != 1
                    || remaining < change.before.size,
                "{context}"
            );
        }
        // An island loses nothing but its removed members.
        for change in &data.islands.changed {
            let remaining: u64 = change.after.iter().map(|part| part.size).sum();
            assert_eq!(
                remaining,
                change.before.size - change.removed_members,
                "{context}"
            );
        }

        // Betweenness values are there on request only.
        if !request.recompute_betweenness {
            assert!(!data.betweenness.recomputed);
            assert!(data.betweenness.nodes.is_empty() && data.betweenness.edges.is_empty());
            assert!(!data.labels.compared.contains(&LabelId::TransitPoint));
            assert!(!reduced.betweenness_computed());
        } else {
            assert!(data.labels.compared.contains(&LabelId::TransitPoint));
            for id in &request.remove_edges {
                assert!(
                    data.betweenness
                        .edges
                        .iter()
                        .any(|change| change.edge_ids.contains(id)),
                    "{context}: the removed edge {id} is listed with its former value"
                );
            }
        }
    }
}

#[test]
fn a_what_if_changes_neither_the_snapshot_nor_the_analysis_and_is_the_same_on_any_threads() {
    for seed in SEEDS.step_by(10) {
        let mut rng = Rng(seed);
        let snapshot = generated_snapshot(&mut rng);
        let config = low();
        let analysis = analyse(&snapshot, &config);
        let mut request = random_request(&mut rng, analysis.projection());
        request.recompute_betweenness = true;
        let (snapshot_before, analysis_before) = (snapshot.clone(), analysis.clone());

        let alone = report(&snapshot, &analysis, &request, None).expect("a result");
        let json = serde_json::to_string_pretty(&alone).expect("JSON");
        for threads in [1, 2, 4] {
            let pool = ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .expect("a pool");
            let pooled = report(&snapshot, &analysis, &request, Some(&pool)).expect("a result");
            assert_eq!(
                serde_json::to_string_pretty(&pooled).expect("JSON"),
                json,
                "seed {seed}, {threads} threads"
            );
        }
        assert_eq!(snapshot, snapshot_before);
        assert_eq!(snapshot.id, snapshot.content.id().expect("an id"));
        assert_eq!(analysis, analysis_before);

        // The document survives serialization.
        let back: WhatIfReport = serde_json::from_str(&json).expect("the same document");
        assert_eq!(back, alone);
    }
}

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

/// `a → b → c`, a library, a group that owns `a`, and an API `a` alone provides and
/// consumes.
fn small() -> Snapshot {
    snapshot(content(
        vec![
            node(&component("a"), Some("service")),
            node(&component("b"), Some("service")),
            node(&component("c"), Some("service")),
            node(&component("lib"), Some("library")),
            node("group:default/team", None),
            node("api:default/own", Some("openapi")),
        ],
        vec![
            edge(&component("a"), EdgeClass::Technical, &component("b")),
            edge(&component("b"), EdgeClass::Technical, &component("c")),
            edge(&component("a"), EdgeClass::Ownership, "group:default/team"),
            edge("api:default/own", EdgeClass::ApiProvision, &component("a")),
            edge(
                &component("a"),
                EdgeClass::ApiConsumption,
                "api:default/own",
            ),
            edge(&component("c"), EdgeClass::Technical, &component("c")),
        ],
    ))
}

fn refused(snapshot: &Snapshot, remove: &[&str], remove_edges: &[&str]) -> WhatIfError {
    let analysis = analyse(snapshot, &AnalysisConfig::default());
    let request = WhatIfRequest {
        remove: remove.iter().map(|&id| id.to_owned()).collect(),
        remove_edges: remove_edges.iter().map(|&id| id.to_owned()).collect(),
        recompute_betweenness: false,
    };
    report(snapshot, &analysis, &request, None).expect_err("a refusal")
}

#[test]
fn an_unknown_id_an_id_outside_the_projection_and_an_id_already_masked_are_typed_errors() {
    let snapshot = small();
    let a_b = "component:default/a technical component:default/b";

    let unknown = refused(&snapshot, &["component:default/nope"], &[]);
    assert_eq!(
        unknown,
        WhatIfError::NodeNotFound("component:default/nope".to_owned())
    );
    assert!(unknown.is_not_found());
    assert!(unknown.to_string().starts_with("not found: "));

    let group = refused(&snapshot, &["group:default/team"], &[]);
    assert_eq!(
        group,
        WhatIfError::NodeOutsideProjection {
            id: "group:default/team".to_owned(),
            kind: "Group".to_owned(),
        }
    );
    assert!(!group.is_not_found());
    assert!(
        group
            .to_string()
            .contains("a Group is outside the dependency projection")
    );

    // An edge of a class that is not declared for the pair is not in the snapshot.
    let other_class = "component:default/a infrastructure component:default/b";
    let missing = refused(&snapshot, &[], &[other_class]);
    assert_eq!(missing, WhatIfError::EdgeNotFound(other_class.to_owned()));
    assert!(missing.is_not_found());

    // Edges the snapshot holds and D does not: each with its reason.
    for (id, reason) in [
        (
            "component:default/a ownership group:default/team",
            "an ownership edge is an attribute, not a dependency",
        ),
        (
            "component:default/a api-consumption api:default/own",
            "it goes from the only declared provider of an API to that API",
        ),
        (
            "component:default/c technical component:default/c",
            "it goes from a node to itself",
        ),
    ] {
        let outside = refused(&snapshot, &[], &[id]);
        assert_eq!(
            outside,
            WhatIfError::EdgeOutsideProjection {
                id: id.to_owned(),
                reason,
            }
        );
        assert!(!outside.is_not_found());
        assert!(outside.to_string().starts_with("invalid: "), "{outside}");
    }

    // What the mask already holds cannot be masked again.
    assert_eq!(
        refused(
            &snapshot,
            &["component:default/a", "Component:default/A "],
            &[]
        ),
        WhatIfError::NamedTwice(component("a"))
    );
    assert_eq!(
        refused(&snapshot, &[], &[a_b, a_b]),
        WhatIfError::NamedTwice(a_b.to_owned())
    );
    assert_eq!(
        refused(&snapshot, &["component:default/b"], &[a_b]),
        WhatIfError::EdgeOfRemovedNode {
            edge: a_b.to_owned(),
            node: component("b"),
        }
    );
    // A node of an excluded type is a node of the projection: it is removed, not refused.
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let library = report(
        &snapshot,
        &analysis,
        &WhatIfRequest {
            remove: vec![component("lib")],
            ..WhatIfRequest::default()
        },
        None,
    )
    .expect("a masked node can be removed");
    assert!(library.data.removed.nodes[0].excluded_type);
}

#[test]
fn at_most_50_removals_are_read() {
    let names: Vec<String> = (0..=MAX_REMOVALS).map(|n| format!("n{n:02}")).collect();
    let snapshot = snapshot(content(
        names
            .iter()
            .map(|name| node(&component(name), Some("service")))
            .collect(),
        Vec::new(),
    ));
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let request = |count: usize| WhatIfRequest {
        remove: names[..count].iter().map(|name| component(name)).collect(),
        ..WhatIfRequest::default()
    };
    let all = report(&snapshot, &analysis, &request(MAX_REMOVALS), None).expect("50 are read");
    assert_eq!(all.data.removed.nodes.len(), MAX_REMOVALS);
    assert_eq!(all.data.islands.after, 1);
    assert_eq!(
        report(&snapshot, &analysis, &request(MAX_REMOVALS + 1), None),
        Err(WhatIfError::TooMany { given: 51, max: 50 })
    );
}

/// Spec "What-if edge removal by edge id", scenario "One class of two removed", on the
/// reduced graph itself: `c` both `dependsOn` and `consumesApi` the API `x` that `p`
/// provides.
#[test]
fn one_class_of_two_removed() {
    let (c, p, x) = (component("c"), component("p"), "api:default/x");
    let snapshot = snapshot(content(
        vec![
            node(&c, Some("service")),
            node(&p, Some("service")),
            node(x, Some("openapi")),
        ],
        vec![
            edge(&c, EdgeClass::Technical, x),
            edge(&c, EdgeClass::ApiConsumption, x),
            edge(x, EdgeClass::ApiProvision, &p),
        ],
    ));
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let technical = format!("{c} technical {x}");
    let request = WhatIfRequest {
        remove_edges: vec![technical.clone()],
        recompute_betweenness: true,
        ..WhatIfRequest::default()
    };
    let removal =
        Removal::resolve(&snapshot.content, analysis.projection(), &request).expect("an edge of D");
    let reduced = removal.reduced(&snapshot.content, &analysis, None);
    let part = reduced.projection();
    // The other class is still there, and the pair is still joined in D and in U.
    assert_eq!(
        part.edges()
            .iter()
            .map(|edge| edge.id.as_str())
            .collect::<Vec<_>>(),
        [
            format!("{x} api-provision {p}"),
            format!("{c} api-consumption {x}")
        ]
    );
    let ix = |id: &str| part.index_of(id).expect("a node");
    assert!(part.pair_between(ix(&c), ix(x)).is_some());
    assert_eq!(part.consumers(ix(x)), [ix(&c)]);
    assert_eq!(
        reduced.structure().islands(),
        analysis.structure().islands()
    );

    let data = report(&snapshot, &analysis, &request, None)
        .expect("a result")
        .data;
    assert_eq!(data.removed.edges.len(), 1);
    assert!(data.removed.edges[0].pair_still_joined);
    assert_eq!(data.impact.direct, std::slice::from_ref(&c));
    assert_eq!(data.impact.transitive, [] as [String; 0]);
    assert_eq!(data.islands.changed, []);
    assert_eq!(data.blast_radius.changed, []);
    // The pair keeps its betweenness: it is listed as the pair of the removed edge.
    assert_eq!(data.betweenness.nodes, []);
    assert_eq!(data.betweenness.edges.len(), 1);
    let pair = &data.betweenness.edges[0];
    assert_eq!(
        pair.edge_ids,
        [format!("{c} api-consumption {x}"), technical]
    );
    assert_eq!(pair.after, Some(pair.before));
}

#[test]
fn a_chain_through_an_excluded_type_is_crossed_and_never_counted() {
    // svc → lib → db: without db, lib loses directly and is in no count; svc transitively.
    let (svc, lib, db) = (component("svc"), component("lib"), "resource:default/db");
    let snapshot = snapshot(content(
        vec![
            node(&svc, Some("service")),
            node(&lib, Some("library")),
            node(db, Some("database")),
        ],
        vec![
            edge(&svc, EdgeClass::Technical, &lib),
            edge(&lib, EdgeClass::Infrastructure, db),
        ],
    ));
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let data = report(
        &snapshot,
        &analysis,
        &WhatIfRequest {
            remove: vec![db.to_owned()],
            ..WhatIfRequest::default()
        },
        None,
    )
    .expect("a result")
    .data;
    assert_eq!(data.impact.direct, [] as [String; 0]);
    assert_eq!(data.impact.transitive, [svc]);
    assert_eq!(data.impact.through_excluded_type, [lib]);
    assert_eq!(data.impact.count, 1);
}

/// Spec `graph-analytics`, "Islands" and "Cycles and the cycle member label": a masked
/// member of an island or of a cycle is marked as an excluded type, and "Excluded-type
/// mask": so is a masked node shown in a what-if result.
#[test]
fn an_excluded_type_member_of_an_island_or_of_a_cycle_is_marked() {
    // svc → lib → db, and lib → svc: one island of three, one cycle of svc and lib.
    let (svc, lib, db) = (component("svc"), component("lib"), "resource:default/db");
    let snapshot = snapshot(content(
        vec![
            node(&svc, Some("service")),
            node(&lib, Some("library")),
            node(db, Some("database")),
        ],
        vec![
            edge(&svc, EdgeClass::Technical, &lib),
            edge(&lib, EdgeClass::Technical, &svc),
            edge(&lib, EdgeClass::Infrastructure, db),
        ],
    ));
    let analysis = analyse(&snapshot, &AnalysisConfig::default());
    let report = report(
        &snapshot,
        &analysis,
        &WhatIfRequest {
            remove: vec![db.to_owned()],
            remove_edges: vec![format!("{svc} technical {lib}")],
            ..WhatIfRequest::default()
        },
        None,
    )
    .expect("a result");

    // The island: three members before, the library marked; two after, the library marked.
    let [island] = report.data.islands.changed.as_slice() else {
        panic!("one island changes: {:?}", report.data.islands.changed);
    };
    assert_eq!(island.before.size, 3);
    assert_eq!(island.before.excluded_type_members, 1);
    assert_eq!(
        island.members.sample,
        [lib.clone(), svc.clone(), db.to_owned()]
    );
    assert_eq!(island.excluded_type_members, Sample::of(vec![lib.clone()]));
    let [left] = island.after.as_slice() else {
        panic!("one island is left: {:?}", island.after);
    };
    assert_eq!((left.size, left.excluded_type_members), (2, 1));

    // The cycle: gone, and its library was marked.
    let [cycle] = report.data.cycles.changed.as_slice() else {
        panic!("one cycle changes: {:?}", report.data.cycles.changed);
    };
    assert!(cycle.gone);
    assert_eq!(cycle.before.excluded_type_members, 1);
    assert_eq!(cycle.excluded_type_members, Sample::of(vec![lib.clone()]));

    // The JSON names the field; the Markdown, which the table is rendered from, says which
    // member it is and that the sizes count it.
    let json = serde_json::to_value(&report).expect("a document");
    assert_eq!(
        json["data"]["islands"]["changed"][0]["excludedTypeMembers"],
        serde_json::json!({"total": 1, "sample": [lib]})
    );
    assert_eq!(
        json["data"]["islands"]["changed"][0]["after"][0]["excludedTypeMembers"],
        1
    );
    let markdown = document(&report, 0).to_markdown();
    assert!(
        markdown.contains(&format!("; 1 of an excluded type: `{lib}`)")),
        "{markdown}"
    );
    assert!(
        markdown.contains("(2 nodes, 1 of an excluded type)"),
        "{markdown}"
    );
    assert_eq!(
        markdown
            .matches("A size counts every member, nodes of an excluded type included")
            .count(),
        2,
        "{markdown}"
    );
}

/// A group without a node of an excluded type says nothing of excluded types on its line.
#[test]
fn a_group_without_an_excluded_type_member_carries_no_mark() {
    let report = report(
        &small(),
        &analyse(&small(), &AnalysisConfig::default()),
        &WhatIfRequest {
            remove: vec![component("b")],
            ..WhatIfRequest::default()
        },
        None,
    )
    .expect("a result");
    let island = report
        .data
        .islands
        .changed
        .iter()
        .find(|change| change.members.sample.contains(&component("b")))
        .expect("the island of b changes");
    assert_eq!(island.before.excluded_type_members, 0);
    assert!(island.excluded_type_members.is_empty());
    assert!(
        island
            .after
            .iter()
            .all(|part| part.excluded_type_members == 0)
    );
    let markdown = document(&report, 0).to_markdown();
    let line = markdown
        .lines()
        .find(|line| line.contains("of them removed") && line.contains(&component("b")))
        .expect("the line of the island");
    assert!(!line.contains("excluded type"), "{line}");
}

#[test]
fn the_rendering_caps_lists_and_keeps_the_wording() {
    let mut rng = Rng(7);
    let snapshot = generated_snapshot(&mut rng);
    let analysis = analyse(&snapshot, &low());
    let hub = analysis
        .targets()
        .max_by_key(|(_, node)| node.blast_radius)
        .map(|(ix, _)| analysis.projection().node(ix).id.clone())
        .expect("a target");
    let request = WhatIfRequest {
        remove: vec![hub],
        ..WhatIfRequest::default()
    };
    let report = report(&snapshot, &analysis, &request, None).expect("a result");
    assert!(report.data.impact.count > 1);
    let whole = document(&report, 0).to_markdown();
    assert!(!whole.contains("not shown"));
    assert!(whole.contains("lose a declared dependency"));
    assert!(whole.contains(UPPER_BOUND));
    assert!(whole.contains("Betweenness was not recomputed"));
    let capped = document(&report, 1).to_markdown();
    assert!(capped.contains("more nodes not shown"));
    for forbidden in ["redundan", "alternative path", "fallback", "still works"] {
        assert!(!whole.to_lowercase().contains(forbidden), "{forbidden}");
    }
}
