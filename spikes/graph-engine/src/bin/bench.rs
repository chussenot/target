//! `bench <nodes> <edges> <back-share> [--heavy]`
use graph_engine_spike::*;
use petgraph::Direction::{Incoming, Outgoing};
use petgraph::algo;
use petgraph::stable_graph::NodeIndex;
use petgraph::visit::Reversed;
use rustworkx_core::centrality::{betweenness_centrality, edge_betweenness_centrality};
use rustworkx_core::connectivity::{articulation_points, bridges, connected_components};
use rustworkx_core::traversal::{ancestors, descendants};
use std::hint::black_box;
use std::time::Instant;

fn load() -> String {
    std::fs::read_to_string("/proc/loadavg").unwrap().split(' ').next().unwrap().into()
}
fn time<T>(name: &str, reps: usize, mut f: impl FnMut() -> T) -> T {
    let mut best = f64::MAX;
    let mut out = None;
    for _ in 0..reps {
        let t = Instant::now();
        out = Some(black_box(f()));
        best = best.min(t.elapsed().as_secs_f64());
    }
    println!("{name:<44} {:>10.2} ms  (best of {reps}, load {})", best * 1e3, load());
    out.unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (n, m, back) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
    let heavy = a.len() > 4;
    let d = time("generate", 1, || catalog(n, m, back, 42));
    let s = time("simple D (dedup)", 3, || simple(&d));
    let u = time("coupling U", 3, || coupling(&d));
    let out = time("Adj outgoing (fan-out)", 5, || Adj::new(&d, Outgoing));
    let rev = time("Adj incoming (fan-in)", 5, || Adj::new(&d, Incoming));
    let sccs = time("kosaraju_scc", 5, || algo::kosaraju_scc(&d));
    time("depth above+below", 3, || (depths(&d, Outgoing), depths(&d, Incoming)));
    time("rx connected_components(U)", 5, || connected_components(&u));
    let ap = time("rx articulation_points(U)", 5, || articulation_points(&u, None));
    let br = time("rx bridges(U)", 5, || bridges(&u));
    // hub = largest fan-in
    let hub = NodeIndex::new((0..rev.n()).max_by_key(|&i| rev.of(i).len()).unwrap());
    time("blast one node (rx ancestors, hub)", 5, || ancestors(&d, hub).count());
    time("exposure one node (rx descendants)", 5, || descendants(&d, NodeIndex::new(0)).count());
    time("astar one shortest path", 5, || {
        algo::astar(&d, NodeIndex::new(0), |v| v == hub, |_| 1u32, |_| 0)
    });
    time("has_path_connecting reversed", 5, || {
        algo::has_path_connecting(Reversed(&d), hub, NodeIndex::new(0), None)
    });
    let group: Vec<u32> = (0..n as u32).map(|i| i.wrapping_mul(2654435761) % 200).collect();
    let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    let blast = time("blast all: BFS reused buffers, 4 threads", 3, || blast_bfs(&rev, &group, 200));
    time("blast all: BFS reused buffers, 1 thread", 1, || one.install(|| blast_bfs(&rev, &group, 200)));
    let bits = time("blast all: SCC bitset (counts only)", 3, || blast_bitset(&d));
    assert!(blast.iter().zip(&bits).all(|(a, b)| a.0 == *b));
    let naive = time("blast all: naive rx ancestors per node", 1, || {
        d.node_indices().map(|v| ancestors(&d, v).count() as u32 - 1).collect::<Vec<_>>()
    });
    assert_eq!(naive, bits);
    time("what-if: clone, remove hub", 5, || {
        let mut w = d.clone();
        w.remove_node(hub);
        w
    });
    time("what-if: clone, remove, U, components, depths", 3, || {
        let mut w = d.clone();
        w.remove_node(hub);
        let c = connected_components(&coupling(&w)).len();
        (c, depths(&w, Outgoing))
    });
    let mut sizes: Vec<_> = sccs.iter().map(Vec::len).filter(|&l| l > 1).collect();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    let mean = blast.iter().map(|x| x.0 as f64).sum::<f64>() / n as f64;
    let maxin = (0..rev.n()).map(|i| rev.of(i).len()).max().unwrap();
    println!(
        "shape: nodes={} edges={} simple={} nontrivial_sccs={} largest={:?} ap={} bridges={} max_fanin={maxin} mean_blast={mean:.0} max_blast={}",
        d.node_count(), d.edge_count(), s.edge_count(), sizes.len(), &sizes[..sizes.len().min(3)],
        ap.len(), br.len(), blast.iter().map(|x| x.0).max().unwrap()
    );
    let adj = time("Adj of simple D", 3, || Adj::new(&s, Outgoing));
    black_box(out);
    time("hand brandes node+edge, 4 threads", 1, || brandes(&adj));
    if heavy {
        time("hand brandes node+edge, 1 thread", 1, || one.install(|| brandes(&adj)));
        time("rx betweenness node, sequential", 1, || betweenness_centrality(&s, false, true, usize::MAX));
        time("rx betweenness node, parallel 4", 1, || betweenness_centrality(&s, false, true, 0));
        time("rx betweenness edge, sequential", 1, || edge_betweenness_centrality(&s, true, usize::MAX));
        time("rx betweenness edge, parallel 4", 1, || edge_betweenness_centrality(&s, true, 0));
    }
}
