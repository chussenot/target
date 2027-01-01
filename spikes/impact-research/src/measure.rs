//! The questions of the three studies, one name each.
use std::collections::{BTreeMap, BTreeSet};

use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::dto::targets::LabelId;
use target_core::model::{Content, EdgeClass};
use target_core::projection::{EdgeIx, NodeIx};

use crate::catalog::{Catalog, READINGS, Roles, class_id, kind_of, open, readings, type_of};
use crate::chain::{bucket, place, scenarios};

pub fn domains<'a>(c: &'a Catalog, nodes: &[NodeIx]) -> BTreeSet<&'a str> {
    nodes
        .iter()
        .filter_map(|n| c.node(*n).domain.as_deref())
        .collect()
}

/// What a node exposes with the edges of an API, or without them.
pub fn through(c: &Catalog, r: NodeIx, open: &[bool], api: bool) -> Vec<NodeIx> {
    let open: Vec<bool> = open
        .iter()
        .enumerate()
        .map(|(e, o)| {
            *o && (api
                || !matches!(
                    c.p().edge(EdgeIx(e)).class,
                    EdgeClass::ApiConsumption | EdgeClass::ApiProvision
                ))
        })
        .collect();
    c.exposed(&[r], &open)
}
pub fn domain_pairs(c: &Catalog, open: &[bool]) -> BTreeMap<(String, String), usize> {
    let mut out = BTreeMap::new();
    for (i, e) in c.p().edges().iter().enumerate() {
        if let (true, Some(a), Some(b)) =
            (open[i], &c.node(e.source).domain, &c.node(e.target).domain)
            && a != b
        {
            *out.entry((a.clone(), b.clone())).or_default() += 1;
        }
    }
    out
}
/// The groups of domains that require each other, directly or not.
pub fn cycles(pairs: &BTreeMap<(String, String), usize>) -> Vec<Vec<String>> {
    let names: BTreeSet<&String> = pairs.keys().flat_map(|(a, b)| [a, b]).collect();
    let reach = |from: &String| {
        let mut seen = BTreeSet::new();
        let mut q = vec![from.clone()];
        while let Some(x) = q.pop() {
            for (a, b) in pairs.keys() {
                if *a == x && seen.insert(b.clone()) {
                    q.push(b.clone());
                }
            }
        }
        seen
    };
    let all: BTreeMap<&String, BTreeSet<String>> = names.iter().map(|n| (*n, reach(n))).collect();
    let mut out: BTreeSet<Vec<String>> = BTreeSet::new();
    for (n, r) in &all {
        if r.contains(*n) {
            out.insert(
                all.iter()
                    .filter(|(m, s)| r.contains(**m) && s.contains(*n))
                    .map(|(m, _)| m.rsplit('/').next().unwrap().to_owned())
                    .collect(),
            );
        }
    }
    out.into_iter().collect()
}

fn counted(c: &Catalog, v: Vec<NodeIx>) -> Vec<NodeIx> {
    v.into_iter().filter(|n| bucket(&c.role[n.0]) < 2).collect()
}
fn is_target(c: &Catalog, ix: NodeIx) -> bool {
    bucket(&c.role[ix.0]) < 2 && !c.p().is_masked(ix)
}
type Rank = Vec<(usize, String)>;
fn sorted(mut v: Rank) -> Rank {
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v
}
fn today(a: &Analysis) -> Rank {
    sorted(
        a.targets()
            .map(|(ix, n)| (n.blast_radius, a.projection().node(ix).id.clone()))
            .collect(),
    )
}
fn under(c: &Catalog, open: &[bool]) -> Rank {
    sorted(
        c.p()
            .node_indices()
            .filter(|ix| is_target(c, *ix))
            .map(|ix| {
                (
                    counted(c, c.exposed(&[ix], open)).len(),
                    c.id(ix).to_owned(),
                )
            })
            .collect(),
    )
}
type Labels = BTreeMap<&'static str, BTreeSet<String>>;
fn labels(a: &Analysis) -> Labels {
    let mut out: Labels = LabelId::ALL
        .iter()
        .map(|l| (l.id(), BTreeSet::new()))
        .collect();
    for (ix, n) in a.targets() {
        for l in &n.labels {
            out.get_mut(l.id.id())
                .unwrap()
                .insert(a.projection().node(ix).id.clone());
        }
    }
    out
}
fn ty<'a>(c: &'a Catalog, id: &str) -> &'a str {
    type_of(c.nodes[id])
}
fn types(c: &Catalog, ids: &BTreeSet<&String>) -> String {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for i in ids {
        *m.entry(format!("{}/{}", c.nodes[i.as_str()].kind, ty(c, i)))
            .or_default() += 1;
    }
    format!("{m:?}")
}

