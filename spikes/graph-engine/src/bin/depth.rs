//! Recursion-depth probe: `depth <algorithm> <chain length>` on an 8 MiB stack
//! (main thread default) or a 2 MiB one (`--small`, the rayon/spawned default).
use petgraph::algo;
use petgraph::graph::{DiGraph, UnGraph};
use rustworkx_core::{connectivity as cx, dag_algo};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (name, n, small) = (args[1].clone(), args[2].parse::<u32>().unwrap(), args.len() > 3);
    let stack = if small { 2 << 20 } else { 8 << 20 };
    std::thread::Builder::new()
        .stack_size(stack)
        .spawn(move || {
            let e: Vec<(u32, u32)> = (0..n - 1).map(|i| (i, i + 1)).collect();
            let d = DiGraph::<(), ()>::from_edges(&e);
            let u = UnGraph::<(), ()>::from_edges(&e);
            let out = match name.as_str() {
                "tarjan_scc" => algo::tarjan_scc(&d).len(),
                "kosaraju_scc" => algo::kosaraju_scc(&d).len(),
                "toposort" => algo::toposort(&d, None).unwrap().len(),
                "longest_path" => dag_algo::longest_path(&d, |_| Ok::<usize, ()>(1)).unwrap().unwrap().1,
                "rx_articulation_points" => cx::articulation_points(&u, None).len(),
                "rx_bridges" => cx::bridges(&u).len(),
                "rx_connected_components" => cx::connected_components(&u).len(),
                "pg_articulation_points" => algo::articulation_points::articulation_points(&u).len(),
                "pg_bridges" => algo::bridges::bridges(&u).count(),
                _ => panic!("unknown"),
            };
            println!("{out}");
        })
        .unwrap()
        .join()
        .unwrap();
}
