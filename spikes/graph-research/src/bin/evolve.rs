//! Disposable: what a comparison of two analyses says when nothing changed in production.
//! `evolve DATA`, for docs/explanation/studies/indicators-and-time.md.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use target_cli::store::{Selector, SnapshotStore};
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::model::{Content, Edge, EdgeClass, Node};

type Held = BTreeMap<String, BTreeSet<&'static str>>;

fn held(content: &Content) -> Held {
    let a = Analysis::compute(content, &AnalysisConfig::default()).unwrap();
    a.targets()
        .map(|(ix, x)| (a.projection().node(ix).id.clone(), x.labels.iter().map(|l| l.id.id()).collect()))
        .collect()
}

fn compare(name: &str, before: &Held, after: &Held) -> (usize, usize) {
    let mut by = BTreeMap::<&str, (usize, usize)>::new();
    let none = BTreeSet::new();
    for id in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
        let (b, a) = (before.get(id).unwrap_or(&none), after.get(id).unwrap_or(&none));
        for l in a.difference(b) { by.entry(l).or_default().0 += 1; }
        for l in b.difference(a) { by.entry(l).or_default().1 += 1; }
    }
    let total = by.values().fold((0, 0), |t, c| (t.0 + c.0, t.1 + c.1));
    if !name.is_empty() {
        println!("{name} gained={} lost={} by_label={by:?}", total.0, total.1);
    }
    total
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let selected = SnapshotStore::open(Path::new(&path)).select(&Selector::parse("latest")).unwrap();
    let real = &selected.snapshot.content;
    let base = held(real);
    println!("# nodes={} edges={} (labels gained and lost are counted per target and label)", real.nodes.len(), real.edges.len());

    println!("# 1. components nobody depends on are added, with no dependency");
    for count in [1, 20, 100, 300, 600] {
        let mut c = real.clone();
        let template = c.nodes.iter().find(|n| n.kind == "Component" && n.entity_type.as_deref() == Some("service")).unwrap_or_else(|| c.nodes.iter().find(|n| n.id.starts_with("component:")).unwrap()).clone();
        for i in 0..count {
            c.nodes.push(Node { id: format!("component:default/added-{i:04}"), name: format!("added-{i:04}"), ..template.clone() });
        }
        compare(&format!("added.components={count}"), &base, &held(&c.into_canonical().unwrap()));
    }

    println!("# 2. one owner starts declaring: before, none of the dependencies its entities declare was in the catalog");
    let owner: BTreeMap<&str, &str> = real.nodes.iter().filter_map(|n| Some((n.id.as_str(), n.owner.as_deref()?))).collect();
    let by_owner = |e: &Edge| (!matches!(e.class, EdgeClass::Ownership | EdgeClass::Containment)).then(|| owner.get(e.declared_by.as_str()).copied()).flatten();
    let mut sizes = BTreeMap::<&str, usize>::new();
    for e in &real.edges { if let Some(o) = by_owner(e) { *sizes.entry(o).or_default() += 1; } }
    println!("# dependency edges with a known declaring owner={}, owners={}", sizes.values().sum::<usize>(), sizes.len());
    let mut owners: Vec<_> = sizes.into_iter().collect();
    owners.sort_by_key(|(o, n)| (usize::MAX - n, *o));
    let mut elsewhere = Vec::new();
    for (rank, (o, edges)) in owners.iter().take(20).enumerate() {
        let mut c = real.clone();
        c.edges.retain(|e| by_owner(e) != Some(o));
        let before = held(&c.into_canonical().unwrap());
        let (gained, lost) = compare("", &before, &base);
        let none = BTreeSet::new();
        let others = base.iter().filter(|(id, labels)| owner.get(id.as_str()) != Some(o) && *labels != before.get(*id).unwrap_or(&none)).count();
        elsewhere.push(others);
        println!("declares.owner_rank={} edges={edges} labels_gained={gained} labels_lost={lost} targets_of_other_owners_changed={others}", rank + 1);
    }

    println!("# 3. the entity of each label is renamed, its relations follow");
    let spof: Vec<&String> = base.iter().filter(|(_, l)| l.contains("potential-spof")).map(|(id, _)| id).take(5).collect();
    for (i, id) in spof.iter().enumerate() {
        let to = format!("{}-renamed", id);
        let mut c = real.clone();
        for n in &mut c.nodes { if n.id == **id { n.id.clone_from(&to); } }
        c.edges = c.edges.into_iter().map(|e| {
            let swap = |s: &str| if s == id.as_str() { to.clone() } else { s.to_owned() };
            Edge::new(swap(&e.source), e.class, swap(&e.target), e.declared.clone(), swap(&e.declared_by), e.provenance.clone())
        }).collect();
        if let Some(d) = c.definitions.remove(*id) { c.definitions.insert(to.clone(), d); }
        compare(&format!("renamed.target={}", i + 1), &base, &held(&c.into_canonical().unwrap()));
    }
}