fn compare(c: &Catalog, name: &str, before: &Rank, after: &Rank) {
    let top = |r: &Rank| {
        r.iter()
            .take(50)
            .map(|x| x.1.clone())
            .collect::<BTreeSet<_>>()
    };
    let (b, a) = (top(before), top(after));
    println!(
        "{name}: first_50 leave={} enter={}",
        b.difference(&a).count(),
        a.difference(&b).count()
    );
    println!("  leave {}", types(c, &b.difference(&a).collect()));
    println!("  enter {}", types(c, &a.difference(&b).collect()));
    println!(
        "  first {}",
        after
            .iter()
            .take(6)
            .map(|(n, id)| format!("{}[{}]={n}", id.rsplit('/').next().unwrap(), ty(c, id)))
            .collect::<Vec<_>>()
            .join(" ")
    );
}
fn compare_labels(c: &Catalog, name: &str, before: &Labels, after: &Labels) {
    for (l, b) in before {
        let a = &after[l];
        let (lost, gained) = (
            b.difference(a).collect::<BTreeSet<_>>(),
            a.difference(b).collect::<BTreeSet<_>>(),
        );
        if !lost.is_empty() || !gained.is_empty() {
            println!(
                "{name}: label={l} before={} after={} lost={} {} gained={} {}",
                b.len(),
                a.len(),
                lost.len(),
                types(c, &lost),
                gained.len(),
                types(c, &gained)
            );
        }
    }
}
fn cut(c: &Catalog, open: &[bool]) -> Analysis {
    let edges: BTreeSet<EdgeIx> = open
        .iter()
        .enumerate()
        .filter(|(_, o)| !**o)
        .map(|(e, _)| EdgeIx(e))
        .collect();
    c.analysis
        .without(c.content, &BTreeSet::new(), &edges, true, None)
}

pub fn run(content: &Content, roles: &Roles, table: &str, what: &str) {
    let c = Catalog::new(content, roles);
    let read = readings(&c, table);
    match what {
        "ranking" => ranking(&c, &read),
        "weights" => weights(&c, &read, table),
        "shared" => shared(&c, &read),
        "apis" => apis(&c, &read),
        "direction" => direction(&c),
        "containment" => containment(&c, &read),
        "remedies" => remedies(&c, content, roles, &read),
        "summary" => summary(&c, &read),
        "scenario" => scenario(&c, &read),
        "products" => products(&c, &read),
        _ => panic!("{what}"),
    }
}

/// One line to compare two tables of roles.
fn summary(c: &Catalog, read: &[String]) {
    let n = |r: &str| read.iter().filter(|x| *x == r).count();
    println!(
        "edges: carries={} does-not-carry={} unknown={}",
        n("carries"),
        n("does-not-carry"),
        n("unknown")
    );
    let (wide, narrow) = (open(read, "with-unknown"), open(read, "carries"));
    let (mut total, mut sums, mut same, mut across) = (0, [0; 2], 0, [0; 2]);
    for s in scenarios(c)
        .iter()
        .filter(|s| s.removed.len() == 1 && is_target(c, s.removed[0]))
    {
        total += 1;
        let sets = [&wide, &narrow].map(|o| counted(c, c.exposed(&s.removed, o)));
        same += usize::from(sets[0] == sets[1]);
        for (i, set) in sets.iter().enumerate() {
            sums[i] += set.len();
            across[i] += usize::from(
                domains(c, set)
                    .iter()
                    .any(|d| Some(*d) != c.node(s.removed[0]).domain.as_deref()),
            );
        }
    }
    println!(
        "scenarios={total} exposures with_unknown={} without={} scenarios_the_same_with_and_without={same} exposing_another_domain with_unknown={} without={}",
        sums[0], sums[1], across[0], across[1]
    );
    let r = under(c, &wide);
    println!(
        "first {}",
        r.iter()
            .take(6)
            .map(|(n, id)| format!("{}[{}]={n}", id.rsplit('/').next().unwrap(), ty(c, id)))
            .collect::<Vec<_>>()
            .join(" ")
    );
}

