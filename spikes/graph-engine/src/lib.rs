//! Disposable spike code for TARGET spike 3 (graph engine).
use petgraph::Direction;
use petgraph::stable_graph::{NodeIndex, StableDiGraph};
use petgraph::visit::{EdgeRef, IntoEdgeReferences};
use rand::{RngExt, SeedableRng};
use rand_pcg::Pcg64;
use rayon::prelude::*;

/// Node weight: kind 0 = component, 1 = API, 2 = resource. Edge weight: class.
pub type D = StableDiGraph<u8, u8>;

/// Service-catalog-like generator. Components form a call stack (a lower index
/// calls a higher one), choices are skewed to create hubs, and `back` is the
/// share of consumption edges that may point anywhere, which creates cycles.
pub fn catalog(n: usize, m: usize, back: f64, seed: u64) -> D {
    let mut rng = Pcg64::seed_from_u64(seed);
    let (nc, na) = (n * 45 / 100, n * 30 / 100);
    let nr = n - nc - na;
    let mut g = D::with_capacity(n, m);
    let ids: Vec<NodeIndex> = (0..n)
        .map(|i| g.add_node(if i < nc { 0 } else if i < nc + na { 1 } else { 2 }))
        .collect();
    let comps = &ids[..nc];
    let apis = &ids[nc..nc + na];
    let res = &ids[nc + na..];
    // API i is provided by component provider[i] (api -> provider).
    let provider: Vec<usize> = (0..na).map(|i| i * nc / na).collect();
    for i in 0..na {
        g.add_edge(apis[i], comps[provider[i]], 3);
    }
    let skew = |rng: &mut Pcg64, len: usize| {
        let u: f64 = rng.random();
        ((u * u * u) * len as f64) as usize
    };
    while g.edge_count() < m {
        let c = rng.random_range(0..nc);
        let r: f64 = rng.random();
        let e = if r < 0.50 {
            // consume an API provided lower in the stack (hubs at the bottom)
            let a = if rng.random::<f64>() < back {
                rng.random_range(0..na)
            } else {
                let lo = c * na / nc + 2;
                if lo >= na { continue; }
                na - 1 - skew(&mut rng, na - lo)
            };
            (comps[c], apis[a], 2)
        } else if r < 0.75 {
            (comps[c], res[skew(&mut rng, nr)], 1)
        } else if r < 0.99 {
            if c + 1 >= nc { continue; }
            (comps[c], comps[nc - 1 - skew(&mut rng, nc - c - 1)], 0)
        } else {
            // second edge class between an existing pair (parallel edge in D)
            let k = rng.random_range(0..g.edge_count());
            let (s, t) = g.edge_endpoints(petgraph::stable_graph::EdgeIndex::new(k)).unwrap();
            g.add_edge(s, t, 9);
            continue;
        };
        if g.find_edge(e.0, e.1).is_none() {
            g.add_edge(e.0, e.1, e.2);
        }
    }
    g
}

/// D with parallel edges merged and self-loops dropped. Node indices are kept.
pub fn simple(d: &D) -> D {
    let mut s = d.clone();
    s.clear_edges();
    let mut pairs: Vec<_> = d
        .edge_references()
        .filter(|e| e.source() != e.target())
        .map(|e| (e.source(), e.target()))
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    for (a, b) in pairs {
        s.add_edge(a, b, 0);
    }
    s
}

/// Coupling projection U: undirected, simple. Node indices are kept.
pub fn coupling(d: &D) -> petgraph::stable_graph::StableUnGraph<u8, ()> {
    let mut u = petgraph::stable_graph::StableUnGraph::<u8, ()>::default();
    // Re-create holes so indices match D.
    for i in 0..petgraph::visit::NodeIndexable::node_bound(d) {
        u.add_node(*d.node_weight(NodeIndex::new(i)).unwrap_or(&255));
    }
    let holes: Vec<_> = u.node_indices().filter(|&i| u[i] == 255).collect();
    for h in holes {
        u.remove_node(h);
    }
    let mut pairs: Vec<_> = d
        .edge_references()
        .filter(|e| e.source() != e.target())
        .map(|e| (e.source().min(e.target()), e.source().max(e.target())))
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    for (a, b) in pairs {
        u.add_edge(a, b, ());
    }
    u
}

/// Longest chain below (dependencies) of every node, SCCs condensed.
/// `kosaraju_scc` yields sinks first, which is the order the DP needs.
pub fn depths(g: &D, dir: Direction) -> Vec<usize> {
    let mut sccs = petgraph::algo::kosaraju_scc(g); // iterative, unlike tarjan_scc
    if dir == Direction::Incoming {
        sccs.reverse();
    }
    let bound = petgraph::visit::NodeIndexable::node_bound(g);
    let mut comp = vec![usize::MAX; bound];
    let mut depth = vec![0; bound];
    for (c, members) in sccs.iter().enumerate() {
        for &v in members {
            comp[v.index()] = c;
        }
        let d = members
            .iter()
            .flat_map(|&v| g.neighbors_directed(v, dir))
            .filter(|w| comp[w.index()] != c)
            .map(|w| depth[w.index()] + 1)
            .max()
            .unwrap_or(0);
        for &v in members {
            depth[v.index()] = d;
        }
    }
    depth
}

/// Compact adjacency (dense indices 0..n; requires a graph without holes).
pub struct Adj {
    pub start: Vec<u32>,
    pub to: Vec<u32>,
}

