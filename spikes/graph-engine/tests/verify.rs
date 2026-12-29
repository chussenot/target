//! Tiny graphs with hand-computed answers.
use graph_engine_spike::*;
use petgraph::Direction::{Incoming, Outgoing};
use petgraph::algo::{self, articulation_points::articulation_points as pg_ap, bridges::bridges as pg_bridges};
use petgraph::graph::{DiGraph, UnGraph};
use petgraph::stable_graph::{NodeIndex, StableUnGraph};
use petgraph::visit::{EdgeRef, IntoEdgeReferences, Reversed};
use rustworkx_core::centrality::{betweenness_centrality, edge_betweenness_centrality};
use rustworkx_core::connectivity::{articulation_points, bridges, connected_components};
use rustworkx_core::dag_algo::longest_path;
use rustworkx_core::traversal::{ancestors, descendants};

fn g(n: usize, e: &[(u32, u32)]) -> D {
    let mut g = D::default();
    for _ in 0..n {
        g.add_node(0);
    }
    for &(a, b) in e {
        g.add_edge(NodeIndex::new(a as usize), NodeIndex::new(b as usize), 0);
    }
    g
}
fn nx(i: usize) -> NodeIndex {
    NodeIndex::new(i)
}
fn close(got: &[Option<f64>], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (a, b) in got.iter().zip(want) {
        assert!((a.unwrap() - b).abs() < 1e-12, "{got:?} != {want:?}");
    }
}
fn bc(g: &D, ends: bool, norm: bool) -> Vec<Option<f64>> {
    betweenness_centrality(g, ends, norm, usize::MAX)
}

#[test]
fn betweenness_conventions() {
    let p = g(3, &[(0, 1), (1, 2)]);
    close(&bc(&p, false, false), &[0., 1., 0.]);
    close(&bc(&p, false, true), &[0., 0.5, 0.]); // 1/((n-1)(n-2))
    close(&bc(&p, true, false), &[2., 3., 2.]);
    close(&bc(&p, true, true), &[1. / 3., 0.5, 1. / 3.]); // 1/(n(n-1))
    close(&edge_betweenness_centrality(&p, false, usize::MAX), &[2., 2.]);
    close(&edge_betweenness_centrality(&p, true, usize::MAX), &[1. / 3., 1. / 3.]);
    // an isolated node changes the normalized value: n counts every node
    close(&bc(&g(4, &[(0, 1), (1, 2)]), false, true), &[0., 1. / 6., 0., 0.]);
    // n <= 2: normalization is skipped, not NaN
    close(&bc(&g(2, &[(0, 1)]), false, true), &[0., 0.]);
}

#[test]
fn betweenness_parallel_edges_and_self_loops() {
    let diamond = g(4, &[(0, 1), (0, 2), (1, 3), (2, 3)]);
    close(&bc(&diamond, false, false), &[0., 0.5, 0.5, 0.]);
    let multi = g(4, &[(0, 1), (0, 1), (0, 2), (1, 3), (2, 3)]);
    // parallel edges count as two shortest paths: 2/3 vs 1/3
    close(&bc(&multi, false, false), &[0., 2. / 3., 1. / 3., 0.]);
    close(&bc(&simple(&multi), false, false), &[0., 0.5, 0.5, 0.]);
    let lp = g(3, &[(0, 1), (1, 1), (1, 2)]);
    close(&bc(&lp, false, false), &[0., 1., 0.]); // self-loop ignored
}

#[test]
fn hand_brandes_matches() {
    let d = catalog(300, 1200, 0.05, 7);
    let s = simple(&d);
    let (n, e) = brandes(&Adj::new(&s, Outgoing));
    let rn = bc(&s, false, false);
    for (a, b) in n.iter().zip(&rn) {
        assert!((a - b.unwrap()).abs() < 1e-6 * a.abs().max(1.0));
    }
    let re = edge_betweenness_centrality(&s, false, usize::MAX);
    let adj = Adj::new(&s, Outgoing);
    for i in 0..adj.n() {
        for k in adj.start[i] as usize..adj.start[i + 1] as usize {
            let id = s.find_edge(nx(i), nx(adj.to[k] as usize)).unwrap();
            assert!((e[k] - re[id.index()].unwrap()).abs() < 1e-6 * e[k].max(1.0));
        }
    }
}

#[test]
fn degree_reach_blast() {
    let d = g(4, &[(0, 1), (0, 1), (1, 2), (3, 3), (3, 2)]);
    // raw neighbors repeat over parallel edges: fan-in/out must dedup
    assert_eq!(d.neighbors_directed(nx(1), Incoming).count(), 2);
    assert_eq!(Adj::new(&d, Incoming).of(1), &[0]);
    let mut blast: Vec<_> = ancestors(&d, nx(2)).map(|x| x.index()).collect();
    blast.sort();
    assert_eq!(blast, vec![0, 1, 2, 3]); // includes the start node
    assert_eq!(descendants(&d, nx(0)).count(), 3);
    assert!(algo::has_path_connecting(&d, nx(0), nx(2), None));
    assert!(!algo::has_path_connecting(&d, nx(2), nx(0), None));
    assert!(algo::has_path_connecting(Reversed(&d), nx(2), nx(0), None));
    let rev = Adj::new(&d, Incoming);
    assert_eq!(blast_bfs(&rev, &[0, 1, 2, 1], 3).iter().map(|x| x.0).collect::<Vec<_>>(), vec![0, 1, 3, 0]);
    assert_eq!(blast_bfs(&rev, &[0, 1, 2, 1], 3)[2], (3, 2));
    assert_eq!(blast_bitset(&d), vec![0, 1, 3, 0]);
}

