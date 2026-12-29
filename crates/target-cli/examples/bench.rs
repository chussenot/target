//! `mise run bench`: wall time and peak memory of every command on `generated-large`.
//!
//! ```text
//! cargo run --release --locked -p target-cli --example bench [-- --entities N --relations N --seed N --runs N]
//! ```
//!
//! It generates the catalog (`crates/target-fixtures`; 10,000 entities and 40,000 declared
//! relations unless told otherwise), ingests it into a data directory of its own, and prints
//! one line per measure:
//!
//! ```text
//! <measure> wall_ms=<milliseconds> peak_rss_kb=<kibibytes> output_bytes=<bytes>
//! ```
//!
//! Lines that start with `#` describe the run. Everything else is `name key=value ...`, so
//! that the output can be committed as a baseline and compared.
//!
//! # How a measure is taken
//!
//! Each measure is one process: this program starts itself again with `--measure`, and the
//! child runs the command through `target_cli::cli::run`, which is the whole of the `target`
//! binary but its three-line `main`. The standard output of the command is kept in memory
//! and counted, as a shell would hold it in a pipe. The wall time is the time of that call;
//! the peak memory is `VmHWM` of the child, read from `/proc/self/status` when the command
//! returns (Linux only: `unavailable` elsewhere). A measure is repeated `--runs` times (3
//! unless told otherwise): the line holds the shortest time and the largest peak.
//!
//! The `analysis.*` lines split the analysis into its parts, in one more child process and
//! on one thread: they say what dominates, and are not commands.
//!
//! No benchmarking framework: the measures are whole commands that take from a tenth of a
//! second to a few seconds, where a process and a clock are enough.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use clap::Parser;
use target_cli::cli::{self, Cli};
use target_cli::store::{Selector, SnapshotStore};
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::metrics::Attributes;
use target_core::metrics::betweenness::Betweenness;
use target_core::metrics::reach::Reach;
use target_core::metrics::structure::Structure;
use target_core::projection::Projection;
use target_fixtures::generated_large::{Spec, generate};

const USAGE: &str = "usage: bench [--seed N] [--entities N] [--relations N] [--runs N]";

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
        let peak = self
            .peak_rss_kb
            .map_or_else(|| "unavailable".to_owned(), |peak| peak.to_string());
        format!(
            "{name} wall_ms={:.1} peak_rss_kb={peak} output_bytes={}",
            self.wall_ms, self.output_bytes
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

/// The peak resident set of this process, in kibibytes.
fn peak_rss_kb() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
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
    let code = cli::run(&parsed, &mut output, &mut std::io::stderr().lock());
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

/// The child of the `analysis.*` lines: the parts of the analysis of the latest snapshot,
/// one after the other on this thread.
fn measure_phases(data_dir: &Path) -> ExitCode {
    let selected = match SnapshotStore::open(data_dir).select(&Selector::parse("latest")) {
        Ok(selected) => selected,
        Err(error) => {
            eprintln!("bench: {error}");
            return ExitCode::FAILURE;
        }
    };
    let content = &selected.snapshot.content;
    let config = AnalysisConfig::default();
    let phase = |name: &str, started: Instant| {
        println!("analysis.{name} wall_ms={:.1}", milliseconds(started));
    };

    let started = Instant::now();
    let projection = match Projection::build(content, &config) {
        Ok(projection) => projection,
        Err(error) => {
            eprintln!("bench: {error}");
            return ExitCode::FAILURE;
        }
    };
    phase("projection", started);

    let started = Instant::now();
    let structure = Structure::compute(&projection);
    phase("structure", started);

    let started = Instant::now();
    let betweenness = Betweenness::compute(&projection);
    phase("betweenness", started);

    // Every blast radius and every exposure: one pair of traversals per node.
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

    let started = Instant::now();
    let analysis = Analysis::compute(content, &config);
    phase("whole", started);

    println!(
        "# analysis: {} nodes of D ({} unmasked), {} edges of D, {} edges of D-simple, {} cycles, {} islands, {} members over every blast radius and exposure",
        projection.node_count(),
        projection.unmasked_count(),
        projection.edges().len(),
        projection.pairs().len(),
        structure.cycles().len(),
        structure.islands().len(),
        members
    );
    // Kept until here so that nothing is optimised away.
    if analysis.is_err() || betweenness.population() != projection.unmasked_count() {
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
}

fn options(arguments: &[String]) -> Result<Options, String> {
    let mut spec = Spec::large();
    let mut relations = None;
    let mut runs = 3;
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
            other => return Err(format!("unknown argument {other}")),
        }
    }
    spec.relations = relations.unwrap_or(spec.entities * 4);
    Ok(Options { spec, runs })
}

