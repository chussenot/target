//! `mise run bench`: wall time and peak memory of every command, and latency and resident
//! memory of the service, on two generated catalogs.
//!
//! ```text
//! cargo run --release --locked -p target-cli --example bench [-- --entities N --relations N --seed N --runs N --requests N --whatif-requests N]
//! ```
//!
//! The two catalogs (`crates/target-fixtures`, `fixtures/README.md`):
//!
//! - `generated-large`: 10,000 entities and 40,000 declared relations unless told
//!   otherwise, shaped like a catalog and nearly acyclic. Its measures have no prefix.
//! - `generated-dense`: as many Components, APIs and Resources, four dependency
//!   declarations per entity, every one an edge of D, and one large cycle. Its measures
//!   start with `dense.`. It is where a blast radius per node and betweenness cost the most.
//!
//! Each is ingested into a data directory of its own, and the program prints one line per
//! measure:
//!
//! ```text
//! <command> wall_ms=<milliseconds> peak_rss_kb=<kibibytes> output_bytes=<bytes>
//! load.<step> wall_ms=<milliseconds> rss_kb=<kibibytes>
//! analysis.<part> wall_ms=<milliseconds>
//! serve.ready wall_ms=<milliseconds> rss_kb=<kibibytes> peak_rss_kb=<kibibytes>
//! serve.<request> requests=<count> p50_ms=<ms> p95_ms=<ms> max_ms=<ms> body_bytes=<bytes>
//! serve.after-requests rss_kb=<kibibytes> peak_rss_kb=<kibibytes>
//! ```
//!
//! Lines that start with `#` describe the run. Everything else is `name key=value ...`, so
//! that the output can be committed as a baseline and compared.
//!
//! # How a measure is taken
//!
//! Each command measure is one process: this program starts itself again with `--measure`,
//! and the child runs the command through `target_cli::cli::run`, which is the whole of the
//! `target` binary but its three-line `main`. The standard output of the command is kept in
//! memory and counted, as a shell would hold it in a pipe. The wall time is the time of that
//! call; the peak memory is `VmHWM` of the child, read from `/proc/self/status` when the
//! command returns (Linux only: `unavailable` elsewhere). A measure is repeated `--runs`
//! times (3 unless told otherwise): the line holds the shortest time and the largest peak.
//!
//! The `load.*` lines split what every command does first, reading the snapshot and checking
//! its id against its content; the `analysis.*` lines split the analysis into its parts.
//! Both are taken in one more child process, once, on one thread but the last line, which
//! is the whole analysis on the worker threads a command has by default: they say what
//! dominates, and are not commands. `analysis.reach` is one traversal per node and per
//! direction, members and all, which the analysis does not do: it counts them at once
//! (`analysis.closures`). `rss_kb` is the resident set when the step ends.
//!
//! The `serve.*` lines are `target serve` in a child process, on a loopback port, without a
//! catalog to refresh from. `serve.ready` is the time from the start of the process to the
//! first `200` of `/readyz`, asked every millisecond, and the resident set of the process
//! then. Each request line is a fixed number of requests, one after the other, each on a
//! connection of its own, timed from the connection to the last byte of the answer: the
//! median, the 95th percentile (nearest rank) and the slowest. `--requests` (200 unless told
//! otherwise) for the requests that read the analysis, `--whatif-requests` (20) for the
//! what-ifs, which compute one each.
//! `serve.after-requests` is the resident set once every request was answered.
//!
//! No benchmarking framework: the measures are whole commands and whole requests, where a
//! process and a clock are enough.

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use clap::Parser;
use target_cli::cli::{self, Cli};
use target_cli::store::{Selector, SnapshotStore};
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::metrics::Attributes;
use target_core::metrics::betweenness::Betweenness;
use target_core::metrics::closure::Closures;
use target_core::metrics::reach::Reach;
use target_core::metrics::structure::Structure;
use target_core::model::Snapshot;
use target_core::projection::Projection;
use target_fixtures::generated_dense;
use target_fixtures::generated_large::{Spec, generate};