fn ranking(c: &Catalog, read: &[String]) {
    let (base, held) = (today(&c.analysis), labels(&c.analysis));
    println!(
        "# 50 first targets of today against the 50 first under a reading; a target is counted when it serves, or may"
    );
    println!(
        "today: first {}",
        base.iter()
            .take(6)
            .map(|(n, id)| format!("{}[{}]={n}", id.rsplit('/').next().unwrap(), ty(c, id)))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for reading in &READINGS[1..] {
        let o = open(read, reading);
        let r = under(c, &o);
        compare(c, reading, &base, &r);
        let fifth = |r: &Rank| {
            (
                r.iter().filter(|x| x.0 >= 5).count(),
                r.iter().map(|x| x.0).sum::<usize>(),
            )
        };
        println!(
            "  targets_exposing_5_or_more={} sum_of_exposures={}  today {:?}",
            fifth(&r).0,
            fifth(&r).1,
            fifth(&base)
        );
        compare_labels(c, reading, &held, &labels(&cut(c, &o)));
    }
    first_rows(c, read);
}

fn first_rows(c: &Catalog, read: &[String]) {
    println!(
        "# the 50 first of today: blast radius (upper bound), then what it exposes that serves, or may, with the unknown readings and without"
    );
    println!("rank\ttarget\ttype\trole\ttoday\twith_unknown\twithout");
    let [wide, narrow] = ["with-unknown", "carries"].map(|r| open(read, r));
    for (i, (n, id)) in today(&c.analysis).iter().take(50).enumerate() {
        let ix = c.p().index_of(id).unwrap();
        let [w, s] = [&wide, &narrow].map(|o| counted(c, c.exposed(&[ix], o)).len());
        println!(
            "{}\t{}\t{}\t{}\t{n}\t{w}\t{s}",
            i + 1,
            c.short(ix),
            ty(c, id),
            c.role[ix.0]
        );
    }
}

/// Scenarios of one entity, and what moves when a family of edges is closed, then opened.
fn moves(c: &Catalog, base: &[bool], family: &[bool]) -> String {
    let single: Vec<NodeIx> = scenarios(c)
        .into_iter()
        .filter(|s| s.removed.len() == 1)
        .map(|s| s.removed[0])
        .filter(|ix| is_target(c, *ix))
        .collect();
    let with = |on: bool| {
        base.iter()
            .zip(family)
            .map(|(b, f)| if *f { on } else { *b })
            .collect::<Vec<_>>()
    };
    let (shut, free) = (with(false), with(true));
    let (mut moved, mut exposures, mut doms) = (0, 0, 0);
    for ix in &single {
        let (a, b) = (
            counted(c, c.exposed(&[*ix], &shut)),
            counted(c, c.exposed(&[*ix], &free)),
        );
        if a != b {
            moved += 1;
            exposures += b.len() - a.len();
            doms += usize::from(domains(c, &a) != domains(c, &b));
        }
    }
    format!(
        "edges={} scenarios_that_move={moved} of={} exposures_that_move={exposures} scenarios_whose_domains_move={doms}",
        family.iter().filter(|x| **x).count(),
        single.len()
    )
}

fn weights(c: &Catalog, read: &[String], table: &str) {
    let p = c.p();
    let wide = open(read, "with-unknown");
    println!(
        "# closed, then opened: how many exposures of one entity change. Base: every reading but does-not-carry"
    );
    println!(
        "## 1. what the roles settle: TARGET's own blast radius with and without the edges that do not carry, every target"
    );
    let after = cut(c, &wide);
    let (mut moved, mut sum) = (0, 0);
    for (ix, n) in c.analysis.targets() {
        let a = after.node_by_id(c.id(ix)).unwrap().blast_radius;
        if a != n.blast_radius {
            moved += 1;
            sum += n.blast_radius - a;
        }
    }
    println!(
        "does-not-carry edges={} targets_that_move={moved} exposures_that_move={sum}",
        wide.iter().filter(|o| !**o).count()
    );
    println!("## 2. each unknown row of the table, alone, then the rows of one question together");
    let rows = crate::catalog::rows(table);
    for r in rows.iter().filter(|r| r[4] == "unknown") {
        let f: Vec<bool> = c
            .family
            .iter()
            .map(|f| f.0 == r[0] && f.1 == r[1] && f.2 == r[2] && f.3 == r[3])
            .collect();
        println!(
            "{} {} {} {}: {}",
            r[0],
            r[1],
            r[2],
            r[3],
            moves(c, &wide, &f)
        );
    }
    let who = |n: &str| -> Vec<bool> {
        c.family
            .iter()
            .map(|f| {
                rows.iter().any(|r| {
                    r[4] == "unknown"
                        && f.0 == r[0]
                        && f.1 == r[1]
                        && f.2 == r[2]
                        && f.3 == r[3]
                        && r[7].starts_with(n)
                })
            })
            .collect()
    };
    for n in [
        "the team that owns the deployment tool",
        "the operator",
        "the owner of the source",
    ] {
        println!("all that {n} can confirm: {}", moves(c, &wide, &who(n)));
    }
    println!("## 2b. one unknown type at a time: every unknown edge that touches it");
    let mut kinds: BTreeMap<String, Vec<bool>> = BTreeMap::new();
    for (i, e) in p
        .edges()
        .iter()
        .enumerate()
        .filter(|(i, _)| read[*i] == "unknown")
    {
        for x in [e.source, e.target] {
            if c.role[x.0] == "unknown" {
                kinds
                    .entry(format!("{}/{}", kind_of(c.node(x)), type_of(c.node(x))))
                    .or_insert_with(|| vec![false; read.len()])[i] = true;
            }
        }
    }
    let mut lines: Vec<(usize, String)> = kinds
        .iter()
        .map(|(k, f)| {
            let m = moves(c, &wide, f);
            (
                m.split("exposures_that_move=")
                    .nth(1)
                    .unwrap()
                    .split(' ')
                    .next()
                    .unwrap()
                    .parse()
                    .unwrap(),
                format!("{k}: {m}"),
            )
        })
        .collect();
    lines.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, l) in lines {
        println!("{l}");
    }
    println!("## 3. each property, on the edges it applies to");
    let carried: Vec<bool> = read.iter().map(|r| r == "carries").collect();
    let on = |f: &dyn Fn(usize) -> bool| {
        (0..read.len())
            .map(|e| carried[e] && f(e))
            .collect::<Vec<_>>()
    };
    let class = |e: usize| class_id(p.edge(EdgeIx(e)).class);
    let api = |e: usize| {
        let e = p.edge(EdgeIx(e));
        if e.class == EdgeClass::ApiConsumption {
            ty(c, c.id(e.target))
        } else {
            ty(c, c.id(e.source))
        }
    };
    let by: BTreeMap<&str, (&str, &str)> = c
        .content
        .edges
        .iter()
        .map(|e| (e.id.as_str(), (e.declared_by.as_str(), e.source.as_str())))
        .collect();
    println!(
        "hard or soft, required, propagates: {}",
        moves(c, &wide, &on(&|_| true))
    );
    println!(
        "calls, on an API: {}",
        moves(c, &wide, &on(&|e| class(e) == "api-consumption"))
    );
    println!(
        "synchronous or not, on an API whose type says asyncapi: {}",
        moves(
            c,
            &wide,
            &on(&|e| class(e).starts_with("api") && api(e) == "asyncapi")
        )
    );
    println!(
        "  of which consumption: {}",
        moves(
            c,
            &wide,
            &on(&|e| class(e) == "api-consumption" && api(e) == "asyncapi")
        )
    );
    println!(
        "reads, writes, publishes, on a resource: {}",
        moves(c, &wide, &on(&|e| class(e) == "infrastructure"))
    );
    println!(
        "origin, declared by the required side: {}",
        moves(
            c,
            &wide,
            &on(&|e| {
                let (by, source) = by[p.edge(EdgeIx(e)).id.as_str()];
                by != source
            })
        )
    );
    println!(
        "one provider of several: {}",
        moves(
            c,
            &wide,
            &on(&|e| class(e) == "api-provision"
                && p.is_multi_provider_api(p.edge(EdgeIx(e)).source))
        )
    );
    println!("## 4. where the unknown weighs, one entity at a time");
    let narrow = open(read, "carries");
    let mut gaps: Vec<(usize, usize, String)> = Vec::new();
    let mut shape = [0; 4];
    for s in scenarios(c)
        .iter()
        .filter(|s| s.removed.len() == 1 && is_target(c, s.removed[0]))
    {
        let (w, n) = (
            counted(c, c.exposed(&s.removed, &wide)).len(),
            counted(c, c.exposed(&s.removed, &narrow)).len(),
        );
        shape[if w == n {
            0
        } else if n == 0 {
            1
        } else {
            2
        }] += 1;
        shape[3] += 1;
        gaps.push((
            w - n,
            n,
            format!("{}[{}]", s.name, type_of(c.node(s.removed[0]))),
        ));
    }
    println!(
        "scenarios={} same_with_and_without={} nothing_without={} less_without={}",
        shape[3], shape[0], shape[1], shape[2]
    );
    gaps.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)));
    let total: usize = gaps.iter().map(|g| g.0).sum();
    println!(
        "exposures_that_rest_on_an_unknown={total} first_10={} first_50={}",
        gaps.iter().take(10).map(|g| g.0).sum::<usize>(),
        gaps.iter().take(50).map(|g| g.0).sum::<usize>()
    );
    for (gap, n, name) in gaps.iter().take(12) {
        println!("gap={gap} without_unknown={n} {name}");
    }
}

