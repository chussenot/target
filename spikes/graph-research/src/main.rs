//! Disposable: measures for docs/explanation/brief-graph-research.md. See README.md.
mod variants;

use std::collections::BTreeSet;
use std::hint::black_box;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use graph_engine_spike::{Adj, brandes, catalog, simple};
use petgraph::Direction::Outgoing;
use target_cli::store::{Selected, Selector, SnapshotStore};
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::metrics::betweenness::Betweenness;
use target_core::metrics::closure::Closures;
use target_core::metrics::structure::Structure;
use target_core::projection::{NodeIx, Projection};

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn load(data: &str) -> Selected {
    SnapshotStore::open(Path::new(data))
        .select(&Selector::parse("latest"))
        .expect("a snapshot")
}

fn status(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':')?.split_whitespace().next()?.parse().ok())
        .unwrap()
}

/// Shortest and longest of `runs`, and the peak resident set during them (the kernel's
/// high-water mark is reset first).
fn timed<T>(name: &str, runs: usize, mut f: impl FnMut() -> T) -> T {
    let (mut best, mut worst, mut out) = (f64::MAX, 0.0_f64, None);
    let _ = std::fs::write("/proc/self/clear_refs", "5");
    let before = status("VmRSS");
    for _ in 0..runs {
        drop(out.take());
        let t = Instant::now();
        out = Some(black_box(f()));
        let ms = t.elapsed().as_secs_f64() * 1e3;
        best = best.min(ms);
        worst = worst.max(ms);
    }
    println!(
        "{name} min_ms={best:.1} max_ms={worst:.1} runs={runs} rss_before_kb={before} peak_rss_kb={}",
        status("VmHWM")
    );
    out.unwrap()
}

/// Nodes and edges visited by one traversal along the arrows from every unmasked source.
fn visited(p: &Projection) -> (u64, u64) {
    let (mut nodes, mut edges) = (0, 0);
    let mut seen = vec![usize::MAX; p.node_count()];
    let mut queue = Vec::new();
    for s in p.node_indices().filter(|&s| !p.is_masked(s)) {
        queue.clear();
        queue.push(s);
        seen[s.0] = s.0;
        let mut head = 0;
        while head < queue.len() {
            let v: NodeIx = queue[head];
            head += 1;
            nodes += 1;
            for w in p.requirements(v) {
                edges += 1;
                if seen[w.0] != s.0 {
                    seen[w.0] = s.0;
                    queue.push(w);
                }
            }
        }
    }
    (nodes, edges)
}

fn shape(p: &Projection) {
    let (nodes, edges) = visited(p);
    let s = Structure::compute(p);
    println!(
        "shape nodes={} unmasked={} edges={} pairs={} cycles={} largest_cycle={} islands={} visited_nodes={nodes} visited_edges={edges} n_times_m={}",
        p.node_count(), p.unmasked_count(), p.edges().len(), p.pairs().len(), s.cycles().len(),
        s.cycles().iter().map(|c| c.members.len()).max().unwrap_or(0), s.islands().len(),
        p.node_count() * p.pairs().len()
    );
}