const USAGE: &str = "usage: bench [--seed N] [--entities N] [--relations N] [--runs N] [--requests N] [--whatif-requests N]";

/// How long the service is given to answer `/readyz` with `200`.
const READY_TIMEOUT: Duration = Duration::from_secs(120);
/// How long one request is given.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// One measure, as a child prints it and the parent reads it.
#[derive(Debug, Clone, Copy)]
struct Measure {
    wall_ms: f64,
    /// `None` where the platform does not tell.
    peak_rss_kb: Option<u64>,
    output_bytes: usize,
}

impl Measure {
    fn line(&self, name: &str) -> String {
        format!(
            "{name} wall_ms={:.1} peak_rss_kb={} output_bytes={}",
            self.wall_ms,
            kb(self.peak_rss_kb),
            self.output_bytes
        )
    }

    fn parse(line: &str) -> Option<Self> {
        let mut fields = line.split_whitespace();
        let mut value = |key: &str| fields.next()?.strip_prefix(key)?.strip_prefix('=');
        Some(Self {
            wall_ms: value("wall_ms")?.parse().ok()?,
            peak_rss_kb: value("peak_rss_kb")?.parse().ok(),
            output_bytes: value("output_bytes")?.parse().ok()?,
        })
    }
}

/// One line of `/proc/<process>/status`, in kibibytes: `VmHWM` is the peak resident set,
/// `VmRSS` the resident set now. `None` where the platform does not tell.
fn status_kb(process: &str, key: &str) -> Option<u64> {
    let status = fs::read_to_string(format!("/proc/{process}/status")).ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// The peak resident set of this process, in kibibytes.
fn peak_rss_kb() -> Option<u64> {
    status_kb("self", "VmHWM")
}

/// A number of kibibytes, or `unavailable`.
fn kb(value: Option<u64>) -> String {
    value.map_or_else(|| "unavailable".to_owned(), |value| value.to_string())
}

fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// The child of one measure: runs one `target` command line and prints its measure.
fn measure_command(arguments: &[String]) -> ExitCode {
    let line = std::iter::once("target".to_owned()).chain(arguments.iter().cloned());
    let parsed = match Cli::try_parse_from(line) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("bench: {error}");
            return ExitCode::from(2);
        }
    };
    let mut output = Vec::new();
    let started = Instant::now();
    // Standard error is not locked for the run: the service writes its log there from
    // other threads.
    let code = cli::run(&parsed, &mut output, &mut std::io::stderr());
    let wall_ms = milliseconds(started);
    if code != ExitCode::SUCCESS {
        return code;
    }
    let measure = Measure {
        wall_ms,
        peak_rss_kb: peak_rss_kb(),
        output_bytes: output.len(),
    };
    println!("{}", measure.line("measure"));
    ExitCode::SUCCESS
}

