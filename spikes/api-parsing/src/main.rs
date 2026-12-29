//! Usage: spike <saphyr|saphyr-default|yamlserde|norway|json|value|proto|apollo|gqlparser|events> <file>
//! Runs on a 2 MiB thread (tokio worker default) and reports time and peak heap.
mod extract;
use extract::{Doc, Out, walk};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static CUR: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let c = CUR.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(c, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CUR.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static A: Counting = Counting;

fn report(r: &serde_saphyr::budget::BudgetReport) {
    eprintln!(
        "budget: events={} nodes={} aliases={} anchors={} depth={} scalar_bytes={}",
        r.events, r.nodes, r.aliases, r.anchors, r.max_depth, r.total_scalar_bytes
    );
}

fn saphyr(s: &str, raised: bool) -> Result<Out, String> {
    let o = if raised {
        // Recommended budgets: see the study.
        serde_saphyr::options! {
            budget: serde_saphyr::budget! {
                max_events: 2_000_000,
                max_nodes: 2_000_000,
                max_depth: 64,
                max_aliases: 10_000,
                max_anchors: 10_000,
                max_recorded_anchor_events: 200_000,
                max_recorded_anchor_bytes: 8 * 1024 * 1024,
                max_documents: 16,
                max_total_scalar_bytes: 16 * 1024 * 1024,
            },
            duplicate_keys: serde_saphyr::DuplicateKeyPolicy::Error,
            with_snippet: false,
            budget_report: Some(report as fn(&serde_saphyr::budget::BudgetReport)),
        }
    } else {
        serde_saphyr::options! { with_snippet: false }
    };
    serde_saphyr::from_str_with_options::<Doc>(s, o).map(walk).map_err(|e| e.to_string())
}

fn run(mode: &str, bytes: &[u8]) -> Result<Out, String> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let s = std::str::from_utf8(bytes).map_err(|e| format!("invalid-encoding: {e}"))?;
    match mode {
        "saphyr" => saphyr(s, true),
        "saphyr-default" => saphyr(s, false),
        "yamlserde" => yaml_serde::from_str::<Doc>(s).map(walk).map_err(|e| e.to_string()),
        "norway" => serde_norway::from_str::<Doc>(s).map(walk).map_err(|e| e.to_string()),
        "json" => serde_json::from_str::<Doc>(s).map(walk).map_err(|e| e.to_string()),
        // Generic tree, for the memory comparison.
        "value" => serde_json::from_str::<serde_json::Value>(s)
            .map(|v| Out { format: format!("value:{}", v.is_object()), status: "parsed", ops: vec![] })
            .map_err(|e| e.to_string()),
        "yvalue-yamlserde" => yaml_serde::from_str::<yaml_serde::Value>(s)
            .map(|v| Out { format: format!("value:{}", v.is_mapping()), status: "parsed", ops: vec![] })
            .map_err(|e| e.to_string()),
        "yvalue-saphyr" => serde_saphyr::from_str::<serde_json::Value>(s)
            .map(|v| Out { format: format!("value:{}", v.is_object()), status: "parsed", ops: vec![] })
            .map_err(|e| e.to_string()),
        "proto" => extract::proto(s),
        "apollo" => extract::graphql_apollo(s),
        "gqlparser" => extract::graphql_gp(s),
        _ => Err("unknown mode".into()),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (mode, path) = (a[1].clone(), a[2].clone());
    let show = a.get(3).is_some();
    let bytes = std::fs::read(&path).expect("read");
    let size = bytes.len();
    let t = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            let base = CUR.load(Relaxed);
            PEAK.store(base, Relaxed);
            let start = std::time::Instant::now();
            let r = run(&mode, &bytes);
            (r, start.elapsed(), PEAK.load(Relaxed) - base, mode)
        })
        .unwrap();
    let (r, el, peak, mode) = t.join().expect("panic");
    let ms = el.as_secs_f64() * 1000.0;
    let mb = peak as f64 / 1e6;
    let name = path.rsplit('/').next().unwrap();
    match r {
        Ok(o) => {
            println!("{mode:10} {name:28} {size:>10}B {ms:>9.1}ms {mb:>8.1}MB {} {} ops={}", o.format, o.status, o.ops.len());
            if show {
                for op in o.ops.iter().take(6) {
                    println!("    {op}");
                }
            }
        }
        Err(e) => {
            let e: String = e.chars().take(130).collect();
            println!("{mode:10} {name:28} {size:>10}B {ms:>9.1}ms {mb:>8.1}MB ERR {}", e.replace('\n', " "));
        }
    }
}