fn shared(c: &Catalog, read: &[String]) {
    println!(
        "# Resources that expose two domains or more, and by which way; then two systems or more"
    );
    for reading in READINGS {
        let o = open(read, reading);
        for (level, of) in [("domains", 0), ("systems", 1)] {
            let places = |v: Vec<NodeIx>| {
                let v = if reading == "today" { v } else { counted(c, v) };
                v.iter()
                    .filter_map(|n| {
                        if of == 0 {
                            c.node(*n).domain.as_deref()
                        } else {
                            c.node(*n).system.as_deref()
                        }
                    })
                    .collect::<BTreeSet<_>>()
                    .len()
            };
            let mut n: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
            for r in c.p().node_indices().filter(|ix| {
                kind_of(c.node(*ix)) == "resource" && (reading == "today" || is_target(c, *ix))
            }) {
                if places(c.exposed(&[r], &o)) < 2 {
                    continue;
                }
                let direct = c
                    .p()
                    .incoming(r)
                    .iter()
                    .filter(|i| c.p().pair(**i).edges.iter().any(|e| o[e.0]))
                    .map(|i| c.p().pair(*i).source)
                    .collect();
                let way = if places(direct) > 1 {
                    "1 required directly"
                } else if places(through(c, r, &o, false)) > 1 {
                    "2 through components and installations"
                } else {
                    "3 only through an API"
                };
                *n.entry(way)
                    .or_default()
                    .entry(type_of(c.node(r)))
                    .or_default() += 1;
            }
            println!(
                "{reading} {level}: total={}",
                n.values().flat_map(|m| m.values()).sum::<usize>()
            );
            for (way, m) in &n {
                println!("  {way}: {} {m:?}", m.values().sum::<usize>());
            }
        }
    }
}

