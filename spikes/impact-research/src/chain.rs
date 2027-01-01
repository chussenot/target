//! Studies 2 and 3: `exposure.tsv`, then `impact.tsv` from it and from nothing else but membership.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use target_core::model::Content;
use target_core::projection::NodeIx;

use crate::catalog::{Catalog, READINGS, Roles, kind_of, open, readings, type_of};

/// A scenario: its letter, its name, what is removed.
pub struct Scenario {
    pub code: &'static str,
    pub name: String,
    pub removed: Vec<NodeIx>,
}

pub fn scenarios(c: &Catalog) -> Vec<Scenario> {
    let p = c.p();
    let required = |ix: &NodeIx| !p.incoming(*ix).is_empty() && !p.is_masked(*ix);
    let mut out = Vec::new();
    for (code, kind) in [("A", "resource"), ("B", "component"), ("C", "api")] {
        for ix in p
            .node_indices()
            .filter(required)
            .filter(|ix| kind_of(c.node(*ix)) == kind)
        {
            out.push(Scenario {
                code,
                name: c.short(ix).to_owned(),
                removed: vec![ix],
            });
        }
    }
    // D: only groups the catalog declares, of two Resources or more, one of them required.
    let mut groups: BTreeMap<(&str, String), Vec<NodeIx>> = BTreeMap::new();
    for ix in p
        .node_indices()
        .filter(|ix| kind_of(c.node(*ix)) == "resource")
    {
        let n = c.node(ix);
        let last =
            |s: &Option<String>| s.as_ref().map(|s| s.rsplit('/').next().unwrap().to_owned());
        if let Some(s) = last(&n.system) {
            groups.entry(("D-system", s)).or_default().push(ix);
        }
        if let Some(s) = last(&n.owner) {
            groups.entry(("D-owner", s)).or_default().push(ix);
        }
        groups
            .entry(("D-type", type_of(n).to_owned()))
            .or_default()
            .push(ix);
    }
    out.extend(
        groups
            .into_iter()
            .filter(|(_, v)| v.len() > 1 && v.iter().any(required))
            .map(|((code, name), removed)| Scenario {
                code,
                name,
                removed,
            }),
    );
    out
}

/// What an entity is counted as: serving, unknown, or crossed without being counted. Under
/// `today` TARGET counts everything.
pub fn bucket(role: &str) -> usize {
    match role {
        "runtime" => 0,
        "unknown" => 1,
        "deployment" => 2,
        _ => 3,
    }
}

pub fn run(content: &Content, roles: &Roles, table: &str, out: &Path) {
    let c = Catalog::new(content, roles);
    let read = readings(&c, table);
    oracle(&c);
    let open: Vec<Vec<bool>> = READINGS.iter().map(|r| open(&read, r)).collect();
    let mut text = String::from(
        "scenario\tremoved\tentities\trole\treading\texposed\truntime\tunknown\tdeployment\tother\tcomponents\tapis\tresources\tsystems\tset\n",
    );
    let roles_of = |v: &[NodeIx]| {
        v.iter()
            .map(|n| c.role[n.0].as_str())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join("+")
    };
    for s in scenarios(&c) {
        let mut earlier: Vec<(&str, Vec<NodeIx>)> = Vec::new();
        for (reading, open) in READINGS.iter().zip(&open) {
            let set = c.exposed(&s.removed, open);
            let mut n = [0; 4];
            for ix in &set {
                n[bucket(&c.role[ix.0])] += 1;
            }
            let kind = |k: &str| set.iter().filter(|ix| kind_of(c.node(**ix)) == k).count();
            let systems = set
                .iter()
                .filter_map(|ix| c.node(*ix).system.as_deref())
                .collect::<BTreeSet<_>>()
                .len();
            let shown = match earlier.iter().find(|(_, e)| *e == set) {
                _ if set.is_empty() => "-".to_owned(),
                Some((name, _)) => format!("={name}"),
                None => set
                    .iter()
                    .map(|ix| c.short(*ix))
                    .collect::<Vec<_>>()
                    .join(" "),
            };
            writeln!(
                text,
                "{}\t{}\t{}\t{}\t{reading}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{systems}\t{shown}",
                s.code,
                s.name,
                s.removed.len(),
                roles_of(&s.removed),
                set.len(),
                n[0],
                n[1],
                n[2],
                n[3],
                kind("component"),
                kind("api"),
                kind("resource")
            )
            .unwrap();
            earlier.push((reading, set));
        }
    }
    std::fs::write(out.join("exposure.tsv"), &text).unwrap();
    std::fs::write(out.join("impact.tsv"), impact(&c, &text)).unwrap();
}

