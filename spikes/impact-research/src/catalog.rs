//! The snapshot, the tables of study 1, and the one traversal of the chain.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use target_cli::store::{Selector, SnapshotStore};
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::model::{Content, EdgeClass, Node};
use target_core::projection::{NodeIx, Projection};

pub fn load(data: &str) -> Content {
    SnapshotStore::open(Path::new(data))
        .select(&Selector::parse("latest"))
        .unwrap()
        .snapshot
        .content
}

pub fn kind_of(node: &Node) -> &str {
    &node.kind
}
pub fn type_of(node: &Node) -> &str {
    node.entity_type.as_deref().unwrap_or("-")
}

/// `(kind, type) -> role`. The first line of a table is its header.
pub type Roles = BTreeMap<(String, String), String>;
pub fn roles(file: &str) -> Roles {
    rows(file)
        .into_iter()
        .map(|r| {
            // `counted` says in words what `bucket` does.
            assert_eq!(
                r[4],
                ["yes", "maybe", "no", "no"][crate::chain::bucket(&r[2])],
                "{r:?}"
            );
            ((r[0].clone(), r[1].clone()), r[2].clone())
        })
        .collect()
}
pub fn rows(file: &str) -> Vec<Vec<String>> {
    std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| l.split('\t').map(str::to_owned).collect())
        .collect()
}

pub fn class_id(class: EdgeClass) -> &'static str {
    match class {
        EdgeClass::Technical => "technical",
        EdgeClass::Infrastructure => "infrastructure",
        EdgeClass::ApiConsumption => "api-consumption",
        EdgeClass::ApiProvision => "api-provision",
        _ => "other",
    }
}

/// A family of edges: source kind, source role, class, target role.
pub type Family = (String, String, String, String);

/// A snapshot analysed by TARGET, with the role of each node and the family of each edge.
pub struct Catalog<'a> {
    pub content: &'a Content,
    pub analysis: Analysis,
    pub nodes: BTreeMap<&'a str, &'a Node>,
    pub role: Vec<String>,
    pub family: Vec<Family>,
    /// The other Domain each Domain is declared a part of.
    pub upper: BTreeMap<&'a str, &'a str>,
}

impl<'a> Catalog<'a> {
    pub fn new(content: &'a Content, roles: &Roles) -> Self {
        Self::with(content, roles, &AnalysisConfig::default())
    }
    pub fn with(content: &'a Content, roles: &Roles, config: &AnalysisConfig) -> Self {
        let analysis = Analysis::compute(content, config).unwrap();
        let nodes: BTreeMap<&str, &Node> =
            content.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        let p = analysis.projection();
        let role: Vec<String> = p
            .nodes()
            .iter()
            .map(|n| {
                let n = nodes[n.id.as_str()];
                roles
                    .get(&(kind_of(n).to_owned(), type_of(n).to_owned()))
                    .cloned()
                    .unwrap_or_else(|| panic!("no role for {} {}", kind_of(n), type_of(n)))
            })
            .collect();
        let family = p
            .edges()
            .iter()
            .map(|e| {
                (
                    kind_of(nodes[p.node(e.source).id.as_str()]).to_owned(),
                    role[e.source.0].clone(),
                    class_id(e.class).to_owned(),
                    role[e.target.0].clone(),
                )
            })
            .collect();
        let upper = content
            .edges
            .iter()
            .filter(|e| {
                e.class == EdgeClass::Containment
                    && e.source.starts_with("domain:")
                    && e.target.starts_with("domain:")
            })
            .map(|e| (e.source.as_str(), e.target.as_str()))
            .collect();
        Self {
            content,
            analysis,
            nodes,
            role,
            family,
            upper,
        }
    }
    pub fn p(&self) -> &Projection {
        self.analysis.projection()
    }
    pub fn id(&self, ix: NodeIx) -> &str {
        &self.p().node(ix).id
    }
    pub fn node(&self, ix: NodeIx) -> &Node {
        self.nodes[self.id(ix)]
    }
    /// The name without its kind and its namespace: every ref of the fixture is in `default`.
    pub fn short(&self, ix: NodeIx) -> &str {
        self.id(ix).rsplit('/').next().unwrap()
    }

    /// Everything that reaches one of `removed` over the edges `open`, the removed left out.
    /// A masked node (a library) is crossed and not listed, as TARGET does.
    pub fn exposed(&self, removed: &[NodeIx], open: &[bool]) -> Vec<NodeIx> {
        let p = self.p();
        let mut seen: BTreeSet<NodeIx> = removed.iter().copied().collect();
        let mut queue: Vec<NodeIx> = removed.to_vec();
        while let Some(v) = queue.pop() {
            for &pair in p.incoming(v) {
                let pair = p.pair(pair);
                if pair.edges.iter().any(|e| open[e.0]) && seen.insert(pair.source) {
                    queue.push(pair.source);
                }
            }
        }
        seen.into_iter()
            .filter(|n| !removed.contains(n) && !p.is_masked(*n))
            .collect()
    }
}

/// How `readings.tsv` reads each edge. Every edge must match one row, and the count of the row.
pub fn readings(c: &Catalog, file: &str) -> Vec<String> {
    let mut table = BTreeMap::new();
    for r in rows(file) {
        let key: Family = (r[0].clone(), r[1].clone(), r[2].clone(), r[3].clone());
        assert!(
            ["carries", "does-not-carry", "unknown"].contains(&r[4].as_str()),
            "{r:?}"
        );
        assert!(
            table
                .insert(key, (r[4].clone(), r[5].parse::<usize>().unwrap(), 0))
                .is_none(),
            "twice: {r:?}"
        );
    }
    let out = c
        .family
        .iter()
        .map(|f| {
            let row = table
                .get_mut(f)
                .unwrap_or_else(|| panic!("no reading for {f:?}"));
            row.2 += 1;
            row.0.clone()
        })
        .collect();
    for (f, (_, said, found)) in &table {
        assert_eq!(said, found, "edges of {f:?}");
    }
    out
}

/// The four ways to count, widest first.
pub const READINGS: [&str; 4] = ["today", "with-unknown", "without-unknown", "carries"];
pub fn open(read: &[String], reading: &str) -> Vec<bool> {
    read.iter()
        .map(|r| match reading {
            "today" => true,
            "with-unknown" => r != "does-not-carry",
            "without-unknown" => r != "unknown",
            "carries" => r == "carries",
            _ => unreachable!(),
        })
        .collect()
}

pub fn families(content: &Content, roles: &Roles) {
    let c = Catalog::new(content, roles);
    let mut n: BTreeMap<&Family, usize> = BTreeMap::new();
    for f in &c.family {
        *n.entry(f).or_default() += 1;
    }
    println!("source_kind\tsource_role\tclass\ttarget_role\tedges");
    for (f, n) in n {
        println!("{}\t{}\t{}\t{}\t{n}", f.0, f.1, f.2, f.3);
    }
}