/// The child of the `load.*` and `analysis.*` lines: the steps of reading the latest
/// snapshot, then the parts of its analysis, one after the other on this thread. `prefix`
/// starts every line.
fn measure_phases(data_dir: &Path, prefix: &str) -> ExitCode {
    let failed = |error: &dyn std::fmt::Display| {
        eprintln!("bench: {error}");
        ExitCode::FAILURE
    };
    let store = SnapshotStore::open(data_dir);
    let path = match store.latest() {
        Ok(Some(id)) => store.snapshot_path(&id),
        Ok(None) => return failed(&"nothing was ingested"),
        Err(error) => return failed(&error),
    };
    let step = |name: &str, started: Instant| {
        println!(
            "{prefix}load.{name} wall_ms={:.1} rss_kb={}",
            milliseconds(started),
            kb(status_kb("self", "VmRSS"))
        );
    };

    // What `SnapshotStore::select` does, step by step.
    let started = Instant::now();
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => return failed(&error),
    };
    step("read", started);
    let started = Instant::now();
    let snapshot: Snapshot = match serde_json::from_slice(&bytes) {
        Ok(snapshot) => snapshot,
        Err(error) => return failed(&error),
    };
    step("parse", started);
    let started = Instant::now();
    if let Err(error) = snapshot.verify_id() {
        return failed(&error);
    }
    step("verify-id", started);
    let file_bytes = bytes.len();
    drop(bytes);
    drop(snapshot);

    let started = Instant::now();
    let selected = match store.select(&Selector::parse("latest")) {
        Ok(selected) => selected,
        Err(error) => return failed(&error),
    };
    step("whole", started);
    println!(
        "# {prefix}load: a snapshot file of {file_bytes} bytes; peak resident set {} kB once loaded",
        kb(peak_rss_kb())
    );

    let content = &selected.snapshot.content;
    let config = AnalysisConfig::default();
    let phase = |name: &str, started: Instant| {
        println!(
            "{prefix}analysis.{name} wall_ms={:.1}",
            milliseconds(started)
        );
    };

    let started = Instant::now();
    let projection = match Projection::build(content, &config) {
        Ok(projection) => projection,
        Err(error) => return failed(&error),
    };
    phase("projection", started);

    let started = Instant::now();
    let structure = Structure::compute(&projection);
    phase("structure", started);

    let started = Instant::now();
    let betweenness = Betweenness::compute(&projection);
    phase("betweenness", started);

    // Every blast radius and every exposure, members and all: one pair of traversals per
    // node. What a dossier does for one node, and what the analysis did for every node
    // before it counted them over the condensation.
    let attributes = Attributes::read(&projection, content);
    let mut reach = Reach::new(&projection, &attributes);
    let started = Instant::now();
    let mut members = 0_usize;
    for ix in projection.node_indices() {
        members += reach
            .transitive_dependents(ix)
            .map_or(0, |nodes| nodes.len());
        members += reach
            .transitive_requirements(ix)
            .map_or(0, |nodes| nodes.len());
    }
    phase("reach", started);

    // The size of every blast radius and of every exposure at once, over the condensation:
    // what the analysis does.
    let started = Instant::now();
    let closures = Closures::compute(&projection, &[]);
    phase("closures", started);

    let started = Instant::now();
    let analysis = Analysis::compute(content, &config);
    phase("whole", started);

    // And on the worker threads a command has by default.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(threads).build() else {
        return failed(&"the worker threads could not be started");
    };
    let started = Instant::now();
    let on_threads = Analysis::compute_in(content, &config, &pool);
    phase(&format!("whole.threads={threads}"), started);

    let largest_cycle = structure
        .cycles()
        .iter()
        .map(|cycle| cycle.members.len())
        .max()
        .unwrap_or(0);
    println!(
        "# {prefix}analysis: {} nodes of D ({} unmasked), {} edges of D, {} edges of D-simple, {} cycles, the largest of {largest_cycle} nodes, {} islands, {} members over every blast radius and exposure",
        projection.node_count(),
        projection.unmasked_count(),
        projection.edges().len(),
        projection.pairs().len(),
        structure.cycles().len(),
        structure.islands().len(),
        members
    );
    // Kept until here so that nothing is optimised away.
    if analysis.is_err()
        || analysis != on_threads
        || betweenness.population() != projection.unmasked_count()
        || closures
            .exposure(target_core::projection::NodeIx(projection.node_count()))
            .is_some()
    {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// Starts this program again and gives the standard output of the child.
fn child(arguments: &[String]) -> Result<String, String> {
    let program = env::current_exe().map_err(|error| error.to_string())?;
    let output = Command::new(program)
        .args(arguments)
        .env_remove("TARGET_DATA_DIR")
        .env_remove("TARGET_CATALOG_URL")
        .env_remove("TARGET_CATALOG_TOKEN")
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "`{}` failed: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

/// One command line of `target`, measured `runs` times: the shortest time, the largest peak.
fn measured(command: &[&str], runs: usize) -> Result<Measure, String> {
    let mut arguments = vec!["--measure".to_owned()];
    arguments.extend(command.iter().map(|&argument| argument.to_owned()));
    let mut best: Option<Measure> = None;
    for _ in 0..runs.max(1) {
        let output = child(&arguments)?;
        let measure = output
            .lines()
            .find_map(|line| Measure::parse(line.strip_prefix("measure ")?))
            .ok_or_else(|| format!("no measure in the output of `{}`", command.join(" ")))?;
        best = Some(best.map_or(measure, |best| Measure {
            wall_ms: best.wall_ms.min(measure.wall_ms),
            peak_rss_kb: best.peak_rss_kb.max(measure.peak_rss_kb),
            output_bytes: measure.output_bytes,
        }));
    }
    best.ok_or_else(|| "no run".to_owned())
}

struct Options {
    spec: Spec,
    runs: usize,
    requests: usize,
    whatif_requests: usize,
}

fn options(arguments: &[String]) -> Result<Options, String> {
    let mut spec = Spec::large();
    let mut relations = None;
    let mut runs = 3;
    let mut requests = 200;
    let mut whatif_requests = 20;
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let mut number = |name: &str| -> Result<usize, String> {
            rest.next()
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| format!("{name} takes a number"))
        };
        match argument.as_str() {
            "--seed" => spec.seed = number("--seed")? as u64,
            "--entities" => spec.entities = number("--entities")?,
            "--relations" => relations = Some(number("--relations")?),
            "--runs" => runs = number("--runs")?,
            "--requests" => requests = number("--requests")?,
            "--whatif-requests" => whatif_requests = number("--whatif-requests")?,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    spec.relations = relations.unwrap_or(spec.entities * 4);
    Ok(Options {
        spec,
        runs,
        requests: requests.max(1),
        whatif_requests: whatif_requests.max(1),
    })
}

/// A directory of its own for one run, removed when the run ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Writes the `entities.yaml` of a catalog into `directory`.
fn write_yaml(directory: &Path, yaml: &str) -> Result<(), String> {
    fs::create_dir_all(directory)
        .and_then(|()| fs::write(directory.join("entities.yaml"), yaml))
        .map_err(|error| format!("`{}` cannot be written: {error}", directory.display()))
}

/// Generates the catalog of `spec` into `directory`.
fn write_catalog(directory: &Path, spec: &Spec) -> Result<(), String> {
    let started = Instant::now();
    let generated = generate(spec).map_err(|error| error.to_string())?;
    let yaml = generated.to_yaml();
    let wall_ms = milliseconds(started);
    write_yaml(directory, &yaml)?;
    println!(
        "# catalog {}: {} entities, {} declared relations, {} relation entries, {} bytes of YAML, generated in {wall_ms:.1} ms",
        directory
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        spec.entities,
        spec.relations,
        generated.relation_entries(),
        yaml.len(),
    );
    Ok(())
}

/// Generates the dense catalog of `spec` into `directory`.
fn write_dense_catalog(directory: &Path, spec: &generated_dense::Spec) -> Result<(), String> {
    let started = Instant::now();
    let generated = generated_dense::generate(spec).map_err(|error| error.to_string())?;
    let yaml = generated.to_yaml();
    let wall_ms = milliseconds(started);
    write_yaml(directory, &yaml)?;
    println!(
        "# catalog generated-dense: {} entities ({} Components, APIs and Resources), {} dependency declarations of {} declared relations, {} relation entries, {} bytes of YAML, generated in {wall_ms:.1} ms",
        generated.entities.len(),
        spec.entities,
        spec.dependencies,
        generated.declared_relations,
        generated.relation_entries(),
        yaml.len(),
    );
    Ok(())
}

/// The target of the dossier and of the what-if: the one with the greatest blast radius of
/// the latest snapshot, the first in id order among equals. The first row of `target targets`.
fn heaviest_target(store: &SnapshotStore) -> Result<String, String> {
    let selected = store
        .select(&Selector::parse("latest"))
        .map_err(|error| error.to_string())?;
    let analysis = Analysis::compute(&selected.snapshot.content, &AnalysisConfig::default())
        .map_err(|error| error.to_string())?;
    let projection = analysis.projection();
    analysis
        .targets()
        .max_by(|(a, left), (b, right)| {
            left.blast_radius
                .cmp(&right.blast_radius)
                .then_with(|| projection.node(*b).id.cmp(&projection.node(*a).id))
        })
        .map(|(ix, _)| projection.node(ix).id.clone())
        .ok_or_else(|| "the snapshot has no target".to_owned())
}

/// `target ingest --from-file` of `catalog`, measured: each run goes to a fresh data
/// directory, so that each one stores the snapshot; then once more into `data`, the
/// directory the other measures read. Gives the id of the snapshot.
fn ingested(
    prefix: &str,
    scratch: &Path,
    catalog: &Path,
    data: &Path,
    runs: usize,
) -> Result<String, String> {
    let catalog_text = text(catalog);
    let mut ingest: Option<Measure> = None;
    for run in 0..runs.max(1) {
        let fresh = text(&scratch.join(format!("{prefix}data-ingest-{run}")));
        let measure = measured(
            &["ingest", "--from-file", &catalog_text, "--data-dir", &fresh],
            1,
        )?;
        ingest = Some(ingest.map_or(measure, |best| Measure {
            wall_ms: best.wall_ms.min(measure.wall_ms),
            peak_rss_kb: best.peak_rss_kb.max(measure.peak_rss_kb),
            output_bytes: measure.output_bytes,
        }));
    }
    if let Some(ingest) = ingest {
        println!("{}", ingest.line(&format!("{prefix}ingest")));
    }
    measured(
        &[
            "ingest",
            "--from-file",
            &catalog_text,
            "--data-dir",
            &text(data),
        ],
        1,
    )?;
    SnapshotStore::open(data)
        .latest()
        .map_err(|error| error.to_string())?
        .map(|id| id.to_string())
        .ok_or_else(|| "nothing was ingested".to_owned())
}

/// The commands that read the latest snapshot of `data`, measured: one line each.
fn commands(prefix: &str, data: &Path, target: &str, runs: usize) -> Result<(), String> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let threads_text = threads.to_string();
    let data_text = text(data);
    let on = ["--data-dir", data_text.as_str(), "--format", "json"];
    let commands: Vec<(String, Vec<&str>)> = vec![
        ("coverage".to_owned(), [&["coverage"], &on[..]].concat()),
        (
            "targets.threads=1".to_owned(),
            [&["targets", "--threads", "1"], &on[..]].concat(),
        ),
        (
            format!("targets.threads={threads}"),
            [&["targets", "--threads", &threads_text], &on[..]].concat(),
        ),
        (
            "dossier".to_owned(),
            [&["dossier", target], &on[..]].concat(),
        ),
        (
            "whatif".to_owned(),
            [&["whatif", "--remove", target], &on[..]].concat(),
        ),
        (
            "whatif.recompute-betweenness".to_owned(),
            [
                &["whatif", "--remove", target, "--recompute-betweenness"],
                &on[..],
            ]
            .concat(),
        ),
    ];
    for (name, command) in &commands {
        println!(
            "{}",
            measured(command, runs)?.line(&format!("{prefix}{name}"))
        );
    }
    Ok(())
}

/// `target serve` in a child process, stopped when this is dropped.
struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// One `GET` on a connection of its own: the status and the size of the body.
fn get(address: SocketAddr, path: &str) -> Result<(u16, usize), String> {
    let failed = |error: std::io::Error| format!("GET {path}: {error}");
    let mut stream = TcpStream::connect_timeout(&address, REQUEST_TIMEOUT).map_err(failed)?;
    stream
        .set_read_timeout(Some(REQUEST_TIMEOUT))
        .map_err(failed)?;
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .map_err(failed)?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).map_err(failed)?;
    let head_end = answer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| format!("GET {path}: no end of headers"))?;
    let status = std::str::from_utf8(&answer[..head_end])
        .ok()
        .and_then(|head| head.split_whitespace().nth(1))
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| format!("GET {path}: no status line"))?;
    Ok((status, answer.len() - head_end - 4))
}

