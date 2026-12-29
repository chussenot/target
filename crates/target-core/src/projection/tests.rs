//! The properties of the projections on generated contents, and the corners the fixtures do
//! not hold.
//!
//! The generator is a seeded SplitMix64 written here rather than `proptest`: the properties
//! need random contents and nothing else of a property-testing crate, a fixed list of seeds
//! keeps every run identical, and the workspace gains no dependency. A failure names its
//! seed.
//!
//! The generator is shared with the property tests of the metrics, which read the projections
//! it gives.

use std::collections::BTreeMap;

use super::*;
use crate::model::{Edge, Node, SCHEMA_VERSION, SOURCE_BACKSTAGE};

pub(crate) const SEEDS: std::ops::Range<u64> = 0..200;

/// SplitMix64 (Steele, Lea and Flood): a small generator with a fixed sequence per seed.
pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `bound`, which is small: the bias of the remainder does not matter.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % (bound as u64)).expect("below a usize")
    }

    pub(crate) fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub(crate) fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }

    pub(crate) fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.below(last + 1));
        }
    }
}

pub(crate) fn node(id: &str, entity_type: Option<&str>) -> Node {
    let (kind, rest) = id.split_once(':').expect("a ref");
    let (namespace, name) = rest.split_once('/').expect("a ref");
    Node {
        id: id.to_owned(),
        kind: kind.to_owned(),
        entity_type: entity_type.map(str::to_owned),
        name: name.to_owned(),
        namespace: namespace.to_owned(),
        title: None,
        owner: None,
        system: None,
        domain: None,
        lifecycle: None,
        tags: Vec::new(),
        source: SOURCE_BACKSTAGE.to_owned(),
    }
}

pub(crate) fn edge(source: &str, class: EdgeClass, target: &str) -> Edge {
    Edge::new(
        source,
        class,
        target,
        vec!["declared".to_owned()],
        source,
        SOURCE_BACKSTAGE,
    )
}

pub(crate) fn content(nodes: Vec<Node>, edges: Vec<Edge>) -> Content {
    Content {
        schema_version: SCHEMA_VERSION,
        nodes,
        edges,
        definitions: BTreeMap::new(),
        findings: Vec::new(),
        kind_counts: BTreeMap::new(),
    }
}

pub(crate) fn build(content: &Content) -> Projection {
    Projection::build(content, &AnalysisConfig::default()).expect("a projection")
}

/// A random catalog: components (some libraries), APIs, resources, groups and systems, and
/// dependency edges of every class, self-relations and self-consumptions included.
pub(crate) fn generated(rng: &mut Rng) -> Content {
    let mut nodes = Vec::new();
    let mut components = Vec::new();
    let mut apis = Vec::new();
    let mut resources = Vec::new();
    for position in 0..2 + rng.below(8) {
        let id = format!("component:default/c{position}");
        let entity_type = match rng.below(4) {
            0 => Some("library"),
            1 => None,
            _ => Some("service"),
        };
        nodes.push(node(&id, entity_type));
        components.push(id);
    }
    for position in 0..1 + rng.below(4) {
        let id = format!("api:default/a{position}");
        nodes.push(node(&id, Some("openapi")));
        apis.push(id);
    }
    for position in 0..1 + rng.below(3) {
        let id = format!("resource:default/r{position}");
        nodes.push(node(&id, Some("database")));
        resources.push(id);
    }
    for id in ["group:default/g0", "group:default/g1", "system:default/s0"] {
        nodes.push(node(id, None));
    }

    let mut edges: BTreeMap<String, Edge> = BTreeMap::new();
    let mut add = |edge: Edge| {
        edges.insert(edge.id.clone(), edge);
    };
    for _ in 0..rng.below(4 * components.len()) {
        let source = rng.pick(&components);
        match rng.below(10) {
            // A self-relation one time in ten.
            0 => add(edge(source, EdgeClass::Technical, source)),
            1..=4 => add(edge(source, EdgeClass::Technical, rng.pick(&components))),
            5 | 6 => add(edge(
                source,
                EdgeClass::Infrastructure,
                rng.pick(&resources),
            )),
            7 | 8 => add(edge(source, EdgeClass::ApiConsumption, rng.pick(&apis))),
            _ => add(edge(source, EdgeClass::Technical, rng.pick(&apis))),
        }
    }
    for api in &apis {
        for _ in 0..rng.below(3) {
            let provider = rng.pick(&components);
            add(edge(api, EdgeClass::ApiProvision, provider));
            if rng.chance(50) {
                add(edge(provider, EdgeClass::ApiConsumption, api));
            }
        }
    }
    content(nodes, edges.into_values().collect())
}

