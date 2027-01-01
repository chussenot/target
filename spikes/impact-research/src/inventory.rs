//! Section 3.3 of the brief, computed again from TARGET's own projection.
use std::collections::{BTreeMap, BTreeSet};

use target_core::config::AnalysisConfig;
use target_core::model::Content;
use target_core::projection::NodeIx;

use crate::catalog::{Catalog, Roles, kind_of, type_of};
use crate::measure::{domains, through};

pub fn run(content: &Content) {
    for (name, config) in [
        (
            "no type excluded, as the brief",
            AnalysisConfig::excluding(Vec::<String>::new()),
        ),
        (
            "default configuration, library excluded",
            AnalysisConfig::default(),
        ),
    ] {
        println!("## {name}");
        // The roles play no part here.
        let none: Roles = content
            .nodes
            .iter()
            .map(|n| {
                (
                    (kind_of(n).to_owned(), type_of(n).to_owned()),
                    "unknown".to_owned(),
                )
            })
            .collect();
        report(&Catalog::with(content, &none, &config));
    }
}

fn report(c: &Catalog) {
    let p = c.p();
    let all = vec![true; p.edges().len()];
    let is = |ix: NodeIx, kind: &str| kind_of(c.node(ix)) == kind;
    println!(
        "nodes={} unmasked={} edges={} pairs={}",
        p.node_count(),
        p.unmasked_count(),
        p.edges().len(),
        p.pairs().len()
    );
    for d in p
        .dropped()
        .iter()
        .filter(|d| !["containment", "ownership"].contains(&d.class.as_str()))
    {
        println!(
            "dependency_edge_left_out class={} reason={:?}",
            d.class.as_str(),
            d.reason
        );
    }
    let resources: Vec<NodeIx> = p.node_indices().filter(|ix| is(*ix, "resource")).collect();
    println!(
        "resources={} never_required_but_require={} without_edge={}",
        resources.len(),
        resources
            .iter()
            .filter(|r| p.incoming(**r).is_empty() && !p.outgoing(**r).is_empty())
            .count(),
        resources
            .iter()
            .filter(|r| p.incoming(**r).is_empty() && p.outgoing(**r).is_empty())
            .count()
    );
    let mut to_component: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for e in p.edges() {
        if is(e.source, "resource") && is(e.target, "component") {
            *to_component
                .entry((type_of(c.node(e.source)), type_of(c.node(e.target))))
                .or_default() += 1;
        }
    }
    println!(
        "resource_to_component={} {to_component:?}",
        to_component.values().sum::<usize>()
    );
    let mut rank: Vec<(usize, &str, NodeIx)> = c
        .analysis
        .targets()
        .map(|(ix, n)| (n.blast_radius, c.id(ix), ix))
        .collect();
    rank.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    for (radius, id, ix) in rank.iter().take(8) {
        println!(
            "first {id} type={} blast_radius={radius}",
            type_of(c.node(*ix))
        );
    }
    let (mut direct, mut any, mut without_api, mut kinds) =
        (0, 0, 0, BTreeMap::<&str, usize>::new());
    for r in &resources {
        direct += usize::from(domains(c, &p.dependents(*r).collect::<Vec<_>>()).len() > 1);
        if domains(c, &c.exposed(&[*r], &all)).len() > 1 {
            any += 1;
            *kinds.entry(type_of(c.node(*r))).or_default() += 1;
        }
        without_api += usize::from(domains(c, &through(c, *r, &all, false)).len() > 1);
    }
    println!(
        "resources_exposing_two_domains direct={direct} all={any} without_api={without_api} types={kinds:?}"
    );
    let several: Vec<NodeIx> = p
        .node_indices()
        .filter(|ix| is(*ix, "api") && p.is_multi_provider_api(*ix))
        .collect();
    println!("apis_with_several_providers={}", several.len());
    let no_system = |n: &&target_core::model::Node| n.system.is_none();
    let placed = || p.node_indices().map(|ix| (ix, c.node(ix)));
    println!(
        "no_system={} of_which_with_an_edge={} no_domain={}",
        placed().filter(|(_, n)| no_system(n)).count(),
        placed()
            .filter(|(ix, n)| no_system(n)
                && !(p.incoming(*ix).is_empty() && p.outgoing(*ix).is_empty()))
            .count(),
        placed().filter(|(_, n)| n.domain.is_none()).count()
    );
    let known: BTreeSet<&str> = c
        .content
        .nodes
        .iter()
        .filter(|n| kind_of(n) == "system")
        .map(|n| n.id.as_str())
        .collect();
    let absent =
        |n: &&target_core::model::Node| n.system.as_deref().is_some_and(|s| !known.contains(s));
    println!(
        "declares_a_system_the_catalog_does_not_hold={} of_which_with_an_edge={}",
        placed().filter(|(_, n)| absent(n)).count(),
        placed()
            .filter(
                |(ix, n)| absent(n) && !(p.incoming(*ix).is_empty() && p.outgoing(*ix).is_empty())
            )
            .count()
    );
    let mut per: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, n) in placed() {
        if let Some(d) = &n.domain {
            *per.entry(d).or_default() += 1;
        }
    }
    let mut sizes: Vec<usize> = per.values().copied().collect();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    println!(
        "nodes_by_domain={sizes:?} first_three_percent={:.1}",
        100.0 * sizes.iter().take(3).sum::<usize>() as f64 / sizes.iter().sum::<usize>() as f64
    );
    let doms: BTreeMap<&str, &str> = c
        .content
        .nodes
        .iter()
        .filter(|n| kind_of(n) == "domain")
        .map(|n| (n.id.as_str(), type_of(n)))
        .collect();
    let mut shape: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for (d, t) in &doms {
        *shape
            .entry((t, c.upper.get(d).map_or("none", |u| doms[u])))
            .or_default() += 1;
    }
    println!(
        "domains_by_type_and_type_of_parent={shape:?} parents={}",
        c.upper.values().collect::<BTreeSet<_>>().len()
    );
    let systems: Vec<_> = c
        .content
        .nodes
        .iter()
        .filter(|n| kind_of(n) == "system")
        .collect();
    let mut declared: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &systems {
        *declared
            .entry(
                s.domain
                    .as_deref()
                    .map_or("none", |d| doms.get(d).copied().unwrap_or("missing")),
            )
            .or_default() += 1;
    }
    println!("systems={} by_type_of_domain={declared:?}", systems.len());
    let pairs = crate::measure::domain_pairs(c, &all);
    let mut far: BTreeSet<(&str, &str)> = BTreeSet::new();
    for ix in p.node_indices() {
        if let Some(d) = c.node(ix).domain.as_deref() {
            far.extend(
                domains(c, &c.exposed(&[ix], &all))
                    .into_iter()
                    .filter(|x| *x != d)
                    .map(|x| (x, d)),
            );
        }
    }
    println!("domain_pairs_through_any_number_of_edges={}", far.len());
    println!(
        "domain_pairs_of_one_edge={} groups={:?}",
        pairs.len(),
        crate::measure::cycles(&pairs)
    );
}
