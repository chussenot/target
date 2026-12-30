//! Every result of [`Closures`] against its definition: one traversal of [`Reach`] per
//! node, on the generated catalogs of the projection tests (cycles, masked nodes, APIs with
//! several providers) and on the corners they do not hold.

use std::collections::BTreeSet;

use super::*;
use crate::metrics::Attributes;
use crate::metrics::reach::Reach;
use crate::model::{Content, EdgeClass};
use crate::projection::tests::{Rng, SEEDS, build, content, edge, generated, node};

/// One attribute of the nodes of a projection as numbers, in the order of its values.
struct Numbered {
    of: Vec<Option<usize>>,
    values: usize,
}

fn numbered(projection: &Projection, read: impl Fn(NodeIx) -> Option<String>) -> Numbered {
    let names: BTreeSet<String> = projection.node_indices().filter_map(&read).collect();
    let names: Vec<String> = names.into_iter().collect();
    Numbered {
        of: projection
            .node_indices()
            .map(|ix| read(ix).and_then(|name| names.binary_search(&name).ok()))
            .collect(),
        values: names.len(),
    }
}

/// Holds every result of the closures of `content` to the traversals of `Reach`.
fn check(content: &Content, what: &str) {
    let projection = build(content);
    let attributes = Attributes::read(&projection, content);
    let numbered = [
        numbered(&projection, |ix| attributes.system(ix).map(str::to_owned)),
        numbered(&projection, |ix| attributes.domain(ix).map(str::to_owned)),
        numbered(&projection, |ix| attributes.owner(ix).map(str::to_owned)),
    ];
    let given: Vec<Attribute<'_>> = numbered
        .iter()
        .map(|attribute| Attribute {
            of: &attribute.of,
            values: attribute.values,
        })
        .collect();
    let closures = Closures::compute(&projection, &given);
    let mut reach = Reach::new(&projection, &attributes);

    for ix in projection.node_indices() {
        let id = &projection.node(ix).id;
        let Some(dependents) = reach.transitive_dependents(ix) else {
            assert!(projection.is_masked(ix));
            assert_eq!(closures.dependents(ix), None, "{what}, {id}");
            assert_eq!(closures.exposure(ix), None, "{what}, {id}");
            continue;
        };
        let found = closures.dependents(ix).expect("an unmasked node");
        assert_eq!(found.blast_radius, dependents.len(), "{what}, {id}");
        let through: Vec<NodeIx> = dependents
            .iter()
            .copied()
            .filter(|&node| projection.is_multi_provider_api(node))
            .collect();
        assert_eq!(found.through_multi_provider_api, through, "{what}, {id}");
        for (attribute, distinct) in numbered.iter().zip(&found.distinct) {
            let expected: BTreeSet<usize> = dependents
                .iter()
                .filter_map(|node| attribute.of[node.0])
                .collect();
            let expected: Vec<usize> = expected.into_iter().collect();
            assert_eq!(distinct, &expected, "{what}, {id}");
        }
        assert_eq!(found.distinct.len(), numbered.len());
        assert_eq!(
            closures.exposure(ix),
            reach.transitive_requirements(ix).map(|nodes| nodes.len()),
            "{what}, {id}"
        );
    }
    assert_eq!(closures.dependents(NodeIx(projection.node_count())), None);
    assert_eq!(closures.exposure(NodeIx(projection.node_count())), None);
}

/// A generated catalog whose nodes declare, or not, an owner, a system and a domain.
fn with_attributes(rng: &mut Rng, mut content: Content) -> Content {
    for node in &mut content.nodes {
        if rng.chance(70) {
            node.owner = Some(format!("group:default/g{}", rng.below(4)));
        }
        if rng.chance(70) {
            let system = rng.below(5);
            node.system = Some(format!("system:default/s{system}"));
            if system > 0 {
                node.domain = Some(format!("domain:default/d{}", system % 2));
            }
        }
    }
    content
}