/// Random ownership and containment edges, between any two nodes of the content: also
/// between two nodes of D, in both directions, and from a node to itself.
pub(crate) fn attribute_edges(rng: &mut Rng, content: &Content) -> Vec<Edge> {
    let ids: Vec<&str> = content.nodes.iter().map(|node| node.id.as_str()).collect();
    let mut edges: BTreeMap<String, Edge> = BTreeMap::new();
    for _ in 0..rng.below(3 * ids.len()) {
        let class = if rng.chance(50) {
            EdgeClass::Ownership
        } else {
            EdgeClass::Containment
        };
        let edge = edge(rng.pick(&ids), class, rng.pick(&ids));
        edges.insert(edge.id.clone(), edge);
    }
    edges.into_values().collect()
}

/// D, D-simple, U and everything else an analysis reads, without the list of the attribute
/// edges that were left out.
fn results(projection: &Projection) -> impl PartialEq + std::fmt::Debug + '_ {
    let dependency_drops: Vec<&DroppedEdge> = projection
        .dropped()
        .iter()
        .filter(|edge| DEPENDENCY_CLASSES.contains(&edge.class))
        .collect();
    (
        projection.nodes(),
        projection.edges(),
        projection.pairs(),
        projection.links(),
        (
            &projection.outgoing,
            &projection.incoming,
            &projection.neighbours,
            &projection.incident,
            &projection.providers,
        ),
        dependency_drops,
    )
}

// ---------------------------------------------------------------------------------------
// Ownership and containment (CLAUDE.md invariant: `partOf` and `ownedBy` never create a path)
// ---------------------------------------------------------------------------------------

#[test]
fn adding_removing_or_shuffling_ownership_and_containment_edges_changes_no_projection() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let bare = generated(&mut rng);
        let expected = build(&bare);
        assert!(
            expected
                .dropped()
                .iter()
                .all(|edge| DEPENDENCY_CLASSES.contains(&edge.class)),
            "seed {seed}"
        );

        // Added.
        let attributes = attribute_edges(&mut rng, &bare);
        let mut with = bare.clone();
        with.edges.extend(attributes.iter().cloned());
        let added = build(&with);
        assert_eq!(results(&added), results(&expected), "seed {seed}: added");
        assert_eq!(
            added.dropped().len(),
            expected.dropped().len() + attributes.len(),
            "seed {seed}: every attribute edge is listed as left out"
        );

        // Shuffled among the dependency edges.
        rng.shuffle(&mut with.edges);
        assert_eq!(build(&with), added, "seed {seed}: shuffled");

        // Removed, some then all.
        let mut fewer = with.clone();
        let mut kept = 0;
        fewer.edges.retain(|edge| {
            DEPENDENCY_CLASSES.contains(&edge.class) || {
                kept += 1;
                kept % 2 == 0
            }
        });
        assert_eq!(
            results(&build(&fewer)),
            results(&expected),
            "seed {seed}: some removed"
        );
        fewer
            .edges
            .retain(|edge| DEPENDENCY_CLASSES.contains(&edge.class));
        assert_eq!(build(&fewer), expected, "seed {seed}: all removed");

        // Another set altogether.
        let mut other = bare.clone();
        other.edges.extend(attribute_edges(&mut rng, &bare));
        assert_eq!(
            results(&build(&other)),
            results(&expected),
            "seed {seed}: replaced"
        );
    }
}