/// A directory of its own for one run, removed when the run ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Generates the catalog of `spec` into `directory`.
fn write_catalog(directory: &Path, spec: &Spec) -> Result<(), String> {
    let started = Instant::now();
    let generated = generate(spec).map_err(|error| error.to_string())?;
    let yaml = generated.to_yaml();
    let wall_ms = milliseconds(started);
    fs::create_dir_all(directory)
        .and_then(|()| fs::write(directory.join("entities.yaml"), &yaml))
        .map_err(|error| format!("`{}` cannot be written: {error}", directory.display()))?;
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

fn bench(options: &Options) -> Result<(), String> {
    let scratch = Scratch(env::temp_dir().join(format!("target-bench-{}", std::process::id())));
    let _ = fs::remove_dir_all(&scratch.0);
    let (catalog, later, data) = (
        scratch.0.join("generated-large"),
        scratch.0.join("generated-large-later"),
        scratch.0.join("data"),
    );
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let (catalog_text, later_text, data_text) = (text(&catalog), text(&later), text(&data));
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let spec = options.spec;

    println!(
        "# target bench: tool version {}, profile {}, seed {}, {} runs per measure (shortest time, largest peak), default threads {threads}",
        target_core::TOOL_VERSION,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        spec.seed,
        options.runs,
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

    // Each ingest run of the measure goes to a fresh data directory, so that each one
    // stores the snapshot; the last word goes to the directory the other measures read.
    let store = SnapshotStore::open(&data);
    let id_of_latest = |what: &str| -> Result<String, String> {
        store
            .latest()
            .map_err(|error| error.to_string())?
            .map(|id| id.to_string())
            .ok_or_else(|| format!("{what}: nothing was ingested"))
    };
    child(&[
        "--measure".to_owned(),
        "ingest".to_owned(),
        "--from-file".to_owned(),
        later_text,
        "--data-dir".to_owned(),
        data_text.clone(),
    ])?;
    let later_id = id_of_latest("the later catalog")?;
    let mut ingest: Option<Measure> = None;
    for run in 0..options.runs.max(1) {
        let fresh = text(&scratch.0.join(format!("data-ingest-{run}")));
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
        println!("{}", ingest.line("ingest"));
    }
    measured(
        &[
            "ingest",
            "--from-file",
            &catalog_text,
            "--data-dir",
            &data_text,
        ],
        1,
    )?;
    let id = id_of_latest("the catalog")?;
    let target = heaviest_target(&store)?;
    println!("# snapshot {id}; dossier and what-if of {target}; diff with {later_id}");

    let threads_text = threads.to_string();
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
            [&["dossier", target.as_str()], &on[..]].concat(),
        ),
        (
            "whatif".to_owned(),
            [&["whatif", "--remove", target.as_str()], &on[..]].concat(),
        ),
        (
            "whatif.recompute-betweenness".to_owned(),
            [
                &[
                    "whatif",
                    "--remove",
                    target.as_str(),
                    "--recompute-betweenness",
                ],
                &on[..],
            ]
            .concat(),
        ),
        (
            "diff".to_owned(),
            [&["diff", id.as_str(), later_id.as_str()], &on[..]].concat(),
        ),
    ];
    for (name, command) in &commands {
        println!("{}", measured(command, options.runs)?.line(name));
    }

    print!("{}", child(&["--phases".to_owned(), data_text])?);
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.split_first() {
        Some((first, rest)) if first == "--measure" => return measure_command(rest),
        Some((first, [data_dir])) if first == "--phases" => {
            return measure_phases(Path::new(data_dir));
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