#[test]
fn every_closure_is_the_traversal_of_its_node_on_generated_catalogs() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let content = generated(&mut rng);
        let content = with_attributes(&mut rng, content);
        check(&content, &format!("seed {seed}"));
    }
}

/// More nodes than one word of bits holds, in long chains closed into cycles and joined by
/// a few edges: rows of several words, large components, and components read by many.
#[test]
fn every_closure_is_the_traversal_of_its_node_beyond_one_word_of_nodes() {
    for seed in SEEDS {
        let mut rng = Rng(seed);
        let count = 150 + rng.below(60);
        let name = |position: usize| format!("component:default/n{position:03}");
        let mut nodes: Vec<_> = (0..count)
            .map(|position| {
                let mut node = node(&name(position), Some("service"));
                if rng.chance(10) {
                    node.entity_type = Some("library".to_owned());
                }
                node
            })
            .collect();
        let mut pairs = BTreeSet::new();
        for position in 1..count {
            // Mostly a chain towards the lower positions, now and then a step back up,
            // which closes a cycle, and a few edges anywhere.
            if !rng.chance(8) {
                pairs.insert((position, position - 1 - rng.below(position.min(3))));
            }
            if rng.chance(6) {
                pairs.insert((position - 1, position));
            }
            if rng.chance(15) {
                pairs.insert((rng.below(count), rng.below(count)));
            }
        }
        let edges = pairs
            .into_iter()
            .filter(|(source, target)| source != target)
            .map(|(source, target)| edge(&name(source), EdgeClass::Technical, &name(target)))
            .collect();
        nodes.reverse();
        let content = with_attributes(&mut rng, content(nodes, edges));
        check(&content, &format!("seed {seed}, {count} nodes"));
    }
}

/// A node's own value of an attribute is among the distinct values of its blast radius only
/// when a node of the blast radius has it: another member of its cycle, or a node outside.
#[test]
fn a_nodes_own_value_counts_only_when_a_dependent_has_it() {
    let service = |name: &str, system: &str| {
        let mut node = node(&format!("component:default/{name}"), Some("service"));
        node.system = Some(format!("system:default/{system}"));
        node
    };
    let requires = |source: &str, target: &str| {
        edge(
            &format!("component:default/{source}"),
            EdgeClass::Technical,
            &format!("component:default/{target}"),
        )
    };
    // `a`, `b` and `c` are a cycle; `d` requires it; `e` is required by it.
    let content = content(
        vec![
            service("a", "one"),
            service("b", "one"),
            service("c", "two"),
            service("d", "three"),
            service("e", "four"),
        ],
        vec![
            requires("a", "b"),
            requires("b", "c"),
            requires("c", "a"),
            requires("d", "a"),
            requires("c", "e"),
        ],
    );
    check(&content, "the cycle");

    let projection = build(&content);
    let attributes = Attributes::read(&projection, &content);
    let systems = numbered(&projection, |ix| attributes.system(ix).map(str::to_owned));
    let closures = Closures::compute(
        &projection,
        &[Attribute {
            of: &systems.of,
            values: systems.values,
        }],
    );
    let distinct = |name: &str| {
        let ix = projection
            .index_of(&format!("component:default/{name}"))
            .expect("a node");
        let found = closures.dependents(ix).expect("unmasked");
        (found.blast_radius, found.distinct[0].clone())
    };
    // The systems in order: four, one, three, two.
    assert_eq!(
        distinct("a"),
        (3, vec![1, 2, 3]),
        "`b` is of system one too"
    );
    assert_eq!(distinct("c"), (3, vec![1, 2]), "`c` alone is of system two");
    assert_eq!(distinct("d"), (0, vec![]));
    assert_eq!(
        distinct("e"),
        (4, vec![1, 2, 3]),
        "`e` alone is of system four"
    );
}

#[test]
fn a_projection_without_nodes_or_without_edges_has_empty_closures() {
    check(&content(Vec::new(), Vec::new()), "nothing");
    let alone = content(
        vec![node("component:default/alone", Some("service"))],
        Vec::new(),
    );
    check(&alone, "one node");
}