#[test]
fn an_attribute_edge_between_two_nodes_of_d_joins_them_in_no_projection() {
    let (a, b, team) = (
        "component:default/a",
        "component:default/b",
        "group:default/team",
    );
    let projection = build(&content(
        vec![
            node(a, Some("service")),
            node(b, Some("service")),
            node(team, None),
        ],
        vec![
            edge(a, EdgeClass::Containment, b),
            edge(b, EdgeClass::Ownership, a),
            edge(a, EdgeClass::Ownership, team),
            edge(b, EdgeClass::Ownership, team),
        ],
    ));
    assert_eq!(projection.node_count(), 2);
    assert!(projection.edges().is_empty());
    assert!(projection.pairs().is_empty());
    assert!(projection.links().is_empty());
    for ix in projection.node_indices() {
        assert!(projection.neighbours(ix).is_empty());
    }
    assert_eq!(projection.dropped_for(DropReason::Containment).count(), 1);
    assert_eq!(projection.dropped_for(DropReason::Ownership).count(), 3);
}

// ---------------------------------------------------------------------------------------
// Determinism
// ---------------------------------------------------------------------------------------

#[test]
fn the_order_of_the_nodes_and_edges_of_the_content_changes_nothing() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let mut content = generated(&mut rng);
        content.edges.extend(attribute_edges(&mut rng, &content));
        let expected = build(&content);
        for _ in 0..3 {
            rng.shuffle(&mut content.nodes);
            rng.shuffle(&mut content.edges);
            assert_eq!(build(&content), expected, "seed {seed}");
        }
    }
}

#[test]
fn everything_is_in_id_order() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = generated(&mut rng);
        let projection = build(&content);

        assert!(
            projection
                .nodes()
                .windows(2)
                .all(|pair| pair[0].id < pair[1].id)
        );
        for (position, node) in projection.nodes().iter().enumerate() {
            assert_eq!(projection.index_of(&node.id), Some(NodeIx(position)));
        }
        assert!(
            projection
                .edges()
                .windows(2)
                .all(|pair| pair[0].id < pair[1].id)
        );
        assert!(
            projection
                .pairs()
                .windows(2)
                .all(|pair| (pair[0].source, pair[0].target) < (pair[1].source, pair[1].target))
        );
        assert!(
            projection
                .links()
                .windows(2)
                .all(|pair| (pair[0].a, pair[0].b) < (pair[1].a, pair[1].b))
        );
        assert!(projection.links().iter().all(|link| link.a < link.b));
        assert!(
            projection
                .dropped()
                .windows(2)
                .all(|pair| pair[0].id < pair[1].id)
        );
        for ix in projection.node_indices() {
            let targets: Vec<NodeIx> = projection.requirements(ix).collect();
            let sources: Vec<NodeIx> = projection.dependents(ix).collect();
            assert!(
                targets.windows(2).all(|pair| pair[0] < pair[1]),
                "seed {seed}"
            );
            assert!(
                sources.windows(2).all(|pair| pair[0] < pair[1]),
                "seed {seed}"
            );
            assert!(
                projection
                    .neighbours(ix)
                    .windows(2)
                    .all(|pair| pair[0] < pair[1]),
                "seed {seed}"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------
// What the three projections are, on generated contents
// ---------------------------------------------------------------------------------------

#[test]
fn every_stored_edge_is_in_d_or_listed_as_left_out_and_d_follows_the_order_of_operations() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let mut content = generated(&mut rng);
        content.edges.extend(attribute_edges(&mut rng, &content));
        let projection = build(&content);

        // The provider sets, read from the content as it is.
        let mut providers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for edge in &content.edges {
            if edge.class == EdgeClass::ApiProvision {
                providers
                    .entry(&edge.source)
                    .or_default()
                    .push(&edge.target);
            }
        }
        for edge in &content.edges {
            let kept = projection.edges().iter().any(|kept| kept.id == edge.id);
            let reasons: Vec<DropReason> = projection
                .dropped()
                .iter()
                .filter(|dropped| dropped.id == edge.id)
                .map(|dropped| dropped.reason)
                .collect();
            let sole = providers
                .get(edge.target.as_str())
                .is_some_and(|providers| providers == &[edge.source.as_str()]);
            let expected = match edge.class {
                EdgeClass::Containment => Some(DropReason::Containment),
                EdgeClass::Ownership => Some(DropReason::Ownership),
                _ if edge.source == edge.target => Some(DropReason::SelfRelation),
                _ if sole => Some(DropReason::SoleProviderSelfConsumption),
                _ => None,
            };
            assert_eq!(kept, expected.is_none(), "seed {seed}: {}", edge.id);
            assert_eq!(
                reasons,
                expected.into_iter().collect::<Vec<_>>(),
                "seed {seed}: {}",
                edge.id
            );
        }
        assert_eq!(
            projection.edges().len() + projection.dropped().len(),
            content.edges.len(),
            "seed {seed}"
        );
    }
}