/// A query value, percent-encoded but for the unreserved characters.
fn encoded(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The value at `percent` of `sorted`, by the nearest rank.
fn percentile(sorted: &[f64], percent: usize) -> f64 {
    let rank = (sorted.len() * percent).div_ceil(100).max(1);
    sorted.get(rank - 1).copied().unwrap_or(f64::NAN)
}

/// `target serve` on the latest snapshot of `data`: the time to ready, the latency of the
/// requests of the two views on `target`, and the resident set.
fn serve(prefix: &str, data: &Path, target: &str, options: &Options) -> Result<(), String> {
    // A free loopback port: asked from the system, released, and given to the service.
    let address = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map_err(|error| format!("no loopback port: {error}"))?;
    let program = env::current_exe().map_err(|error| error.to_string())?;
    let started = Instant::now();
    let service = Service(
        Command::new(program)
            .args(["--serve", &text(data), &address.to_string()])
            .env_remove("TARGET_DATA_DIR")
            .env_remove("TARGET_CATALOG_URL")
            .env_remove("TARGET_CATALOG_TOKEN")
            .env_remove("TARGET_API_TOKEN")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())?,
    );
    let process = service.0.id().to_string();
    loop {
        if matches!(get(address, "/readyz"), Ok((200, _))) {
            break;
        }
        if started.elapsed() > READY_TIMEOUT {
            return Err(format!(
                "{prefix}serve was not ready after {READY_TIMEOUT:?}"
            ));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    println!(
        "{prefix}serve.ready wall_ms={:.1} rss_kb={} peak_rss_kb={}",
        milliseconds(started),
        kb(status_kb(&process, "VmRSS")),
        kb(status_kb(&process, "VmHWM")),
    );

    let target = encoded(target);
    let paths = [
        (
            "targets.limit=50",
            "/api/v1/targets?limit=50".to_owned(),
            options.requests,
        ),
        (
            "dossier",
            format!("/api/v1/dossier?ref={target}"),
            options.requests,
        ),
        (
            "neighborhood.depth=2",
            format!("/api/v1/graph/neighborhood?ref={target}&depth=2"),
            options.requests,
        ),
        (
            "whatif",
            format!("/api/v1/whatif?remove={target}"),
            options.whatif_requests,
        ),
        (
            "whatif.recompute-betweenness",
            format!("/api/v1/whatif?remove={target}&recomputeBetweenness=true"),
            options.whatif_requests,
        ),
    ];
    for (name, path, requests) in &paths {
        let requests = *requests;
        let mut times = Vec::with_capacity(requests);
        let mut body_bytes = 0;
        for _ in 0..requests {
            let asked = Instant::now();
            let (status, bytes) = get(address, path)?;
            times.push(milliseconds(asked));
            if status != 200 {
                return Err(format!("GET {path} answered {status}"));
            }
            body_bytes = bytes;
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{prefix}serve.{name} requests={requests} p50_ms={:.2} p95_ms={:.2} max_ms={:.2} body_bytes={body_bytes}",
            percentile(&times, 50),
            percentile(&times, 95),
            percentile(&times, 100),
        );
    }
    println!(
        "{prefix}serve.after-requests rss_kb={} peak_rss_kb={}",
        kb(status_kb(&process, "VmRSS")),
        kb(status_kb(&process, "VmHWM")),
    );
    Ok(())
}

fn bench(options: &Options) -> Result<(), String> {
    let scratch = Scratch(env::temp_dir().join(format!("target-bench-{}", std::process::id())));
    let _ = fs::remove_dir_all(&scratch.0);
    let (catalog, later, data, dense_catalog, dense_data) = (
        scratch.0.join("generated-large"),
        scratch.0.join("generated-large-later"),
        scratch.0.join("data"),
        scratch.0.join("generated-dense"),
        scratch.0.join("dense-data"),
    );
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let spec = options.spec;

    println!(
        "# target bench: tool version {}, profile {}, seed {}, {} runs per measure (shortest time, largest peak), {} requests per request line and {} per what-if line, default threads {threads}",
        target_core::TOOL_VERSION,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        spec.seed,
        options.runs,
        options.requests,
        options.whatif_requests,
    );
    write_catalog(&catalog, &spec)?;
    // The other side of the diff: the same catalog with forty more declarations.
    write_catalog(
        &later,
        &Spec {
            relations: spec.relations + 40,
            ..spec
        },
    )?;

    let data_text = text(&data);
    child(&[
        "--measure".to_owned(),
        "ingest".to_owned(),
        "--from-file".to_owned(),
        text(&later),
        "--data-dir".to_owned(),
        data_text.clone(),
    ])?;
    let store = SnapshotStore::open(&data);
    let later_id = store
        .latest()
        .map_err(|error| error.to_string())?
        .map(|id| id.to_string())
        .ok_or_else(|| "the later catalog: nothing was ingested".to_owned())?;
    let id = ingested("", &scratch.0, &catalog, &data, options.runs)?;
    let target = heaviest_target(&store)?;
    println!("# snapshot {id}; dossier and what-if of {target}; diff with {later_id}");
    commands("", &data, &target, options.runs)?;
    let diff = [
        "diff",
        id.as_str(),
        later_id.as_str(),
        "--data-dir",
        data_text.as_str(),
        "--format",
        "json",
    ];
    println!("{}", measured(&diff, options.runs)?.line("diff"));
    print!(
        "{}",
        child(&["--phases".to_owned(), data_text, String::new()])?
    );
    serve("", &data, &target, options)?;

    // The harder catalog: the same measures but the diff, which reads no analysis.
    write_dense_catalog(
        &dense_catalog,
        &generated_dense::Spec {
            seed: spec.seed,
            ..generated_dense::Spec::sized(spec.entities)
        },
    )?;
    let id = ingested(
        "dense.",
        &scratch.0,
        &dense_catalog,
        &dense_data,
        options.runs,
    )?;
    let target = heaviest_target(&SnapshotStore::open(&dense_data))?;
    println!("# dense: snapshot {id}; dossier and what-if of {target}");
    commands("dense.", &dense_data, &target, options.runs)?;
    print!(
        "{}",
        child(&[
            "--phases".to_owned(),
            text(&dense_data),
            "dense.".to_owned()
        ])?
    );
    serve("dense.", &dense_data, &target, options)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.split_first() {
        Some((first, rest)) if first == "--measure" => return measure_command(rest),
        Some((first, [data_dir, prefix])) if first == "--phases" => {
            return measure_phases(Path::new(data_dir), prefix);
        }
        Some((first, [data_dir, address])) if first == "--serve" => {
            // The service itself, until this process is stopped.
            return measure_command(&[
                "serve".to_owned(),
                "--data-dir".to_owned(),
                data_dir.clone(),
                "--listen".to_owned(),
                address.clone(),
            ]);
        }
        _ => {}
    }
    let options = match options(&arguments) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("error: {error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match bench(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: bench failed: {error}");
            ExitCode::FAILURE
        }
    }
}