#[test]
fn shortest_path() {
    let d = g(5, &[(0, 1), (1, 4), (0, 2), (2, 3), (3, 4)]);
    let (cost, path) = algo::astar(&d, nx(0), |v| v == nx(4), |_| 1u32, |_| 0).unwrap();
    assert_eq!((cost, path), (2, vec![nx(0), nx(1), nx(4)]));
    assert!(algo::astar(&d, nx(4), |v| v == nx(0), |_| 1u32, |_| 0).is_none());
}

#[test]
fn scc_and_depth() {
    // a -> (b <-> c) -> d, plus self-loop on d
    let d = g(4, &[(0, 1), (1, 2), (2, 1), (2, 3), (3, 3)]);
    for f in [algo::tarjan_scc::<&D>, algo::kosaraju_scc::<&D>] {
        let big: Vec<_> = f(&d).into_iter().filter(|c| c.len() > 1).collect();
        assert_eq!(big.len(), 1);
        assert_eq!(big[0].len(), 2);
    }
    assert_eq!(depths(&d, Outgoing), vec![2, 1, 1, 0]);
    assert_eq!(depths(&d, Incoming), vec![0, 1, 1, 2]);
    let r = longest_path(&d, |_| Ok::<usize, ()>(1)).unwrap();
    assert!(r.is_none(), "longest_path returns None on a cycle");
    // condensation() takes a Graph (not StableGraph) by value
    let c = algo::condensation(DiGraph::<(), ()>::from_edges([(0, 1), (1, 2), (2, 1), (2, 3), (3, 3)]), true);
    assert_eq!((c.node_count(), c.edge_count()), (3, 2));
    assert_eq!(longest_path(&c, |_| Ok::<usize, ()>(1)).unwrap().unwrap().1, 2);
}

#[test]
fn connectivity_on_u() {
    // triangle 0-1-2, tail 2-3, separate 4
    let d = g(5, &[(0, 1), (1, 0), (1, 2), (2, 0), (2, 3), (3, 3)]);
    let u = coupling(&d);
    assert_eq!(u.edge_count(), 4);
    assert_eq!(connected_components(&u).len(), 2);
    assert_eq!(connected_components(&d).len(), 2); // weak components, direction ignored
    // petgraph::algo::connected_components rejects StableGraph at compile time
    assert_eq!(articulation_points(&u, None).into_iter().collect::<Vec<_>>(), vec![nx(2)]);
    let b: Vec<_> = bridges(&u).into_iter().collect();
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].0.index() + b[0].1.index(), 5);
    // petgraph articulation_points panics on any StableGraph, holes or not
    assert!(std::panic::catch_unwind(|| pg_ap(&u)).is_err());
    assert_eq!(pg_bridges(&u).count(), 1);
}

#[test]
fn parallel_edges_break_bridge_detection() {
    // two edges between 0 and 1: neither is a bridge, both libraries say otherwise
    let u = UnGraph::<(), ()>::from_edges([(0, 1), (0, 1)]);
    assert_eq!(bridges(&u).len(), 1);
    assert_eq!(pg_bridges(&u).count(), 2);
}

#[test]
fn petgraph_accepts_directed_input_and_is_wrong() {
    // 0 -> 1 <- 2 : node 1 is a cut vertex of the underlying undirected graph.
    let d = DiGraph::<(), ()>::from_edges([(0, 1), (2, 1)]);
    assert!(pg_ap(&d).is_empty());
    let u = UnGraph::<(), ()>::from_edges([(0, 1), (2, 1)]);
    assert_eq!(pg_ap(&u).len(), 1);
}

#[test]
fn petgraph_articulation_points_on_stable_graph_with_holes() {
    let mut u = StableUnGraph::<(), ()>::default();
    let v: Vec<_> = (0..5).map(|_| u.add_node(())).collect();
    for w in v.windows(2) {
        u.add_edge(w[0], w[1], ());
    }
    u.remove_node(v[0]);
    let r = std::panic::catch_unwind(|| pg_ap(&u).len());
    println!("petgraph articulation_points with holes: {r:?}");
    assert!(r.is_err());
    assert_eq!(articulation_points(&u, None).len(), 2);
    assert_eq!(bridges(&u).len(), 3);
}

#[test]
fn what_if_index_stability() {
    let mut a = DiGraph::<&str, ()>::new();
    let (x, _y, z) = (a.add_node("x"), a.add_node("y"), a.add_node("z"));
    a.remove_node(x);
    assert!(a.node_weight(z).is_none()); // z moved into x's slot
    assert_eq!(a[x], "z");
    let mut s = petgraph::stable_graph::StableDiGraph::<&str, ()>::new();
    let (x, _y, z) = (s.add_node("x"), s.add_node("y"), s.add_node("z"));
    s.remove_node(x);
    assert_eq!(s[z], "z");
    // every rustworkx function used here accepts the holes
    let mut d = g(4, &[(0, 1), (1, 2), (2, 3)]);
    d.remove_node(nx(0));
    let b = bc(&d, false, false);
    assert_eq!(b, vec![None, Some(0.), Some(1.), Some(0.)]);
    assert_eq!(edge_betweenness_centrality(&d, false, usize::MAX).len(), d.edge_references().map(|e| e.id().index() + 1).max().unwrap());
    assert_eq!(connected_components(&coupling(&d)).len(), 1);
}