#[test]
fn d_simple_and_u_merge_d_and_lose_no_edge() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let projection = build(&generated(&mut rng));

        // Every D edge is in exactly one pair, between the same ends.
        let mut seen = vec![0; projection.edges().len()];
        for pair in projection.pairs() {
            assert!(!pair.edges.is_empty());
            assert_ne!(pair.source, pair.target, "seed {seed}");
            for edge in &pair.edges {
                seen[edge.0] += 1;
                let edge = projection.edge(*edge);
                assert_eq!((edge.source, edge.target), (pair.source, pair.target));
            }
        }
        assert!(seen.iter().all(|&count| count == 1), "seed {seed}");

        // Every pair is in exactly one link, between the same ends, whatever its direction.
        let mut seen = vec![0; projection.pairs().len()];
        for link in projection.links() {
            assert!((1..=2).contains(&link.pairs.len()), "seed {seed}");
            for pair in &link.pairs {
                seen[pair.0] += 1;
                let pair = projection.pair(*pair);
                assert!(
                    (pair.source, pair.target) == (link.a, link.b)
                        || (pair.source, pair.target) == (link.b, link.a)
                );
            }
        }
        assert!(seen.iter().all(|&count| count == 1), "seed {seed}");

        // The adjacency lists say the same as the edge lists.
        for (position, pair) in projection.pairs().iter().enumerate() {
            let ix = PairIx(position);
            assert!(projection.outgoing(pair.source).contains(&ix));
            assert!(projection.incoming(pair.target).contains(&ix));
            assert_eq!(projection.pair_between(pair.source, pair.target), Some(ix));
            assert!(projection.neighbours(pair.source).contains(&pair.target));
            assert!(projection.neighbours(pair.target).contains(&pair.source));
        }
        let listed: usize = projection
            .node_indices()
            .map(|ix| projection.outgoing(ix).len())
            .sum();
        assert_eq!(listed, projection.pairs().len(), "seed {seed}");
        let listed: usize = projection
            .node_indices()
            .map(|ix| projection.incoming(ix).len())
            .sum();
        assert_eq!(listed, projection.pairs().len(), "seed {seed}");
        let listed: usize = projection
            .node_indices()
            .map(|ix| projection.neighbours(ix).len())
            .sum();
        assert_eq!(listed, 2 * projection.links().len(), "seed {seed}");
    }
}

