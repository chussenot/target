//! Bit-level stability of betweenness across runs and thread counts.
use graph_engine_spike::*;
use petgraph::Direction::Outgoing;
use rustworkx_core::centrality::{betweenness_centrality, edge_betweenness_centrality};

fn bits(v: &[Option<f64>]) -> Vec<u64> {
    v.iter().map(|x| x.unwrap_or(0.0).to_bits()).collect()
}
fn diff(a: &[u64], b: &[u64]) -> (usize, f64) {
    let mut n = 0;
    let mut max: f64 = 0.0;
    for (x, y) in a.iter().zip(b) {
        if x != y {
            n += 1;
            let (x, y) = (f64::from_bits(*x), f64::from_bits(*y));
            max = max.max((x - y).abs() / x.abs().max(y.abs()));
        }
    }
    (n, max)
}

fn main() {
    let d = catalog(10_000, 40_000, 0.01, 42);
    let s = simple(&d);
    let seq = bits(&betweenness_centrality(&s, false, true, usize::MAX));
    let eseq = bits(&edge_betweenness_centrality(&s, true, usize::MAX));
    let again = bits(&betweenness_centrality(&s, false, true, usize::MAX));
    println!("nodes={} edges={} seq repeat differing={}", seq.len(), eseq.len(), diff(&seq, &again).0);
    let adj = Adj::new(&s, Outgoing);
    let mut hand: Option<(Vec<f64>, Vec<f64>)> = None;
    for t in [1, 2, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(t).build().unwrap();
        for run in 0..3 {
            let n = bits(&pool.install(|| betweenness_centrality(&s, false, true, 0)));
            let e = bits(&pool.install(|| edge_betweenness_centrality(&s, true, 0)));
            let (dn, mn) = diff(&seq, &n);
            let (de, me) = diff(&eseq, &e);
            let h = pool.install(|| brandes(&adj));
            let same = match &hand {
                None => {
                    hand = Some(h);
                    true
                }
                Some(x) => {
                    let b = |v: &[f64]| v.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
                    b(&x.0) == b(&h.0) && b(&x.1) == b(&h.1)
                }
            };
            println!("threads={t} run={run} rx node differ={dn} max_rel={mn:.1e} | edge differ={de} max_rel={me:.1e} | hand bit-identical={same}");
        }
    }
    // Sequential results also depend on insertion order of nodes/edges.
    let mut r = s.clone();
    r.clear_edges();
    let mut es: Vec<_> = s.edge_indices().map(|e| s.edge_endpoints(e).unwrap()).collect();
    es.reverse();
    for (a, b) in es {
        r.add_edge(a, b, 0);
    }
    let rv = bits(&betweenness_centrality(&r, false, true, usize::MAX));
    let (dn, mn) = diff(&seq, &rv);
    println!("sequential, edges inserted in reverse order: node differ={dn} max_rel={mn:.1e}");
}
