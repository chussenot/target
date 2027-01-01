//! Disposable, to explain R31 only: the traversal of TARGET, copied, with its two differences
//! from the code of the graph engine study taken out one at a time. Sequential, no mask.
use target_core::projection::Projection;

macro_rules! variant {
    ($name:ident, $int:ty, $incoming:expr) => {
        /// Node sums, and the edges read by the second pass.
        pub fn $name(p: &Projection) -> (Vec<f64>, u64) {
            const UNSEEN: $int = <$int>::MAX;
            let n = p.node_count();
            let (mut out, mut out_pair, mut out_start) = (Vec::<$int>::new(), Vec::<$int>::new(), vec![0usize]);
            let (mut inc, mut inc_start) = (Vec::<($int, $int)>::new(), vec![0usize]);
            for ix in p.node_indices() {
                for &e in p.outgoing(ix) {
                    out.push(p.pair(e).target.0 as $int);
                    out_pair.push(e.0 as $int);
                }
                out_start.push(out.len());
                inc.extend(p.incoming(ix).iter().map(|&e| (p.pair(e).source.0 as $int, e.0 as $int)));
                inc_start.push(inc.len());
            }
            let (mut nodes, mut pairs) = (vec![0.0f64; n], vec![0.0f64; out.len()]);
            let (mut distance, mut chains, mut beyond) = (vec![UNSEEN; n], vec![0.0f64; n], vec![0.0f64; n]);
            let mut reached: Vec<$int> = Vec::with_capacity(n);
            let mut read = 0u64;
            for source in 0..n {
                distance[source] = 0;
                chains[source] = 1.0;
                reached.push(source as $int);
                let mut next = 0;
                while let Some(&from) = reached.get(next) {
                    let from = from as usize;
                    next += 1;
                    let step = distance[from] + 1;
                    for &to in &out[out_start[from]..out_start[from + 1]] {
                        let i = to as usize;
                        if distance[i] == UNSEEN {
                            distance[i] = step;
                            reached.push(to);
                        }
                        if distance[i] == step {
                            chains[i] += chains[from];
                        }
                    }
                }
                for &v in reached.iter().rev() {
                    let v = v as usize;
                    if $incoming {
                        if v == source { continue; }
                        let per_chain = (1.0 + beyond[v]) / chains[v];
                        let step = distance[v];
                        let edges = &inc[inc_start[v]..inc_start[v + 1]];
                        read += edges.len() as u64;
                        for &(from, pair) in edges {
                            let from = from as usize;
                            if distance[from] != UNSEEN && distance[from] + 1 == step {
                                let share = chains[from] * per_chain;
                                pairs[pair as usize] += share;
                                beyond[from] += share;
                            }
                        }
                        nodes[v] += beyond[v];
                    } else {
                        let step = distance[v] + 1;
                        let (a, b) = (out_start[v], out_start[v + 1]);
                        read += (b - a) as u64;
                        for e in a..b {
                            let w = out[e] as usize;
                            if distance[w] == step {
                                let share = chains[v] / chains[w] * (1.0 + beyond[w]);
                                beyond[v] += share;
                                pairs[out_pair[e] as usize] += share;
                            }
                        }
                        if v != source { nodes[v] += beyond[v]; }
                    }
                }
                for &v in &reached {
                    let v = v as usize;
                    distance[v] = UNSEEN;
                    chains[v] = 0.0;
                    beyond[v] = 0.0;
                }
                reached.clear();
            }
            std::hint::black_box(&pairs);
            (nodes, read)
        }
    };
}
variant!(incoming_usize, usize, true);
variant!(incoming_u32, u32, true);
variant!(outgoing_usize, usize, false);
variant!(outgoing_u32, u32, false);