#[test]
fn the_mask_flags_nodes_and_removes_no_edge() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = generated(&mut rng);
        let masked = build(&content);
        let unmasked =
            Projection::build(&content, &AnalysisConfig::excluding(Vec::<String>::new()))
                .expect("a projection");

        assert_eq!(unmasked.masked_count(), 0);
        assert_eq!(masked.edges(), unmasked.edges(), "seed {seed}");
        assert_eq!(masked.pairs(), unmasked.pairs(), "seed {seed}");
        assert_eq!(masked.links(), unmasked.links(), "seed {seed}");
        assert_eq!(masked.dropped(), unmasked.dropped(), "seed {seed}");
        for node in &content.nodes {
            let Some(ix) = masked.index_of(&node.id) else {
                continue;
            };
            let library =
                node.kind == "component" && node.entity_type.as_deref() == Some("library");
            assert_eq!(masked.is_masked(ix), library, "seed {seed}: {}", node.id);
        }
        assert_eq!(
            masked.unmasked_count() + masked.masked_count(),
            masked.node_count()
        );
        // A masked node is never a consumer.
        for api in masked.node_indices() {
            assert!(
                masked
                    .consumers(api)
                    .iter()
                    .all(|&consumer| !masked.is_masked(consumer)),
                "seed {seed}"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------
// Corners
// ---------------------------------------------------------------------------------------

#[test]
fn only_a_component_is_masked_by_its_type() {
    let projection = build(&content(
        vec![
            node("api:default/a", Some("library")),
            node("component:default/c", Some("library")),
            node("component:default/near", Some("Library")),
            node("component:default/untyped", None),
            node("resource:default/r", Some("library")),
        ],
        Vec::new(),
    ));
    let masked: Vec<&str> = projection
        .masked()
        .map(|ix| projection.node(ix).id.as_str())
        .collect();
    assert_eq!(masked, ["component:default/c"]);
    assert_eq!(projection.unmasked_count(), 4);
}

#[test]
fn a_masked_sole_provider_is_still_the_sole_provider() {
    // The provider set is read before the mask: the library is the only provider, so its
    // own consumption is left out, as for any other component.
    let (api, lib) = ("api:default/a", "component:default/lib");
    let projection = build(&content(
        vec![node(api, None), node(lib, Some("library"))],
        vec![
            edge(api, EdgeClass::ApiProvision, lib),
            edge(lib, EdgeClass::ApiConsumption, api),
        ],
    ));
    assert_eq!(projection.edges().len(), 1);
    assert_eq!(projection.edges()[0].class, EdgeClass::ApiProvision);
    assert_eq!(
        projection
            .dropped_for(DropReason::SoleProviderSelfConsumption)
            .collect::<Vec<_>>(),
        [format!("{lib} api-consumption {api}")]
    );
}

#[test]
fn a_sole_provider_loses_every_class_of_edge_to_its_own_api_and_no_other_edge() {
    let (api, other, svc, user) = (
        "api:default/a",
        "api:default/other",
        "component:default/svc",
        "component:default/user",
    );
    let projection = build(&content(
        vec![
            node(api, None),
            node(other, None),
            node(svc, None),
            node(user, None),
        ],
        vec![
            edge(api, EdgeClass::ApiProvision, svc),
            edge(svc, EdgeClass::ApiConsumption, api),
            edge(svc, EdgeClass::Technical, api),
            // `other` has no declared provider: `svc` is a plain consumer of it.
            edge(svc, EdgeClass::ApiConsumption, other),
            edge(user, EdgeClass::ApiConsumption, api),
            edge(user, EdgeClass::Technical, api),
        ],
    ));
    assert_eq!(
        projection
            .dropped_for(DropReason::SoleProviderSelfConsumption)
            .collect::<Vec<_>>(),
        [
            format!("{svc} api-consumption {api}"),
            format!("{svc} technical {api}"),
        ]
    );
    assert_eq!(projection.edges().len(), 4);
    let ix = |id: &str| projection.index_of(id).expect("a node");
    assert_eq!(projection.consumers(ix(api)), [ix(user)]);
    assert_eq!(projection.consumers(ix(other)), [ix(svc)]);
    assert!(projection.consumers(ix(svc)).is_empty());
    assert_eq!(projection.declared_providers(ix(api)), [svc.to_owned()]);
    assert!(projection.declared_providers(ix(other)).is_empty());
    assert!(!projection.is_multi_provider_api(ix(api)));
}

#[test]
fn a_masked_source_is_not_a_consumer() {
    let (api, lib, svc) = (
        "api:default/a",
        "component:default/lib",
        "component:default/svc",
    );
    let projection = build(&content(
        vec![node(api, None), node(lib, Some("library")), node(svc, None)],
        vec![
            edge(lib, EdgeClass::ApiConsumption, api),
            edge(svc, EdgeClass::Technical, api),
        ],
    ));
    let ix = |id: &str| projection.index_of(id).expect("a node");
    assert_eq!(projection.consumers(ix(api)), [ix(svc)]);
    // The edge of the masked node is in D all the same.
    assert_eq!(
        projection.pair_between(ix(lib), ix(api)).map(|pair| pair.0),
        Some(0)
    );
}

#[test]
fn a_dependency_edge_with_an_end_that_is_not_a_node_of_d_is_left_out() {
    let (svc, team) = ("component:default/svc", "group:default/team");
    let projection = build(&content(
        vec![node(svc, None), node(team, None)],
        vec![
            edge(svc, EdgeClass::Technical, team),
            edge(svc, EdgeClass::Infrastructure, "resource:default/absent"),
            edge(svc, EdgeClass::Unknown, svc),
        ],
    ));
    assert!(projection.edges().is_empty());
    assert_eq!(
        projection
            .dropped_for(DropReason::EndOutsideProjection)
            .count(),
        2
    );
    assert_eq!(
        projection.dropped_for(DropReason::UnknownRelation).count(),
        1
    );
    assert_eq!(projection.index_of(team), None);
}

#[test]
fn opposite_edges_are_two_pairs_and_one_link() {
    let (a, b) = ("component:default/a", "component:default/b");
    let projection = build(&content(
        vec![node(a, None), node(b, None)],
        vec![
            edge(a, EdgeClass::Technical, b),
            edge(b, EdgeClass::Technical, a),
        ],
    ));
    assert_eq!(projection.pairs().len(), 2);
    assert_eq!(projection.links().len(), 1);
    assert_eq!(projection.links()[0].pairs, [PairIx(0), PairIx(1)]);
    assert_eq!(
        projection.link_edge_ids(LinkIx(0)),
        [format!("{a} technical {b}"), format!("{b} technical {a}")]
    );
}

#[test]
fn duplicate_ids_are_refused() {
    let a = "component:default/a";
    let twice = content(vec![node(a, None), node(a, Some("service"))], Vec::new());
    assert_eq!(
        Projection::build(&twice, &AnalysisConfig::default()),
        Err(ProjectionError::DuplicateNode(a.to_owned()))
    );
    let b = "component:default/b";
    let twice = content(
        vec![node(a, None), node(b, None)],
        vec![
            edge(a, EdgeClass::Technical, b),
            edge(a, EdgeClass::Technical, b),
        ],
    );
    assert_eq!(
        Projection::build(&twice, &AnalysisConfig::default()),
        Err(ProjectionError::DuplicateEdge(format!("{a} technical {b}")))
    );
}

#[test]
fn an_empty_content_has_empty_projections() {
    let projection = build(&content(Vec::new(), Vec::new()));
    assert_eq!(projection.node_count(), 0);
    assert_eq!(projection.unmasked_count(), 0);
    assert!(projection.edges().is_empty());
    assert!(projection.links().is_empty());
    assert_eq!(projection.pair_between(NodeIx(0), NodeIx(1)), None);
    assert!(projection.consumers(NodeIx(0)).is_empty());
}