fn apis(c: &Catalog, read: &[String]) {
    let p = c.p();
    let o = open(read, "with-unknown");
    println!(
        "# APIs with several declared providers: the loss of the API, of each provider, and what every provider requires"
    );
    let mut common = 0;
    for a in p.node_indices().filter(|ix| p.is_multi_provider_api(*ix)) {
        let size = |ix: NodeIx| counted(c, c.exposed(&[ix], &o)).len();
        let providers: Vec<NodeIx> = p.requirements(a).collect();
        let need = |ix: NodeIx| -> BTreeSet<NodeIx> {
            let mut s = BTreeSet::new();
            let mut q = vec![ix];
            while let Some(v) = q.pop() {
                for w in p.requirements(v) {
                    if s.insert(w) {
                        q.push(w);
                    }
                }
            }
            s
        };
        let mut all = providers
            .iter()
            .map(|x| need(*x))
            .reduce(|x, y| x.intersection(&y).copied().collect())
            .unwrap();
        all.retain(|ix| kind_of(c.node(*ix)) == "resource");
        common += usize::from(!all.is_empty());
        println!(
            "{}[{}] exposed={} providers={} resources_all_require={} {}",
            c.short(a),
            type_of(c.node(a)),
            size(a),
            providers
                .iter()
                .map(|x| format!("{}:{}", c.short(*x), size(*x)))
                .collect::<Vec<_>>()
                .join(" "),
            all.len(),
            all.iter()
                .take(6)
                .map(|r| format!("{}[{}]", c.short(*r), c.role[r.0]))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    println!("apis_whose_providers_share_a_resource={common}");
}

/// Two ways to declare the same thing: the installation requires the resource, or the
/// resource requires the installation.
fn direction(c: &Catalog) {
    let p = c.p();
    println!(
        "# serving Resources by type: beside an installation, on which side of it, and whether a component requires them directly"
    );
    let mut m: BTreeMap<&str, [usize; 6]> = BTreeMap::new();
    for r in p
        .node_indices()
        .filter(|ix| kind_of(c.node(*ix)) == "resource" && c.role[ix.0] == "runtime")
    {
        let e = m.entry(type_of(c.node(r))).or_default();
        let dep = |x: NodeIx| c.role[x.0] == "deployment";
        let (below, above) = (p.dependents(r).any(dep), p.requirements(r).any(dep));
        e[0] += 1;
        e[1] += usize::from(below);
        e[2] += usize::from(above);
        e[3] += usize::from(p.dependents(r).any(|x| kind_of(c.node(x)) == "component"));
        e[4] += usize::from(p.incoming(r).is_empty());
        e[5] += usize::from(above && p.incoming(r).is_empty());
    }
    for (t, v) in m {
        println!(
            "{t}: entities={} required_by_an_installation={} requires_an_installation={} required_by_a_component={} required_by_nothing={} requires_an_installation_and_required_by_nothing={}",
            v[0], v[1], v[2], v[3], v[4], v[5]
        );
    }
    // For those, whether a component requires the same installation: what would be exposed if it used the resource.
    let (mut n, mut with, mut pairs, mut comps) = (0, 0, 0, BTreeSet::new());
    for r in p.node_indices().filter(|ix| {
        kind_of(c.node(*ix)) == "resource"
            && c.role[ix.0] == "runtime"
            && p.incoming(*ix).is_empty()
    }) {
        let beside: BTreeSet<NodeIx> = p
            .requirements(r)
            .filter(|d| c.role[d.0] == "deployment")
            .flat_map(|d| p.dependents(d))
            .filter(|x| kind_of(c.node(*x)) == "component")
            .collect();
        if p.requirements(r).any(|d| c.role[d.0] == "deployment") {
            n += 1;
            with += usize::from(!beside.is_empty());
            pairs += beside.len();
            comps.extend(beside);
        }
    }
    println!(
        "required_by_nothing_and_requiring_an_installation={n} of_which_beside_a_component_that_requires_the_same_one={with} components_beside={} pairs={pairs}",
        comps.len()
    );
}

fn containment(c: &Catalog, read: &[String]) {
    let p = c.p();
    let o = open(read, "with-unknown");
    println!("# a Component that is a part of another: containment, never a path");
    let parts: Vec<(NodeIx, NodeIx)> = c
        .content
        .edges
        .iter()
        .filter(|e| {
            e.class == EdgeClass::Containment
                && e.source.starts_with("component:")
                && e.target.starts_with("component:")
        })
        .map(|e| {
            (
                p.index_of(&e.source).unwrap(),
                p.index_of(&e.target).unwrap(),
            )
        })
        .collect();
    let parents: BTreeSet<NodeIx> = parts.iter().map(|x| x.1).collect();
    let mut ends: BTreeMap<String, usize> = BTreeMap::new();
    for (a, b) in &parts {
        *ends
            .entry(format!(
                "{} in {}",
                type_of(c.node(*a)),
                type_of(c.node(*b))
            ))
            .or_default() += 1;
    }
    println!("parts={} parents={} {ends:?}", parts.len(), parents.len());
    let linked = parts
        .iter()
        .filter(|(a, b)| p.pair_between(*a, *b).is_some() || p.pair_between(*b, *a).is_some())
        .count();
    println!(
        "parts_with_a_declared_dependency_to_or_from_their_parent={linked} system_differs={}",
        parts
            .iter()
            .filter(|(a, b)| c.node(*a).system != c.node(*b).system)
            .count()
    );
    println!(
        "parents_required_by_something={} parents_that_require_something={}",
        parents
            .iter()
            .filter(|x| !p.incoming(**x).is_empty())
            .count(),
        parents
            .iter()
            .filter(|x| !p.outgoing(**x).is_empty())
            .count()
    );
    // If the loss of a parent reached its parts: the parent, its parts, and what these expose.
    let (mut moved, mut more, mut doms) = (0, 0, 0);
    for b in &parents {
        let before = counted(c, c.exposed(&[*b], &o));
        let mut group: Vec<NodeIx> = parts.iter().filter(|x| x.1 == *b).map(|x| x.0).collect();
        group.push(*b);
        group.sort_unstable();
        group.dedup();
        let mut after: BTreeSet<NodeIx> = counted(c, c.exposed(&group, &o)).into_iter().collect();
        after.extend(group.iter().filter(|x| *x != b && is_target(c, **x)));
        let after: Vec<NodeIx> = after.into_iter().collect();
        if after.len() > before.len() {
            moved += 1;
            more += after.len() - before.len();
            doms += usize::from(domains(c, &before) != domains(c, &after));
        }
    }
    println!(
        "if it carried to the parts: parents_that_expose_more={moved} exposures_added={more} whose_domains_change={doms}"
    );
}

/// The same content with the Resources of some types excluded as a library is. TARGET excludes by
/// type for Components only, so these are given to it as Components of a type of their own.
fn excluding(content: &Content, kind: &str, types: &[&str]) -> Content {
    let mut out = content.clone();
    for n in &mut out.nodes {
        if n.kind == kind && n.entity_type.as_deref().is_some_and(|t| types.contains(&t)) {
            n.kind = "component".to_owned();
            n.entity_type = Some("library".to_owned());
        }
    }
    out
}
fn remedies(c: &Catalog, content: &Content, roles: &Roles, read: &[String]) {
    let (base, held) = (today(&c.analysis), labels(&c.analysis));
    let wide = open(read, "with-unknown");
    let good = under(c, &wide);
    let top = |r: &Rank| {
        r.iter()
            .take(50)
            .map(|x| x.1.clone())
            .collect::<BTreeSet<_>>()
    };
    let right: BTreeMap<String, usize> = good.iter().map(|x| (x.1.clone(), x.0)).collect();
    println!(
        "# each remedy against today, and against the reading with the unknown counted. Every analysis is TARGET's"
    );
    println!(
        "first_50 of today that are also of that reading: {}",
        top(&base).intersection(&top(&good)).count()
    );
    let verification: Vec<&str> = roles
        .iter()
        .filter(|(k, r)| k.0 == "resource" && r.as_str() == "verification")
        .map(|(k, _)| k.1.as_str())
        .collect();
    let idle: Vec<&str> = roles
        .iter()
        .filter(|(k, r)| k.0 == "resource" && ["verification", "tracking"].contains(&r.as_str()))
        .map(|(k, _)| k.1.as_str())
        .collect();
    let crossed: Vec<&str> = roles
        .iter()
        .filter(|(k, r)| {
            k.0 == "resource" && ["verification", "tracking", "deployment"].contains(&r.as_str())
        })
        .map(|(k, _)| k.1.as_str())
        .collect();
    let required: BTreeSet<&str> = c
        .p()
        .edges()
        .iter()
        .filter(|e| c.role[e.source.0] == "verification")
        .map(|e| type_of(c.node(e.target)))
        .collect();
    println!("types required by a verification: {required:?}");
    let mut tools = AnalysisConfig::default();
    tools
        .excluded_types
        .extend(required.iter().map(|t| (*t).to_owned()));
    let show = |name: &str, a: &Analysis| {
        let r = today(a);
        compare(c, name, &base, &r);
        println!(
            "  sum_of_blast_radii={} today={}",
            r.iter().map(|x| x.0).sum::<usize>(),
            base.iter().map(|x| x.0).sum::<usize>()
        );
        println!(
            "  first_50 shared with the reading={} targets={} targets_whose_count_is_that_of_the_reading={}",
            top(&r).intersection(&top(&good)).count(),
            r.len(),
            r.iter().filter(|(n, id)| right.get(id) == Some(n)).count()
        );
        compare_labels(c, name, &held, &labels(a));
    };
    for (n, id) in base.iter().take(4) {
        let ix = c.p().index_of(id).unwrap();
        let direct = |role: &str| c.p().dependents(ix).filter(|x| c.role[x.0] == role).count();
        let others: Vec<&str> = c
            .p()
            .requirements(ix)
            .filter(|x| base.iter().take(4).any(|b| b.1 == c.id(*x)))
            .map(|x| c.short(x))
            .collect();
        println!(
            "first tool {} blast_radius={n} direct_dependents: tests={} unknown={} serving={} requires_of_the_four={others:?}",
            c.short(ix),
            direct("verification"),
            direct("unknown"),
            direct("runtime")
        );
    }
    println!(
        "marked and hidden, the 4 first tools: the list loses {} rows, no count changes",
        base.iter().take(4).count()
    );
    show(
        "exclude the component type they require (exists today)",
        &Analysis::compute(content, &tools).unwrap(),
    );
    show(
        "exclude resource types: verification",
        &Analysis::compute(
            &excluding(content, "resource", &verification),
            &AnalysisConfig::default(),
        )
        .unwrap(),
    );
    show(
        "exclude resource types: verification, tracking",
        &Analysis::compute(
            &excluding(content, "resource", &idle),
            &AnalysisConfig::default(),
        )
        .unwrap(),
    );
    show(
        "exclude resource types: verification, tracking, deployment",
        &Analysis::compute(
            &excluding(content, "resource", &crossed),
            &AnalysisConfig::default(),
        )
        .unwrap(),
    );
    show("leave out the edges that do not carry", &cut(c, &wide));
}

fn products(c: &Catalog, read: &[String]) {
    let p = c.p();
    let short = |s: &str| s.rsplit('/').next().unwrap().to_owned();
    println!("# 1. Resources required directly by several domains");
    for r in p
        .node_indices()
        .filter(|ix| kind_of(c.node(*ix)) == "resource")
    {
        let d = domains(c, &p.dependents(r).collect::<Vec<_>>());
        if d.len() > 1 {
            let at = place(c, c.id(r));
            println!(
                "{}[{} {}] own={} required_by={}",
                c.short(r),
                type_of(c.node(r)),
                c.role[r.0],
                at.lower.unwrap_or("none"),
                d.iter().map(|x| short(x)).collect::<Vec<_>>().join(" ")
            );
        }
    }
    println!("# 2. one domain requires another");
    for reading in READINGS {
        let pairs = domain_pairs(c, &open(read, reading));
        let up = |d: &String| c.upper.get(d.as_str()).map(|x| short(x));
        let uppers: BTreeSet<_> = pairs
            .keys()
            .filter_map(|(a, b)| Some((up(a)?, up(b)?)))
            .filter(|(a, b)| a != b)
            .collect();
        let one = pairs.values().filter(|n| **n == 1).count();
        println!(
            "{reading}: ordered_pairs={} of_which_rest_on_one_edge={one} groups={:?} ordered_pairs_of_the_upper_level={}",
            pairs.len(),
            cycles(&pairs),
            uppers.len()
        );
    }
    let pairs = domain_pairs(c, &open(read, "with-unknown"));
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for e in p.edges() {
        if let (Some(a), Some(b)) = (&c.node(e.source).domain, &c.node(e.target).domain)
            && a != b
        {
            *by.entry(class_id(e.class)).or_default() += 1;
        }
    }
    println!(
        "edges_between_domains_by_class={by:?} pairs={}",
        pairs.len()
    );
    println!(
        "# 3. what each domain declares: its entities, those with a dependency, and the scenarios that expose it"
    );
    let wide = open(read, "with-unknown");
    let narrow = open(read, "carries");
    let mut row: BTreeMap<String, [usize; 6]> = BTreeMap::new();
    for ix in p.node_indices() {
        if let Some(d) = &c.node(ix).domain {
            let e = row.entry(short(d)).or_default();
            e[0] += 1;
            e[1] += usize::from(!(p.outgoing(ix).is_empty() && p.incoming(ix).is_empty()));
        }
    }
    let (mut across, mut total, mut partly, mut up_only) = ([0; 2], 0, 0, 0);
    let (mut unplaced, mut exposures) = ([0; 2], 0);
    for s in scenarios(c)
        .iter()
        .filter(|s| s.removed.len() == 1 && is_target(c, s.removed[0]))
    {
        let own = c.node(s.removed[0]).domain.clone();
        total += 1;
        for (i, o) in [&wide, &narrow].into_iter().enumerate() {
            let set = counted(c, c.exposed(&s.removed, o));
            let others: BTreeSet<&str> = domains(c, &set)
                .into_iter()
                .filter(|d| Some(*d) != own.as_deref())
                .collect();
            across[i] += usize::from(!others.is_empty());
            for d in &others {
                row.entry(short(d)).or_default()[2 + i] += 1;
            }
            if i == 0 {
                let un = set.iter().filter(|n| c.node(**n).domain.is_none()).count();
                unplaced[0] += set.iter().filter(|n| c.node(**n).system.is_none()).count();
                unplaced[1] += un - set.iter().filter(|n| c.node(**n).system.is_none()).count();
                exposures += set.len();
                partly += usize::from(un > 0);
                let ups: BTreeSet<_> = others.iter().filter_map(|d| c.upper.get(d)).collect();
                let mine = own.as_deref().and_then(|d| c.upper.get(d));
                up_only += usize::from(!others.is_empty() && ups.iter().all(|u| Some(*u) == mine));
            }
        }
    }
    println!(
        "scenarios_of_one_entity={total} that_expose_another_domain with_unknown={} without={}",
        across[0], across[1]
    );
    println!("  of the first, all the other domains are in the same upper one: {up_only}");
    println!(
        "  exposures={exposures} no_system={} system_without_domain={} scenarios_with_something_unplaced={partly}",
        unplaced[0], unplaced[1]
    );
    let held: BTreeSet<&str> = c
        .content
        .nodes
        .iter()
        .filter(|n| kind_of(n) == "system")
        .map(|n| n.id.as_str())
        .collect();
    let absent: usize = scenarios(c)
        .iter()
        .filter(|s| s.removed.len() == 1 && is_target(c, s.removed[0]))
        .map(|s| {
            counted(c, c.exposed(&s.removed, &wide))
                .into_iter()
                .filter(|n| {
                    c.node(*n)
                        .system
                        .as_deref()
                        .is_some_and(|s| !held.contains(s))
                })
                .count()
        })
        .sum();
    println!("  of_those_without_domain_the_system_is_not_in_the_catalog={absent}");
    println!("domain\tentities\twith_an_edge\texposed_from_outside_with_unknown\twithout");
    for (d, v) in row {
        println!("{d}\t{}\t{}\t{}\t{}", v[0], v[1], v[2], v[3]);
    }
}

/// The scenario the gate tells: what the APIs add, and one shortest chain to another domain.
fn scenario(c: &Catalog, read: &[String]) {
    let p = c.p();
    let r = p.index_of("resource:default/resource-1250").unwrap();
    for reading in &READINGS[1..] {
        let o = open(read, reading);
        for api in [true, false] {
            let set = counted(c, through(c, r, &o, api));
            println!(
                "{reading} apis={api}: exposed={} domains={}",
                set.len(),
                domains(c, &set).len()
            );
        }
    }
    let o = open(read, "carries");
    let mut from: BTreeMap<NodeIx, NodeIx> = BTreeMap::new();
    let mut queue = std::collections::VecDeque::from([r]);
    let mut nearest = Vec::new();
    while let Some(v) = queue.pop_front() {
        for &i in p.incoming(v) {
            let pair = p.pair(i);
            if pair.source != r
                && pair.edges.iter().any(|e| o[e.0])
                && !from.contains_key(&pair.source)
            {
                from.insert(pair.source, v);
                nearest.push(pair.source);
                queue.push_back(pair.source);
            }
        }
    }
    println!(
        "# one shortest chain to each other domain, over edges that carry: each requires the next"
    );
    let mut seen: BTreeSet<&str> = c.node(r).domain.as_deref().into_iter().collect();
    for first in nearest {
        let Some(d) = c.node(first).domain.as_deref() else {
            continue;
        };
        if !seen.insert(d) {
            continue;
        }
        let mut chain = vec![first];
        while let Some(&next) = from.get(chain.last().unwrap()) {
            chain.push(next);
        }
        println!(
            "{}: {}",
            d.rsplit('/').next().unwrap(),
            chain
                .iter()
                .map(|x| format!("{}[{}]", c.short(*x), type_of(c.node(*x))))
                .collect::<Vec<_>>()
                .join(" -> ")
        );
    }
}