impl Adj {
    pub fn new(g: &D, dir: Direction) -> Adj {
        let n = petgraph::visit::NodeIndexable::node_bound(g);
        let mut start = vec![0u32];
        let mut to = Vec::new();
        for i in 0..n {
            let mut v: Vec<u32> = g
                .neighbors_directed(NodeIndex::new(i), dir)
                .map(|x| x.index() as u32)
                .collect();
            v.sort_unstable();
            v.dedup();
            to.extend(v);
            start.push(to.len() as u32);
        }
        Adj { start, to }
    }
    pub fn n(&self) -> usize {
        self.start.len() - 1
    }
    #[inline]
    pub fn of(&self, v: usize) -> &[u32] {
        &self.to[self.start[v] as usize..self.start[v + 1] as usize]
    }
}

/// Deterministic parallel Brandes: fixed source chunks, reduced in chunk order.
/// Returns (node, edge) betweenness, unnormalized. Edge ids index `a.to`.
pub fn brandes(a: &Adj) -> (Vec<f64>, Vec<f64>) {
    let n = a.n();
    const CHUNKS: usize = 64;
    let size = n.div_ceil(CHUNKS).max(1);
    let parts: Vec<(Vec<f64>, Vec<f64>)> = (0..CHUNKS)
        .into_par_iter()
        .map(|c| {
            let (mut nb, mut eb) = (vec![0.0; n], vec![0.0; a.to.len()]);
            let (mut dist, mut sigma, mut delta) = (vec![u32::MAX; n], vec![0.0; n], vec![0.0; n]);
            let mut order: Vec<u32> = Vec::with_capacity(n);
            for s in (c * size)..((c + 1) * size).min(n) {
                order.clear();
                order.push(s as u32);
                dist[s] = 0;
                sigma[s] = 1.0;
                let mut head = 0;
                while head < order.len() {
                    let v = order[head] as usize;
                    head += 1;
                    for &w in a.of(v) {
                        let w = w as usize;
                        if dist[w] == u32::MAX {
                            dist[w] = dist[v] + 1;
                            order.push(w as u32);
                        }
                        if dist[w] == dist[v] + 1 {
                            sigma[w] += sigma[v];
                        }
                    }
                }
                for &v in order.iter().rev() {
                    let v = v as usize;
                    for e in a.start[v] as usize..a.start[v + 1] as usize {
                        let w = a.to[e] as usize;
                        if dist[w] == dist[v] + 1 {
                            let x = sigma[v] / sigma[w] * (1.0 + delta[w]);
                            delta[v] += x;
                            eb[e] += x;
                        }
                    }
                    if v != s {
                        nb[v] += delta[v];
                    }
                }
                for &v in &order {
                    let v = v as usize;
                    dist[v] = u32::MAX;
                    sigma[v] = 0.0;
                    delta[v] = 0.0;
                }
            }
            (nb, eb)
        })
        .collect();
    let (mut nb, mut eb) = (vec![0.0; n], vec![0.0; a.to.len()]);
    for (pn, pe) in parts {
        nb.iter_mut().zip(pn).for_each(|(x, y)| *x += y);
        eb.iter_mut().zip(pe).for_each(|(x, y)| *x += y);
    }
    (nb, eb)
}

/// Blast radius size of every node: one BFS per node, reused buffers, rayon.
/// `rev` is the Incoming adjacency. `group[v]` (system/owner id) is also counted
/// distinct among the reachers. Returns (nodes, distinct groups), self excluded.
pub fn blast_bfs(rev: &Adj, group: &[u32], ngroups: usize) -> Vec<(u32, u32)> {
    let n = rev.n();
    (0..n)
        .into_par_iter()
        .map_init(
            || (vec![u32::MAX; n], vec![u32::MAX; ngroups], Vec::<u32>::new()),
            |(seen, gseen, q), s| {
                q.clear();
                q.push(s as u32);
                seen[s] = s as u32;
                let (mut head, mut groups) = (0, 0);
                while head < q.len() {
                    let v = q[head] as usize;
                    head += 1;
                    for &w in rev.of(v) {
                        if seen[w as usize] != s as u32 {
                            seen[w as usize] = s as u32;
                            q.push(w);
                            let gr = group[w as usize] as usize;
                            if gseen[gr] != s as u32 {
                                gseen[gr] = s as u32;
                                groups += 1;
                            }
                        }
                    }
                }
                (q.len() as u32 - 1, groups)
            },
        )
        .collect()
}

/// Blast radius sizes by bitset union over the SCC condensation (sequential).
pub fn blast_bitset(g: &D) -> Vec<u32> {
    let n = petgraph::visit::NodeIndexable::node_bound(g);
    let words = n.div_ceil(64);
    let mut sccs = petgraph::algo::kosaraju_scc(g);
    sccs.reverse(); // sources (dependents) first
    let mut comp = vec![usize::MAX; n];
    for (c, m) in sccs.iter().enumerate() {
        for v in m {
            comp[v.index()] = c;
        }
    }
    let mut bits = vec![0u64; words * sccs.len()];
    let mut out = vec![0u32; n];
    for (c, members) in sccs.iter().enumerate() {
        let (before, rest) = bits.split_at_mut(c * words);
        let row = &mut rest[..words];
        for &v in members {
            row[v.index() / 64] |= 1 << (v.index() % 64);
            for w in g.neighbors_directed(v, Direction::Incoming) {
                let p = comp[w.index()];
                if p != c {
                    let src = &before[p * words..(p + 1) * words];
                    row.iter_mut().zip(src).for_each(|(a, b)| *a |= b);
                }
            }
        }
        let count: u32 = row.iter().map(|w| w.count_ones()).sum();
        for v in members {
            out[v.index()] = count - 1;
        }
    }
    out
}