fn facts(data: &str) {
    let selected = load(data);
    let content = &selected.snapshot.content;
    for (name, config) in [
        ("default", AnalysisConfig::default()),
        ("libraries-kept", AnalysisConfig::excluding(Vec::<String>::new())),
    ] {
        println!("# {name}: {} entities, {} canonical edges", content.nodes.len(), content.edges.len());
        let a = Analysis::compute(content, &config).unwrap();
        let p = a.projection();
        shape(p);
        let ix: Vec<NodeIx> = p.node_indices().collect();
        let deg = |v: NodeIx| (p.incoming(v).len(), p.outgoing(v).len());
        println!("{name}.no-edge count={}", ix.iter().filter(|&&v| deg(v) == (0, 0)).count());
        println!("{name}.both-in-and-out count={}", ix.iter().filter(|&&v| deg(v).0 > 0 && deg(v).1 > 0).count());
        let mut raw: Vec<(f64, &str)> = a.targets().map(|(v, n)| (n.betweenness.before_normalization, p.node(v).id.as_str())).collect();
        raw.sort_by(|x, y| y.0.total_cmp(&x.0));
        let top = config.thresholds.top_rank(raw.len());
        println!(
            "{name}.betweenness targets={} above_zero={} at_least_5={} largest={} top_percent_rank={top} value_at_that_rank={}",
            raw.len(), raw.iter().filter(|x| x.0 > 0.0).count(), raw.iter().filter(|x| x.0 >= 5.0).count(), raw[0].0, raw[top - 1].0
        );
        let br: Vec<usize> = a.targets().map(|(_, n)| n.blast_radius).collect();
        println!(
            "{name}.blast-radius at_least_5={} of_which_5_or_6={} largest={}",
            br.iter().filter(|&&x| x >= 5).count(), br.iter().filter(|&&x| x == 5 || x == 6).count(), br.iter().max().unwrap()
        );
        let mut fan: Vec<usize> = ix.iter().map(|&v| p.incoming(v).len()).collect();
        fan.sort_unstable_by(|a, b| b.cmp(a));
        let one = fan.len().div_ceil(100);
        let sum: usize = fan[..one].iter().sum();
        println!("{name}.concentration top_1_percent_nodes={one} their_incoming_pairs={sum} of={} percent={:.1}", p.pairs().len(), 100.0 * sum as f64 / p.pairs().len() as f64);
    }
}

fn phases(data: &str, runs: usize, threads: usize) {
    println!("# one process; each phase {runs} runs; peak is the high-water mark during the phase, everything before it still held");
    let selected = timed("load", runs, || load(data));
    let content = &selected.snapshot.content;
    let config = AnalysisConfig::default();
    let p = timed("projection", runs, || Projection::build(content, &config).unwrap());
    shape(&p);
    timed("structure", runs, || Structure::compute(&p));
    timed("closures", runs, || Closures::compute(&p, &[]));
    timed("betweenness.threads=1", runs, || Betweenness::compute(&p));
    let pool = |n| rayon::ThreadPoolBuilder::new().num_threads(n).build().unwrap();
    for n in BTreeSet::from([2, threads]) {
        let pool = pool(n);
        timed(&format!("betweenness.threads={n}"), runs, || Betweenness::compute_in(&p, &pool));
    }
    let one = timed("whole.threads=1", runs, || Analysis::compute(content, &config).unwrap());
    for n in BTreeSet::from([2, threads]) {
        let pool = pool(n);
        let other = timed(&format!("whole.threads={n}"), runs, || Analysis::compute_in(content, &config, &pool).unwrap());
        assert!(one == other, "the analysis differs on {n} threads");
    }
    // The what-if of the heaviest target, without the command around it.
    let heavy = one.targets().max_by_key(|(_, n)| n.blast_radius).map(|(ix, _)| ix).unwrap();
    let (nodes, edges) = (BTreeSet::from([heavy]), BTreeSet::new());
    timed("whatif.no-betweenness", runs, || one.without(content, &nodes, &edges, false, None));
    timed("whatif.betweenness.threads=1", runs, || one.without(content, &nodes, &edges, true, None));
    let pool = pool(threads);
    timed(&format!("whatif.betweenness.threads={threads}"), runs, || one.without(content, &nodes, &edges, true, Some(&pool)));
}

/// The entity YAML of the graph engine study's own graph, so that TARGET can read it.
fn spike_yaml(out: &str) {
    let d = catalog(10_000, 40_000, 0.01, 42);
    let name = |v: petgraph::stable_graph::NodeIndex| match d[v] {
        0 => ("component", format!("n{:05}", v.index())),
        1 => ("api", format!("n{:05}", v.index())),
        _ => ("resource", format!("n{:05}", v.index())),
    };
    let mut yaml = String::new();
    for v in d.node_indices() {
        let (kind, n) = name(v);
        let title = match kind { "component" => "Component", "api" => "API", _ => "Resource" };
        yaml.push_str(&format!("---\napiVersion: backstage.io/v1alpha1\nkind: {title}\nmetadata:\n  name: {n}\n  namespace: default\nspec:\n  type: x\nrelations:\n"));
        let mut lines = BTreeSet::new();
        for w in d.neighbors(v) {
            let (k, m) = name(w);
            let relation = match (kind, k) { ("component", "api") => "consumesApi", ("api", _) => "apiProvidedBy", _ => "dependsOn" };
            lines.insert(format!("- type: {relation}\n  targetRef: {k}:default/{m}\n"));
        }
        if lines.is_empty() { yaml.truncate(yaml.len() - "relations:\n".len()); }
        yaml.extend(lines);
    }
    std::fs::create_dir_all(out).unwrap();
    std::fs::write(Path::new(out).join("entities.yaml"), yaml).unwrap();
}