/// Where a declared membership puts a node: its system, its domain, and the domain of that one.
pub struct Place<'a> {
    pub system: Option<&'a str>,
    pub lower: Option<&'a str>,
    pub upper: Option<&'a str>,
}
pub fn place<'a>(c: &'a Catalog, id: &str) -> Place<'a> {
    let n = c.nodes[id];
    let short = |s: &'a str| s.rsplit('/').next().unwrap();
    let domain = n.domain.as_deref();
    Place {
        system: n.system.as_deref().map(short),
        lower: domain.map(short),
        upper: domain.and_then(|d| c.upper.get(d)).map(|d| short(d)),
    }
}

/// Study 3 reads the lines of `exposure.tsv` and groups them. It opens no edge of the graph.
fn impact(c: &Catalog, exposure: &str) -> String {
    let by_short: BTreeMap<&str, &str> = c
        .p()
        .nodes()
        .iter()
        .map(|n| (n.id.rsplit('/').next().unwrap(), n.id.as_str()))
        .collect();
    let role: BTreeMap<&str, &str> = c
        .p()
        .node_indices()
        .map(|ix| (c.short(ix), c.role[ix.0].as_str()))
        .collect();
    let mut out = String::from(
        "scenario\tremoved\treading\tcounted\town_system\town_domain\town_upper\tsystems\tdomains\tother_domains\tuppers\tother_uppers\tno_system\tsystem_without_domain\tdomain_counts\tupper_counts\n",
    );
    let mut sets: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut of = ("", "");
    for line in exposure.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if of != (f[0], f[1]) {
            sets.clear();
            of = (f[0], f[1]);
        }
        let set = match f[14] {
            "-" => Vec::new(),
            s if s.starts_with('=') => sets[&s[1..]].clone(),
            s => s.split(' ').collect(),
        };
        sets.insert(f[4], set.clone());
        // Only what serves, or may: an installation, a test or a tracker is crossed. Today counts all.
        let counted: Vec<&str> = set
            .into_iter()
            .filter(|n| f[4] == "today" || bucket(role[n]) < 2)
            .collect();
        let (mut systems, mut lower, mut upper) =
            (BTreeSet::new(), BTreeMap::new(), BTreeMap::new());
        let (mut nowhere, mut no_domain) = (0, 0);
        for n in &counted {
            let at = place(c, by_short[n]);
            match (at.system, at.lower) {
                (None, _) => nowhere += 1,
                (Some(s), None) => {
                    systems.insert(s);
                    no_domain += 1;
                }
                (Some(s), Some(d)) => {
                    systems.insert(s);
                    *lower.entry(d).or_insert(0) += 1;
                    if let Some(u) = at.upper {
                        *upper.entry(u).or_insert(0) += 1;
                    }
                }
            }
        }
        // The own place is that of one entity. A group has none here.
        let own = (f[2] == "1").then(|| place(c, by_short[f[1]]));
        let (os, od, ou) = own.map_or(("-", "-", "-"), |o| {
            (
                o.system.unwrap_or("none"),
                o.lower.unwrap_or("none"),
                o.upper.unwrap_or("none"),
            )
        });
        let list = |m: &BTreeMap<&str, usize>| {
            if m.is_empty() {
                "-".to_owned()
            } else {
                m.iter()
                    .map(|(k, v)| format!("{k}:{v}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        };
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{os}\t{od}\t{ou}\t{}\t{}\t{}\t{}\t{}\t{nowhere}\t{no_domain}\t{}\t{}",
            f[0],
            f[1],
            f[4],
            counted.len(),
            systems.len(),
            lower.len(),
            lower.keys().filter(|d| **d != od).count(),
            upper.len(),
            upper.keys().filter(|d| **d != ou).count(),
            list(&lower),
            list(&upper)
        )
        .unwrap();
    }
    out
}

/// With every edge open, the traversal of this chain gives the blast radius of TARGET, id for
/// id, for every target. It is written apart from TARGET's, so that they can disagree.
fn oracle(c: &Catalog) {
    let all = vec![true; c.p().edges().len()];
    let mut reach = c.analysis.reach();
    let mut n = 0;
    for (ix, node) in c.analysis.targets() {
        let mine = c.exposed(&[ix], &all);
        assert_eq!(mine.len(), node.blast_radius, "oracle: {}", c.id(ix));
        assert_eq!(
            mine,
            reach.transitive_dependents(ix).unwrap(),
            "oracle: {}",
            c.id(ix)
        );
        n += 1;
    }
    println!("oracle: the blast radius of TARGET, id for id, on {n} targets");
}