fn compare(data: &str, runs: usize) {
    let selected = load(data);
    let p = Projection::build(&selected.snapshot.content, &AnalysisConfig::default()).unwrap();
    shape(&p);
    // D-simple of TARGET, in the structure the study timed.
    let mut adj = Adj { start: vec![0], to: Vec::new() };
    for v in p.node_indices() {
        let mut out: Vec<u32> = p.requirements(v).map(|w| w.0 as u32).collect();
        out.sort_unstable();
        adj.to.extend(out);
        adj.start.push(adj.to.len() as u32);
    }
    let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
    let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    // Interleaved, so that a slower minute of the machine reaches both.
    for round in 0..2 {
        println!("# round {round}");
        let t = timed("target.threads=1", runs, || Betweenness::compute(&p));
        let s = timed("study.threads=1", runs, || one.install(|| brandes(&adj)));
        timed("target.threads=4", runs, || Betweenness::compute_in(&p, &four));
        timed("study.threads=4", runs, || four.install(|| brandes(&adj)));
        if p.masked_count() == 0 {
            let worst = p.node_indices().map(|v| {
                let x = t.node(v).unwrap().before_normalization;
                (x - s.0[v.0]).abs() / x.abs().max(1.0)
            }).fold(0.0, f64::max);
            println!("# largest relative difference between the two node values: {worst:e}");
        }
    }
}

fn study_graph(runs: usize) {
    let s = simple(&catalog(10_000, 40_000, 0.01, 42));
    let adj = Adj::new(&s, Outgoing);
    println!("# the study's graph as the study holds it: {} nodes, {} pairs", adj.n(), adj.to.len());
    let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    timed("study.threads=1", runs, || one.install(|| brandes(&adj)));
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize| a.get(i).map(String::as_str).unwrap_or_else(|| panic!("argument {i}"));
    match arg(1) {
        "facts" => facts(arg(2)),
        "phases" => phases(arg(2), arg(3).parse().unwrap(), arg(4).parse().unwrap()),
        "variants" => {
            let selected = load(arg(2));
            let p = Projection::build(&selected.snapshot.content, &AnalysisConfig::default()).unwrap();
            shape(&p);
            let t = Betweenness::compute(&p);
            type F = fn(&Projection) -> (Vec<f64>, u64);
            let all: [(&str, F); 4] = [("incoming.usize", variants::incoming_usize), ("incoming.u32", variants::incoming_u32), ("outgoing.usize", variants::outgoing_usize), ("outgoing.u32", variants::outgoing_u32)];
            for _ in 0..2 {
                timed("target", 2, || Betweenness::compute(&p));
                for (name, f) in all {
                    let (nodes, read) = timed(name, 2, || f(&p));
                    let other = p.node_indices().filter(|&v| {
                        let round = |x: f64| format!("{x:.11e}").parse::<f64>().unwrap();
                        t.node(v).is_some_and(|s| s.before_normalization != round(nodes[v.0]))
                    }).count();
                    println!("# {name}: second pass reads {read} edges; {other} node values differ from TARGET at 12 significant digits");
                }
            }
        }
        "spike-yaml" => spike_yaml(arg(2)),
        "brandes" if arg(2) == "study" => study_graph(arg(3).parse().unwrap()),
        "brandes" => compare(arg(2), arg(3).parse().unwrap()),
        other => panic!("unknown {other}"),
    }
    ExitCode::SUCCESS
}
