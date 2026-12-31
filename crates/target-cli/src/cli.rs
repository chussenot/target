//! The command line of `target`: the arguments, the environment they fall back on, what is
//! printed and the exit status. The work is in the other modules of this crate.
//!
//! Exit status of every command:
//!
//! | Status | Means |
//! |---|---|
//! | 0 | the command did what it was asked |
//! | 1 | it failed; one line on standard error says why, and nothing was stored |
//! | 2 | the command line could not be read |
//!
//! The environment is read here and nowhere else: `TARGET_DATA_DIR`, `TARGET_CATALOG_URL`,
//! `TARGET_APP_BASE_URL` for the entity page link of a dossier, for an ingest from a
//! catalog only, `TARGET_CATALOG_TOKEN`, for `proposal export` and `serve`,
//! `TARGET_ALLOWED_ENVIRONMENTS`, for `proposal status` and `serve`, `TARGET_PROPOSALS_DIR` and,
//! for `serve` only, `TARGET_API_TOKEN`. A token has no flag.

use std::env;
use std::ffi::OsStr;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::catalog::{CATALOG_TOKEN_ENV, FetchOptions};
use crate::ingest::{IngestRequest, Source, ingest};
use target_core::analysis::Analysis;
use target_core::config::{
    AnalysisConfig, DEFAULT_FLOOR, DEFAULT_TOP_PERCENT, MAX_TOP_PERCENT, Thresholds,
};
use target_core::coverage::{self, DEFAULT_LIST_LIMIT};
use target_core::diff;
use target_core::dossier::{self, DossierOptions};
use target_core::dto::targets::{Dimension, LabelId, PlatformFilter, TargetsQuery};
use target_core::targets;
use target_core::whatif::{self, WhatIfRequest};
use target_litmus::ExportConfiguration;

use crate::draft::{self, ProposalDraftArgs};
use crate::proposal::attach::{self, ResultArgs, ResultCommand};
use crate::proposal::status::{self, ProposalStatusArgs, resolve_proposals_dir};
use crate::proposal::{self, export};
use crate::render::to_text;
use crate::serve::auth::{API_TOKEN_ENV, ApiToken};
use crate::serve::logging::LogLevel;
use crate::serve::refresh::{DEFAULT_COLLAPSE_PERCENT, DEFAULT_REFRESH_INTERVAL, RefreshConfig};
use crate::serve::state::{DEFAULT_WHATIF_CONCURRENCY, Limits};
use crate::serve::{self, DEFAULT_LISTEN, ServeConfig};
use crate::store::{
    DATA_DIR_ENV, DEFAULT_RETENTION, LATEST, Selector, SnapshotStore, SystemClock, resolve_data_dir,
};

/// The environment variable that names the catalog when `--catalog-url` is not given.
pub const CATALOG_URL_ENV: &str = "TARGET_CATALOG_URL";

/// The environment variable that names the Backstage app when `--app-base-url` is not
/// given: the base of the entity page link of a dossier.
pub const APP_BASE_URL_ENV: &str = "TARGET_APP_BASE_URL";

/// The environment variable that lists the environments whoever exports allows, separated by
/// commas, when `--allow-environment` is not given.
pub const ALLOWED_ENVIRONMENTS_ENV: &str = "TARGET_ALLOWED_ENVIRONMENTS";

/// The environment variable that names the proposals directory when none is given.
pub const PROPOSALS_DIR_ENV: &str = "TARGET_PROPOSALS_DIR";

/// The exit status of a command that failed.
pub const EXIT_FAILURE: u8 = 1;
/// The exit status of a command line that could not be read. clap uses the same.
pub const EXIT_USAGE: u8 = 2;

pub(crate) const EXIT_STATUS_HELP: &str = "\
Exit status:
  0  the command did what it was asked
  1  it failed: one line on standard error says why, and nothing was stored
  2  the command line could not be read";

/// Backstage topology and structural resilience intelligence. Read-only: TARGET reads a
/// catalog and writes only its own snapshot files.
#[derive(Debug, Parser)]
#[command(
    name = "target",
    version = target_core::TOOL_VERSION,
    subcommand_required = true,
    arg_required_else_help = true,
    after_help = EXIT_STATUS_HELP
)]
pub struct Cli {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
}

/// The commands of `target`.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Read a catalog, or files, and store one snapshot of it.
    ///
    /// From a catalog (`--catalog-url`, or the environment variable TARGET_CATALOG_URL),
    /// the token is read from the environment variable TARGET_CATALOG_TOKEN and from
    /// nowhere else; it needs the `catalog.entity.read` permission only. From files
    /// (`--from-file`), no network and no token are used.
    ///
    /// Standard output starts with the line `snapshot <id>`. An unchanged catalog gives
    /// the same id again and leaves the stored file untouched.
    #[command(after_help = EXIT_STATUS_HELP)]
    Ingest(IngestArgs),

    /// Report how completely a snapshot declares its entities and their dependencies.
    ///
    /// The report states the snapshot, the tool version and the excluded component types,
    /// then counts and lists: entities by kind and type, components with declared
    /// dependency edges, entities with none, APIs by provider, consumer and definition,
    /// declared relation types, findings, entities without owner or system, what the type
    /// filter excludes, and every measure by owner and by system. It holds no assessment:
    /// whether the catalog supports the analysis is for the operator to say.
    ///
    /// The JSON format holds everything. The table and Markdown formats are rendered from
    /// it, with the same counts, and show the first items of each list.
    #[command(after_help = EXIT_STATUS_HELP)]
    Coverage(CoverageArgs),

    /// List the targets of a snapshot: every Component, API and Resource of the declared
    /// dependency graph, each dimension on its own, with its labels and their evidence.
    ///
    /// The output states the snapshot, the tool version, the excluded component types, the
    /// thresholds, the platform entities, the order and the filters. Each row holds the
    /// blast radius (an upper bound over declared dependencies), the exposure, the fan-in
    /// and fan-out, the depth, the betweenness and the declared systems and owners among
    /// the dependents. There is no combined score: sort by any dimension with `--sort`.
    /// The dependency edges that carry a label are listed apart, and so is the number of
    /// targets that carry each label.
    ///
    /// A filter selects rows and changes no value: every value, rank and population is
    /// computed on the whole snapshot. The JSON format holds everything. The table and
    /// Markdown formats are rendered from it and show the first rows.
    #[command(after_help = EXIT_STATUS_HELP)]
    Targets(TargetsArgs),

    /// Say what the declared dependency graph loses without some nodes and edges.
    ///
    /// The removal is made on a copy in memory: the snapshot is read and never changed, and
    /// nothing is stored. Remove nodes with `--remove <REF>...` and single dependency edges
    /// with `--remove-edge <SOURCE>,<CLASS>,<TARGET>`; at most 50 together.
    ///
    /// The output lists the nodes that lose a declared dependency, directly (they require a
    /// removed node, or are the source of a removed edge) and transitively (they reach one
    /// of those), with counts by declared system, domain and owner: an upper bound over
    /// declared dependencies, since every declared dependency is read as required. Then the
    /// change in the islands and in the cycles of the declared graph, the blast radius
    /// counts that change and the labels gained and lost. Betweenness is recomputed only
    /// with `--recompute-betweenness`.
    ///
    /// A ref or an edge that the snapshot does not hold fails as not found; one outside the
    /// dependency projection (a Group, a containment edge) fails as invalid. Either way
    /// nothing is printed on standard output.
    #[command(after_help = EXIT_STATUS_HELP)]
    Whatif(WhatifArgs),

    /// Write the dossier of one target: why it stands out, what its loss could affect, which
    /// surfaces to probe, what to ask and what the catalog cannot tell.
    ///
    /// The target is one Component, API or Resource, named by its ref
    /// (`resource:default/db`). The dossier has ten sections, always in this order: target,
    /// snapshot, analysis configuration, why, impact, exposure, surfaces to probe,
    /// investigation questions, unknowns and confidence. The impact is an upper bound over
    /// declared dependencies: every declared dependency is read as required, and what
    /// nobody declared is in no count. Every count stands beside the ids it counts.
    ///
    /// The snapshot is read and never changed, and nothing is stored. The same snapshot,
    /// ref and configuration give the same bytes. A ref the snapshot does not hold fails
    /// as not found; a Group, a System or a component of an excluded type fails as invalid.
    /// Either way nothing is printed on standard output.
    #[command(after_help = EXIT_STATUS_HELP)]
    Dossier(DossierArgs),

    /// Compare two snapshots: the records one holds and the other does not.
    ///
    /// Set arithmetic on ids. A node, an edge or an API definition record present only in
    /// `<SNAPSHOT_A>` is removed, one present only in `<SNAPSHOT_B>` is added, and one
    /// present in both with a different record is changed, with the names of the fields
    /// that differ. Findings are added or removed. Every list is sorted by id. The same
    /// snapshot given twice gives empty lists.
    ///
    /// Both snapshots are read and neither is changed; nothing is stored. The diff compares
    /// what the two snapshots hold: it computes no analysis of either.
    #[command(after_help = EXIT_STATUS_HELP)]
    Diff(DiffArgs),

    /// Work on an experiment proposal: a file that says how to test one target.
    ///
    /// TARGET reads a proposal and never runs one: applying and starting an experiment is
    /// someone else's, with other tools.
    #[command(after_help = EXIT_STATUS_HELP)]
    Proposal(ProposalArgs),

    /// Work on the result of an experiment somebody else ran.
    ///
    /// TARGET runs nothing and talks to no cluster: it reads what was exported from one. A
    /// result changes no label, no rank and no dossier.
    #[command(after_help = EXIT_STATUS_HELP)]
    Result(ResultArgs),

    /// Serve the read-only HTTP API from the data directory.
    ///
    /// The service answers GET only and writes nothing but its log: one JSON object per
    /// record on standard error. `/healthz` and `/readyz` need no token; every path under
    /// `/api/` needs the token of the environment variable TARGET_API_TOKEN, sent as
    /// `Authorization: Bearer <token>`. The token has no flag. Without a token the service
    /// listens on a loopback address only and refuses to start on any other.
    ///
    /// The latest stored snapshot is analysed once at start, off the request path;
    /// `/readyz` answers 503 until a snapshot is served.
    ///
    /// The routes, their parameters and their responses are described by the OpenAPI
    /// document the service answers at `/api/v1/openapi.json`.
    ///
    /// With a catalog (`--catalog-url`, or the environment variable TARGET_CATALOG_URL) the
    /// service reads it again on an interval, one refresh at a time, with the token of the
    /// environment variable TARGET_CATALOG_TOKEN. A refresh that fails, that reads zero
    /// entities, or that reads fewer entities than the collapse threshold allows changes
    /// nothing: the previous snapshot stays served and the log says why. Without a catalog
    /// the service serves the data directory as it is.
    ///
    /// A request may name `snapshot=<id>`: the service holds the snapshot it serves and the
    /// one it served before the last refresh, and answers 404 for any other id.
    ///
    /// The service stops on SIGTERM or SIGINT, once the requests in flight are answered.
    #[command(after_help = EXIT_STATUS_HELP)]
    Serve(ServeArgs),

    /// Print the completion script of this command line for a shell.
    ///
    /// The script completes every command, every option and the values of the options
    /// that take one of a fixed list. It is generated from the definition of the command
    /// line itself, so it always matches this version of the tool. Nothing is read: no
    /// snapshot, no data directory, no token.
    #[command(after_help = COMPLETIONS_HELP)]
    Completions(CompletionsArgs),
}

/// The arguments of `target proposal`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ProposalArgs {
    /// What to do with the proposal.
    #[command(subcommand)]
    pub command: ProposalCommand,
}

/// The commands of `target proposal`.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum ProposalCommand {
    /// Say whether a proposal file is valid, and whether it is complete.
    ///
    /// A valid proposal is printed with its id, its digest and `complete` or `incomplete`, with
    /// what is left for a person. An incomplete proposal is valid: the exit status is 0. A file
    /// that is unreadable or invalid gives its reasons, at most 100, on standard output, and the
    /// status 1.
    ///
    /// The file alone is read: no snapshot, no data directory, no token, no clock. Nothing is
    /// written, and the same file gives the same bytes. TARGET records no approval: the
    /// document only declares that one is asked for.
    #[command(after_help = EXIT_STATUS_HELP)]
    Validate(ProposalValidateArgs),

    /// Write the package of a complete proposal: files that somebody else applies and starts.
    ///
    /// The package is a directory of four files: a README, `package.json` and, under
    /// `manifests/`, two Kubernetes manifests for the operator of Litmus 3.33.0. The experiment
    /// in it is stopped. TARGET applies and starts nothing and talks to no cluster.
    ///
    /// The export refuses a proposal that is invalid or incomplete, a fault or a parameter it
    /// does not take, an environment that is not allowed here, and another version of Litmus.
    /// The error then starts with a stable reason id, and no file and no directory is written.
    /// A package is written whole or not at all.
    ///
    /// The file alone is read: no snapshot, no data directory, no token, no clock. The same
    /// file and version of the tool give the same bytes.
    #[command(after_help = EXIT_STATUS_HELP)]
    Export(ProposalExportArgs),

    /// Draft the experiment proposal of one labelled target, or say why there is none.
    ///
    /// The draft is a valid and incomplete proposal, printed and stored nowhere: redirect it to
    /// a file, then complete it. It is made from the dossier of the target and the Kubernetes
    /// annotations the snapshot keeps, and it writes what is not declared as `inferred` or
    /// `missing`, never as a value.
    ///
    /// Not every label gives a draft. A refusal says why, with a stable reason id: it is an
    /// answer, printed on standard output with the status 0. A ref or an edge the snapshot does
    /// not hold fails as not found.
    #[command(after_help = EXIT_STATUS_HELP)]
    Draft(ProposalDraftArgs),

    /// Say, of each stored proposal, whether it is complete, whether its origin still holds,
    /// and what its results are.
    ///
    /// Three separate facts, computed each time and stored nowhere. Completeness is read from
    /// the file. The origin compares the label the proposal comes from with the one the snapshot
    /// gives under the analysis configuration asked: `current`, `changed`, `gone`, or `unknown`
    /// when nothing was ingested. The results are the files `target result attach` wrote, each
    /// for this version of the proposal or for another. A result changes no label.
    ///
    /// The directory is read and never written. The files are the `.yaml` and `.json` ones
    /// directly in it; one that cannot be read is listed with its reason, and the status is
    /// still 0. The same directory, snapshot and configuration give the same bytes.
    #[command(after_help = EXIT_STATUS_HELP)]
    Status(ProposalStatusArgs),
}

/// The arguments of `target proposal validate`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ProposalValidateArgs {
    /// The proposal: read as JSON when its extension is `.json`, as YAML otherwise. At most
    /// 262,144 bytes
    #[arg(value_name = "FILE")]
    pub file: PathBuf,

    /// The output format
    #[arg(long, value_enum, value_name = "FORMAT", default_value_t = TextFormat::Text)]
    pub format: TextFormat,
}

/// The arguments of `target proposal export`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ProposalExportArgs {
    /// The proposal: read as JSON when its extension is `.json`, as YAML otherwise. At most
    /// 262,144 bytes
    #[arg(value_name = "FILE")]
    pub file: PathBuf,

    /// The platform the package is for
    #[arg(long, value_enum, value_name = "PLATFORM")]
    pub to: Platform,

    /// The directory of the package. It must not exist, or be empty; the directory that holds
    /// it must exist
    #[arg(short, long, value_name = "DIR")]
    pub output: PathBuf,

    /// An environment you allow a package for, compared with the one of the proposal as text,
    /// exactly; repeat the flag for several [default: the environment variable
    /// TARGET_ALLOWED_ENVIRONMENTS, names separated by commas, else none]
    #[arg(long, value_name = "NAME")]
    pub allow_environment: Vec<String>,
}

impl ProposalExportArgs {
    /// The environments whoever exports allows: the flag, else `environment`, the value of the
    /// environment variable `TARGET_ALLOWED_ENVIRONMENTS`, else none. No space is taken off a
    /// name, and an empty name allows nothing.
    #[must_use]
    pub fn configuration(&self, environment: Option<&str>) -> ExportConfiguration {
        allowed_environments(&self.allow_environment, environment)
    }
}

/// The environments whoever exports allows, by a command or by the service: those given, else
/// `environment`, names separated by commas, else none.
fn allowed_environments(given: &[String], environment: Option<&str>) -> ExportConfiguration {
    let names: Vec<&str> = if given.is_empty() {
        environment.unwrap_or_default().split(',').collect()
    } else {
        given.iter().map(String::as_str).collect()
    };
    ExportConfiguration {
        allowed_environments: names
            .into_iter()
            .filter(|name| !name.is_empty())
            .map(ToOwned::to_owned)
            .collect(),
    }
}

/// The platforms a package can be for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Platform {
    /// Litmus 3.33.0, in operator mode.
    Litmus,
}

/// The output formats of a command whose report is a few lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum TextFormat {
    /// Text, for a terminal.
    #[default]
    Text,
    /// JSON.
    Json,
}

/// How to install the script, shown under `target completions --help`.
const COMPLETIONS_HELP: &str = "Install:
  bash  target completions bash > ~/.local/share/bash-completion/completions/target
  zsh   target completions zsh > \"${fpath[1]}/_target\"   (then start a new shell)
  fish  target completions fish > ~/.config/fish/completions/target.fish

Or load it for the current shell only:
  bash  source <(target completions bash)
  zsh   source <(target completions zsh)
  fish  target completions fish | source";

/// The values of the argument of `target completions`, for fish: see `run_completions`.
const FISH_SHELL_ARGUMENT: &str = "complete -c target -n \"__fish_target_using_subcommand completions\" -f -a \"bash zsh fish\"\n";

/// The arguments of `target completions`.
#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// The shell the script is for
    #[arg(value_enum)]
    pub shell: CompletionShell,
}

/// The shells `target completions` writes a script for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CompletionShell {
    /// GNU Bash, with the bash-completion package
    Bash,
    /// Zsh
    Zsh,
    /// fish
    Fish,
}

/// `--data-dir`, common to every command.
#[derive(Debug, Clone, Default, PartialEq, Eq, Args)]
pub struct DataDirArg {
    /// The directory that holds the snapshots. Created by `ingest` when missing
    /// [default: the environment variable TARGET_DATA_DIR, else `data`]
    #[arg(long, value_name = "DIR")]
    pub data_dir: Option<PathBuf>,
}

impl DataDirArg {
    /// The data directory: the flag, else the environment variable `TARGET_DATA_DIR`, else
    /// `data` under the working directory.
    #[must_use]
    pub fn resolve(&self) -> PathBuf {
        resolve_data_dir(
            self.data_dir.as_deref(),
            env::var_os(DATA_DIR_ENV).as_deref(),
        )
    }
}

/// `--snapshot`, common to every command that reads a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct SnapshotArg {
    /// The snapshot to read: a full id, `latest`, or the path of a snapshot file
    #[arg(long, value_name = "ID|latest|PATH", default_value = LATEST)]
    pub snapshot: String,
}

impl SnapshotArg {
    /// What the value selects.
    #[must_use]
    pub fn selector(&self) -> Selector {
        Selector::parse(&self.snapshot)
    }
}

/// The output formats of the commands that report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Aligned text, for a terminal.
    #[default]
    Table,
    /// JSON, the same document the HTTP API serves.
    Json,
    /// Markdown.
    Md,
}

/// `--format`, common to every command that reports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Args)]
pub struct FormatArg {
    /// The output format
    #[arg(long, value_enum, value_name = "FORMAT", default_value_t = Format::Table)]
    pub format: Format,
}

/// The analysis configuration, common to every command that analyses a snapshot. It is
/// printed in every output.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct AnalysisArgs {
    /// A component type to exclude, matched exactly; repeat the flag or separate the types
    /// with commas. Giving the flag replaces the default list, and an empty value excludes
    /// nothing
    #[arg(
        long,
        value_name = "TYPE",
        value_delimiter = ',',
        default_value = "library"
    )]
    pub exclude_type: Vec<String>,
}

impl AnalysisArgs {
    /// The configuration the arguments give.
    #[must_use]
    pub fn config(&self) -> AnalysisConfig {
        AnalysisConfig::excluding(
            self.exclude_type
                .iter()
                .filter(|excluded| !excluded.is_empty())
                .cloned(),
        )
    }
}

/// The arguments of `target coverage`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct CoverageArgs {
    #[command(flatten)]
    pub snapshot: SnapshotArg,

    #[command(flatten)]
    pub data_dir: DataDirArg,

    #[command(flatten)]
    pub format: FormatArg,

    #[command(flatten)]
    pub analysis: AnalysisArgs,

    #[command(flatten)]
    pub labels: LabelArgs,

    /// How many items of each list the table and Markdown formats show; 0 shows them all.
    /// Counts are never cut, and the JSON format always holds every item
    #[arg(long, value_name = "N", default_value_t = DEFAULT_LIST_LIMIT)]
    pub list_limit: usize,
}

impl CoverageArgs {
    /// The analysis configuration the arguments give. Coverage reads no label: the
    /// thresholds and the platform entities are stated in its envelope, which is the same
    /// in every report of one snapshot under one configuration.
    #[must_use]
    pub fn config(&self) -> AnalysisConfig {
        self.analysis
            .config()
            .with_thresholds(self.labels.thresholds())
            .with_platform_entities(
                self.labels
                    .platform_entity
                    .iter()
                    .filter(|entity| !entity.is_empty()),
            )
    }
}

/// The thresholds of the labels and the platform entities, common to every command that
/// reads the labels. They are printed in every output.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct LabelArgs {
    /// `p`: a rank-based label needs a rank in the top `p` percent of its population, and
    /// at least rank 1 is always inside
    #[arg(
        long,
        value_name = "PERCENT",
        default_value_t = DEFAULT_TOP_PERCENT,
        value_parser = clap::value_parser!(u32).range(0..=i64::from(MAX_TOP_PERCENT))
    )]
    pub top_percent: u32,

    /// The least direct fan-in of the label fan-in-hub
    #[arg(long, value_name = "N", default_value_t = DEFAULT_FLOOR)]
    pub fan_in_floor: u64,

    /// The least direct fan-out of the label fan-out-hub
    #[arg(long, value_name = "N", default_value_t = DEFAULT_FLOOR)]
    pub fan_out_floor: u64,

    /// The least betweenness, before normalization, of the label transit-point
    #[arg(long, value_name = "N", default_value_t = DEFAULT_FLOOR)]
    pub transit_floor: u64,

    /// The least blast radius, an upper bound over declared dependencies, of a Potential
    /// SPOF
    #[arg(long, value_name = "N", default_value_t = DEFAULT_FLOOR)]
    pub potential_spof_floor: u64,

    /// `s`: the least number of nodes the label cluster-coupling needs separated from the
    /// largest piece of an island
    #[arg(long, value_name = "N", default_value_t = DEFAULT_FLOOR)]
    pub separated_floor: u64,

    /// An entity to mark as a platform entity, as a full entity ref such as
    /// `resource:default/db`; repeat the flag or separate the refs with commas. A marked
    /// entity is shown with a badge; the mark changes no value, no rank, no label and no
    /// order
    #[arg(long, value_name = "REF", value_delimiter = ',')]
    pub platform_entity: Vec<String>,
}

impl LabelArgs {
    /// The thresholds the arguments give.
    #[must_use]
    pub const fn thresholds(&self) -> Thresholds {
        Thresholds {
            top_percent: self.top_percent,
            fan_in_floor: self.fan_in_floor,
            fan_out_floor: self.fan_out_floor,
            transit_floor: self.transit_floor,
            potential_spof_floor: self.potential_spof_floor,
            separated_floor: self.separated_floor,
        }
    }
}

/// `--threads`, common to every command that computes an analysis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Args)]
pub struct ThreadsArg {
    /// The number of worker threads of the analysis. The output is the same, byte for
    /// byte, whatever the number [default: the parallelism available to the process]
    #[arg(long, value_name = "N")]
    pub threads: Option<NonZeroUsize>,
}

impl ThreadsArg {
    /// The number of worker threads: the flag, else what the system says is available,
    /// else one.
    #[must_use]
    pub fn resolve(&self) -> usize {
        self.threads
            .or_else(|| thread::available_parallelism().ok())
            .map_or(1, NonZeroUsize::get)
    }
}

/// Which targets the platform marking selects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum PlatformRows {
    /// Every target, marked or not.
    #[default]
    All,
    /// The marked targets only.
    Only,
    /// Every target but the marked ones; the output says how many were filtered out.
    Hide,
}

fn parse_dimension(value: &str) -> Result<Dimension, String> {
    Dimension::parse(value).ok_or_else(|| {
        let known: Vec<&str> = Dimension::ALL.iter().map(|known| known.id()).collect();
        format!("not a dimension; one of: {}", known.join(", "))
    })
}

pub(crate) fn parse_label(value: &str) -> Result<LabelId, String> {
    LabelId::parse(value).ok_or_else(|| {
        let known: Vec<&str> = LabelId::ALL.iter().map(|known| known.id()).collect();
        format!("not a label; one of: {}", known.join(", "))
    })
}

/// The arguments of `target targets`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct TargetsArgs {
    #[command(flatten)]
    pub snapshot: SnapshotArg,

    #[command(flatten)]
    pub data_dir: DataDirArg,

    #[command(flatten)]
    pub format: FormatArg,

    #[command(flatten)]
    pub analysis: AnalysisArgs,

    #[command(flatten)]
    pub labels: LabelArgs,

    /// The dimension to sort by, the greatest value first; ties are in the order of the
    /// entity refs. One of: blast-radius, exposure, fan-in, fan-out, depth-above,
    /// depth-below, betweenness, dependent-systems, dependent-owners
    #[arg(long, value_name = "DIMENSION", default_value = "blast-radius", value_parser = parse_dimension)]
    pub sort: Dimension,

    /// Sort with the smallest value first
    #[arg(long)]
    pub ascending: bool,

    /// Keep the targets of this kind: component, api or resource; repeat the flag or
    /// separate the kinds with commas
    #[arg(long, value_name = "KIND", value_delimiter = ',')]
    pub kind: Vec<String>,

    /// Keep the targets that declare this system, as a full entity ref such as
    /// `system:default/orders`; repeatable
    #[arg(long, value_name = "REF", value_delimiter = ',')]
    pub system: Vec<String>,

    /// Keep the targets whose system declares this domain, as a full entity ref; repeatable
    #[arg(long, value_name = "REF", value_delimiter = ',')]
    pub domain: Vec<String>,

    /// Keep the targets that declare this owner, as a full entity ref such as
    /// `group:default/team-orders`; repeatable
    #[arg(long, value_name = "REF", value_delimiter = ',')]
    pub owner: Vec<String>,

    /// Keep the targets, and the dependency edges, that carry this label, by identifier:
    /// potential-spof, transit-point, fan-in-hub, fan-out-hub, cycle-member,
    /// cluster-coupling, shared-resource or shared-api; repeatable
    #[arg(long, value_name = "LABEL", value_delimiter = ',', value_parser = parse_label)]
    pub label: Vec<LabelId>,

    /// Which targets the platform marking selects
    #[arg(long, value_enum, value_name = "ROWS", default_value_t = PlatformRows::All)]
    pub platform: PlatformRows,

    /// How many rows of each table, members of each group and ids of each evidence line the
    /// table and Markdown formats show; 0 shows all the JSON format holds. Counts are never
    /// cut. The JSON format holds every row and every member of a group; an evidence holds
    /// exact totals and a sample of ids
    #[arg(long, value_name = "N", default_value_t = targets::DEFAULT_LIST_LIMIT)]
    pub list_limit: usize,

    #[command(flatten)]
    pub threads: ThreadsArg,
}

impl TargetsArgs {
    /// The analysis configuration the arguments give.
    #[must_use]
    pub fn config(&self) -> AnalysisConfig {
        self.analysis
            .config()
            .with_thresholds(self.labels.thresholds())
            .with_platform_entities(
                self.labels
                    .platform_entity
                    .iter()
                    .filter(|entity| !entity.is_empty()),
            )
    }

    /// The order and the filters the arguments give.
    #[must_use]
    pub fn query(&self) -> TargetsQuery {
        TargetsQuery {
            sort: self.sort,
            descending: !self.ascending,
            kinds: self.kind.clone(),
            systems: self.system.clone(),
            domains: self.domain.clone(),
            owners: self.owner.clone(),
            labels: self.label.clone(),
            platform: match self.platform {
                PlatformRows::All => PlatformFilter::All,
                PlatformRows::Only => PlatformFilter::Only,
                PlatformRows::Hide => PlatformFilter::Hide,
            },
            // The text filter is asked of the service only.
            q: None,
        }
    }
}

/// What `target whatif` removes. At least one is required.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
#[group(required = true, multiple = true)]
pub struct RemovalArgs {
    /// A node to remove, as a full entity ref such as `resource:default/db`; give several
    /// refs or repeat the flag
    #[arg(long, value_name = "REF", num_args = 1..)]
    pub remove: Vec<String>,

    /// One dependency edge to remove, as `<SOURCE>,<CLASS>,<TARGET>` with two full entity
    /// refs and a class: technical, infrastructure, api-consumption or api-provision. The
    /// edges of other classes between the same two nodes stay; repeatable
    #[arg(long, value_name = "SOURCE,CLASS,TARGET", value_parser = parse_edge)]
    pub remove_edge: Vec<String>,
}

/// An edge id, `source class target`, from `<source>,<class>,<target>`.
fn parse_edge(value: &str) -> Result<String, String> {
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    match parts.as_slice() {
        [source, class, target]
            if !source.is_empty() && !class.is_empty() && !target.is_empty() =>
        {
            Ok(format!("{source} {class} {target}").to_lowercase())
        }
        _ => Err("not an edge; write <SOURCE>,<CLASS>,<TARGET>, for example \
                  component:default/a,technical,component:default/b"
            .to_owned()),
    }
}

/// The arguments of `target whatif`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct WhatifArgs {
    #[command(flatten)]
    pub removal: RemovalArgs,

    /// Recompute node and edge betweenness on the reduced graph, and list every value that
    /// changes. Without it the result holds no betweenness value and says so
    #[arg(long)]
    pub recompute_betweenness: bool,

    #[command(flatten)]
    pub snapshot: SnapshotArg,

    #[command(flatten)]
    pub data_dir: DataDirArg,

    #[command(flatten)]
    pub format: FormatArg,

    #[command(flatten)]
    pub analysis: AnalysisArgs,

    #[command(flatten)]
    pub labels: LabelArgs,

    /// How many rows of each table and items of each list the table and Markdown formats
    /// show; 0 shows them all. Counts are never cut, and the JSON format always holds
    /// everything
    #[arg(long, value_name = "N", default_value_t = whatif::DEFAULT_LIST_LIMIT)]
    pub list_limit: usize,

    #[command(flatten)]
    pub threads: ThreadsArg,
}

impl WhatifArgs {
    /// The analysis configuration the arguments give.
    #[must_use]
    pub fn config(&self) -> AnalysisConfig {
        self.analysis
            .config()
            .with_thresholds(self.labels.thresholds())
            .with_platform_entities(
                self.labels
                    .platform_entity
                    .iter()
                    .filter(|entity| !entity.is_empty()),
            )
    }

    /// The removal the arguments ask.
    #[must_use]
    pub fn request(&self) -> WhatIfRequest {
        WhatIfRequest {
            remove: self.removal.remove.clone(),
            remove_edges: self.removal.remove_edge.clone(),
            recompute_betweenness: self.recompute_betweenness,
        }
    }
}

/// The arguments of `target dossier`.
#[derive(Debug, Clone, PartialEq, Args)]
pub struct DossierArgs {
    /// The target: the ref of a Component, an API or a Resource, such as
    /// `resource:default/db`. Read in any case; the namespace `default` may be left out
    #[arg(value_name = "ENTITY_REF")]
    pub entity_ref: String,

    #[command(flatten)]
    pub snapshot: SnapshotArg,

    #[command(flatten)]
    pub data_dir: DataDirArg,

    #[command(flatten)]
    pub format: FormatArg,

    #[command(flatten)]
    pub analysis: AnalysisArgs,

    #[command(flatten)]
    pub labels: LabelArgs,

    /// The base URL of the Backstage app: the dossier then links to the entity page of the
    /// target [default: the environment variable TARGET_APP_BASE_URL, else no link]
    #[arg(long, value_name = "URL")]
    pub app_base_url: Option<String>,

    /// The most dependency edges the surfaces list, by edge betweenness and then edge id
    #[arg(long, value_name = "N", default_value_t = dossier::DEFAULT_EDGE_LIMIT)]
    pub edge_limit: usize,

    /// The least share of the direct neighbours of the target that must declare a
    /// dependency edge themselves for that confidence check to pass, between 0 and 1
    #[arg(long, value_name = "SHARE", default_value_t = dossier::DEFAULT_NEIGHBOR_SHARE,
          value_parser = parse_share)]
    pub neighbor_share: f64,

    /// How many ids of each list and rows of each table the table and Markdown formats
    /// show; 0 shows them all. Counts are never cut, and the JSON format always holds
    /// everything
    #[arg(long, value_name = "N", default_value_t = dossier::DEFAULT_LIST_LIMIT)]
    pub list_limit: usize,

    #[command(flatten)]
    pub threads: ThreadsArg,
}

/// A share between 0 and 1.
fn parse_share(value: &str) -> Result<f64, String> {
    match value.parse::<f64>() {
        Ok(share) if (0.0..=1.0).contains(&share) => Ok(share),
        _ => Err("not a share; write a number between 0 and 1, for example 0.5".to_owned()),
    }
}

impl DossierArgs {
    /// The analysis configuration the arguments give.
    #[must_use]
    pub fn config(&self) -> AnalysisConfig {
        self.analysis
            .config()
            .with_thresholds(self.labels.thresholds())
            .with_platform_entities(
                self.labels
                    .platform_entity
                    .iter()
                    .filter(|entity| !entity.is_empty()),
            )
    }

    /// What the dossier is told beside the analysis: the flag for the base URL, else the
    /// environment variable `TARGET_APP_BASE_URL`, else none.
    #[must_use]
    pub fn options(&self) -> DossierOptions {
        let from_environment = || env::var(APP_BASE_URL_ENV).ok();
        DossierOptions {
            app_base_url: self
                .app_base_url
                .clone()
                .or_else(from_environment)
                .filter(|url| !url.trim().is_empty()),
            edge_limit: self.edge_limit,
            neighbor_share_threshold: self.neighbor_share,
        }
    }
}

/// The arguments of `target diff`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct DiffArgs {
    /// Snapshot A, the one compared from: a full id, `latest`, or the path of a snapshot
    /// file
    #[arg(value_name = "SNAPSHOT_A")]
    pub from: String,

    /// Snapshot B, the one compared to: a full id, `latest`, or the path of a snapshot file
    #[arg(value_name = "SNAPSHOT_B")]
    pub to: String,

    #[command(flatten)]
    pub data_dir: DataDirArg,

    #[command(flatten)]
    pub format: FormatArg,

    /// How many items of each list the table and Markdown formats show; 0 shows them all.
    /// Counts are never cut, and the JSON format always holds every item
    #[arg(long, value_name = "N", default_value_t = diff::DEFAULT_LIST_LIMIT)]
    pub list_limit: usize,
}

/// The arguments of `target ingest`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct IngestArgs {
    /// The URL of the Backstage backend to read, for example https://backstage.example.com
    /// [default: the environment variable TARGET_CATALOG_URL]
    #[arg(long, value_name = "URL", conflicts_with = "from_file")]
    pub catalog_url: Option<String>,

    /// Read files instead of a catalog: an entity YAML file (one entity per document, as
    /// the catalog API returns it), a directory of `.yaml` files such as a fixture
    /// directory, or a canonical graph file (JSON with `nodes` and `edges`)
    #[arg(long, value_name = "PATH")]
    pub from_file: Option<PathBuf>,

    #[command(flatten)]
    pub data_dir: DataDirArg,

    /// How many snapshots to keep, by last-seen time; the latest and the one a running
    /// service serves are always kept
    #[arg(long, value_name = "N", default_value_t = DEFAULT_RETENTION)]
    pub retention: usize,

    /// Print the numbers of the catalog fetch on standard error
    #[arg(long, short)]
    pub verbose: bool,

    /// Print each step and each request to the catalog on standard error as it happens: the
    /// URL, the status, the size of a page, every wait. Never an entity, a body or the token
    #[arg(long)]
    pub debug: bool,

    /// For tests only: the delay before the first repeat of a failed request, in
    /// milliseconds. Each later repeat doubles it. A `Retry-After` is honoured whatever
    /// this says.
    #[arg(long, value_name = "MS", hide = true)]
    pub retry_backoff_ms: Option<u64>,
}

/// A number of computations at once: 1 to 64.
fn parse_concurrency(value: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(bound) if (1..=64).contains(&bound) => Ok(bound),
        _ => Err("not a bound; write a number from 1 to 64".to_owned()),
    }
}

/// The arguments of `target serve`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ServeArgs {
    /// The address and port to listen on. Anything but a loopback address needs the
    /// environment variable TARGET_API_TOKEN
    #[arg(long, value_name = "ADDRESS:PORT", default_value = DEFAULT_LISTEN)]
    pub listen: SocketAddr,

    #[command(flatten)]
    pub data_dir: DataDirArg,

    #[command(flatten)]
    pub analysis: AnalysisArgs,

    #[command(flatten)]
    pub labels: LabelArgs,

    #[command(flatten)]
    pub threads: ThreadsArg,

    /// How much is logged, on standard error, one JSON object per record
    #[arg(long, value_enum, value_name = "LEVEL", default_value_t = LogLevel::Info)]
    pub log_level: LogLevel,

    /// The base URL of the Backstage app: every dossier then links to the entity page of
    /// its target [default: the environment variable TARGET_APP_BASE_URL, else no link]
    #[arg(long, value_name = "URL")]
    pub app_base_url: Option<String>,

    /// The proposals directory: the stored proposals and their results, read again at each
    /// request and never written [default: the environment variable TARGET_PROPOSALS_DIR, else
    /// none]
    #[arg(long, value_name = "DIR")]
    pub proposals_dir: Option<PathBuf>,

    /// An environment you allow a package for, compared with the one of the proposal as text,
    /// exactly; repeat the flag for several. No request can add one [default: the environment
    /// variable TARGET_ALLOWED_ENVIRONMENTS, names separated by commas, else none]
    #[arg(long, value_name = "NAME")]
    pub allow_environment: Vec<String>,

    /// The most what-if computations at once; one more is answered 503 with Retry-After
    #[arg(
        long,
        value_name = "N",
        default_value_t = DEFAULT_WHATIF_CONCURRENCY,
        value_parser = parse_concurrency
    )]
    pub whatif_concurrency: usize,

    /// The URL of the Backstage backend to read again on an interval
    /// [default: the environment variable TARGET_CATALOG_URL, else no refresh]
    #[arg(long, value_name = "URL")]
    pub catalog_url: Option<String>,

    /// The seconds between two refreshes. The first one starts with the service; a refresh
    /// that takes longer than the interval delays the next one
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = DEFAULT_REFRESH_INTERVAL.as_secs(),
        value_parser = clap::value_parser!(u64).range(1..)
    )]
    pub refresh_interval: u64,

    /// The collapse guard: a refresh that reads fewer than this share, in percent, of the
    /// entities of the snapshot being served is refused, and the previous snapshot stays.
    /// 0 turns the guard off; zero entities is refused whatever this says
    #[arg(
        long,
        value_name = "PERCENT",
        default_value_t = DEFAULT_COLLAPSE_PERCENT,
        value_parser = clap::value_parser!(u32).range(0..=100)
    )]
    pub collapse_threshold: u32,

    /// How many snapshots to keep after each refresh, by last-seen time; the latest and the
    /// one the service serves are always kept
    #[arg(long, value_name = "N", default_value_t = DEFAULT_RETENTION)]
    pub retention: usize,

    /// For tests only: the time between two refreshes, in milliseconds, instead of
    /// `--refresh-interval`.
    #[arg(long, value_name = "MS", hide = true)]
    pub refresh_interval_ms: Option<u64>,

    /// For tests only: the delay before the first repeat of a failed catalog request, in
    /// milliseconds.
    #[arg(long, value_name = "MS", hide = true)]
    pub retry_backoff_ms: Option<u64>,
}

impl ServeArgs {
    /// The refresh the arguments and `catalog_url_environment`, the value of the
    /// environment variable `TARGET_CATALOG_URL`, give: `None` without a catalog.
    #[must_use]
    pub fn refresh(&self, catalog_url_environment: Option<String>) -> Option<RefreshConfig> {
        let catalog_url = self
            .catalog_url
            .clone()
            .or(catalog_url_environment)
            .filter(|url| !url.is_empty())?;
        let mut fetch = FetchOptions::default();
        if let Some(millis) = self.retry_backoff_ms {
            fetch.backoff_base = Duration::from_millis(millis);
        }
        Some(RefreshConfig {
            catalog_url,
            interval: self.refresh_interval_ms.map_or_else(
                || Duration::from_secs(self.refresh_interval),
                Duration::from_millis,
            ),
            collapse_percent: self.collapse_threshold,
            retention: self.retention,
            fetch,
        })
    }

    /// The base URL of the Backstage app: the flag, else `environment`, the value of the
    /// environment variable `TARGET_APP_BASE_URL`, else none.
    #[must_use]
    pub fn app_base_url(&self, environment: Option<String>) -> Option<String> {
        self.app_base_url
            .clone()
            .or(environment)
            .filter(|url| !url.trim().is_empty())
    }

    /// The proposals directory: the flag, else `environment`, the value of the environment
    /// variable `TARGET_PROPOSALS_DIR`, else none.
    #[must_use]
    pub fn proposals_dir(&self, environment: Option<&OsStr>) -> Option<PathBuf> {
        resolve_proposals_dir(self.proposals_dir.as_deref(), environment)
    }

    /// The environments the operator allows a package for: the flag, else `environment`, the
    /// value of the environment variable `TARGET_ALLOWED_ENVIRONMENTS`, else none.
    #[must_use]
    pub fn export(&self, environment: Option<&str>) -> ExportConfiguration {
        allowed_environments(&self.allow_environment, environment)
    }

    /// The bounds of a request the arguments give.
    #[must_use]
    pub fn limits(&self) -> Limits {
        Limits {
            whatif_concurrency: self.whatif_concurrency,
            ..Limits::default()
        }
    }

    /// The analysis configuration the arguments give: the one of every response.
    #[must_use]
    pub fn config(&self) -> AnalysisConfig {
        self.analysis
            .config()
            .with_thresholds(self.labels.thresholds())
            .with_platform_entities(
                self.labels
                    .platform_entity
                    .iter()
                    .filter(|entity| !entity.is_empty()),
            )
    }
}

/// Runs the command line of the process and gives its exit status.
pub fn main() -> ExitCode {
    let cli = Cli::parse();
    // Standard error is not locked for the run: the log of `serve` is written to it from
    // other threads.
    run(&cli, &mut io::stdout().lock(), &mut io::stderr())
}

/// Runs a parsed command line, writing to the given streams.
pub fn run(cli: &Cli, stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    match &cli.command {
        Command::Ingest(args) => run_ingest(args, stdout, stderr),
        Command::Coverage(args) => run_coverage(args, stdout, stderr),
        Command::Targets(args) => run_targets(args, stdout, stderr),
        Command::Whatif(args) => run_whatif(args, stdout, stderr),
        Command::Diff(args) => run_diff(args, stdout, stderr),
        Command::Dossier(args) => run_dossier(args, stdout, stderr),
        Command::Proposal(args) => match &args.command {
            ProposalCommand::Validate(args) => run_proposal_validate(args, stdout, stderr),
            ProposalCommand::Export(args) => run_proposal_export(args, stdout, stderr),
            ProposalCommand::Draft(args) => draft::run(args, stdout, stderr),
            ProposalCommand::Status(args) => {
                let environment = env::var_os(PROPOSALS_DIR_ENV);
                status::run(args, environment.as_deref(), stdout, stderr)
            }
        },
        Command::Result(args) => match &args.command {
            ResultCommand::Attach(args) => attach::run(args, stdout, stderr),
        },
        Command::Serve(args) => run_serve(args, stderr),
        Command::Completions(args) => run_completions(args, stdout, stderr),
    }
}

fn run_proposal_validate(
    args: &ProposalValidateArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    // A stream that cannot be written leaves nothing to report it on.
    let failed = |stderr: &mut dyn Write, error: &dyn std::fmt::Display| {
        let _ = writeln!(stderr, "error: proposal validate failed: {error}");
        ExitCode::from(EXIT_FAILURE)
    };
    let report = proposal::validate(&args.file);
    let rendered = match args.format {
        TextFormat::Text => report.to_text(),
        TextFormat::Json => match serde_json::to_string_pretty(&report) {
            Ok(mut json) => {
                json.push('\n');
                json
            }
            Err(error) => return failed(stderr, &error),
        },
    };
    if stdout
        .write_all(rendered.as_bytes())
        .and_then(|()| stdout.flush())
        .is_err()
    {
        return ExitCode::from(EXIT_FAILURE);
    }
    match report.failure() {
        None => ExitCode::SUCCESS,
        // The reasons are on standard output, one line each.
        Some(why) => failed(stderr, &why),
    }
}

fn run_proposal_export(
    args: &ProposalExportArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let environment = env::var(ALLOWED_ENVIRONMENTS_ENV).ok();
    let configuration = args.configuration(environment.as_deref());
    let exported = match args.to {
        Platform::Litmus => export::export(&args.file, &args.output, &configuration),
    };
    match exported {
        // The package is whole and in place, whatever becomes of the report.
        Ok(exported) => match write!(stdout, "{exported}").and_then(|()| stdout.flush()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(EXIT_FAILURE),
        },
        Err(error) => {
            // A stream that cannot be written leaves nothing to report it on.
            let _ = writeln!(
                stderr,
                "error: proposal export failed, no package was written: {error}"
            );
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

/// Writes the completion script of the whole command line for one shell.
fn run_completions(
    args: &CompletionsArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    use clap::CommandFactory;
    use clap_complete::Shell;

    let shell = match args.shell {
        CompletionShell::Bash => Shell::Bash,
        CompletionShell::Zsh => Shell::Zsh,
        CompletionShell::Fish => Shell::Fish,
    };
    let mut command = Cli::command();
    let name = command.get_name().to_owned();
    // Generated in memory first: the generator panics on a stream that fails.
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut command, name, &mut script);
    if args.shell == CompletionShell::Fish {
        // The fish generator completes the values of options and leaves those of a
        // positional argument out: without this line `target completions <Tab>` offers
        // the files of the directory.
        script.extend_from_slice(FISH_SHELL_ARGUMENT.as_bytes());
    }
    match stdout.write_all(&script).and_then(|()| stdout.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // A stream that cannot be written leaves nothing to report it on.
            let _ = writeln!(
                stderr,
                "error: the completion script cannot be written: {error}"
            );
            ExitCode::FAILURE
        }
    }
}

fn run_serve(args: &ServeArgs, stderr: &mut dyn Write) -> ExitCode {
    let refresh = args.refresh(env::var(CATALOG_URL_ENV).ok());
    // The catalog token is read for a refresh only, and from the environment only.
    let catalog_token = refresh
        .as_ref()
        .and_then(|_| env::var_os(CATALOG_TOKEN_ENV));
    let config = ServeConfig {
        listen: args.listen,
        data_dir: args.data_dir.resolve(),
        // From the environment only, and kept as a digest.
        api_token: ApiToken::from_value(env::var_os(API_TOKEN_ENV)),
        analysis: args.config(),
        threads: args.threads.resolve(),
        log_level: args.log_level,
        limits: args.limits(),
        app_base_url: args.app_base_url(env::var(APP_BASE_URL_ENV).ok()),
        proposals_dir: args.proposals_dir(env::var_os(PROPOSALS_DIR_ENV).as_deref()),
        export: args.export(env::var(ALLOWED_ENVIRONMENTS_ENV).ok().as_deref()),
        refresh,
        catalog_token,
    };
    match serve::run(config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // A stream that cannot be written leaves nothing to report it on.
            let _ = writeln!(stderr, "error: serve did not start: {error}");
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

fn run_dossier(args: &DossierArgs, stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    // A stream that cannot be written leaves nothing to report it on.
    let failed = |stderr: &mut dyn Write, error: &dyn std::fmt::Display| {
        let _ = writeln!(
            stderr,
            "error: dossier failed, no dossier was made: {error}"
        );
        ExitCode::from(EXIT_FAILURE)
    };
    // The store is opened to read: a dossier writes nothing to it.
    let store = SnapshotStore::open(args.data_dir.resolve());
    let selected = match store.select(&args.snapshot.selector()) {
        Ok(selected) => selected,
        Err(error) => return failed(stderr, &error),
    };
    // The number of threads comes from here: the analysis reads no environment.
    let pool = match rayon::ThreadPoolBuilder::new()
        .num_threads(args.threads.resolve())
        .build()
    {
        Ok(pool) => pool,
        Err(error) => return failed(stderr, &error),
    };
    let analysis = match Analysis::compute_in(&selected.snapshot.content, &args.config(), &pool) {
        Ok(analysis) => analysis,
        Err(error) => return failed(stderr, &error),
    };
    // The one document: the other two formats are rendered from it and from nothing else.
    // A ref that is not a target gives no document at all.
    let made = match dossier::dossier(
        &selected.snapshot,
        &analysis,
        &args.entity_ref,
        &args.options(),
    ) {
        Ok(made) => made,
        Err(error) => return failed(stderr, &error),
    };
    let rendered = match args.format.format {
        Format::Json => match serde_json::to_string_pretty(&made) {
            Ok(mut json) => {
                json.push('\n');
                json
            }
            Err(error) => return failed(stderr, &error),
        },
        Format::Md => dossier::document(&made, args.list_limit).to_markdown(),
        Format::Table => to_text(&dossier::document(&made, args.list_limit)),
    };
    match stdout
        .write_all(rendered.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(EXIT_FAILURE),
    }
}

fn run_diff(args: &DiffArgs, stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    // A stream that cannot be written leaves nothing to report it on.
    let failed = |stderr: &mut dyn Write, error: &dyn std::fmt::Display| {
        let _ = writeln!(stderr, "error: diff failed, no report was made: {error}");
        ExitCode::from(EXIT_FAILURE)
    };
    // The store is opened to read: a diff writes nothing to it.
    let store = SnapshotStore::open(args.data_dir.resolve());
    let from = match store.select(&Selector::parse(&args.from)) {
        Ok(selected) => selected,
        Err(error) => return failed(stderr, &error),
    };
    let to = match store.select(&Selector::parse(&args.to)) {
        Ok(selected) => selected,
        Err(error) => return failed(stderr, &error),
    };
    // The one document: the other two formats are rendered from it and from nothing else.
    let report = diff::report(&from.snapshot, &to.snapshot);
    let rendered = match args.format.format {
        Format::Json => match serde_json::to_string_pretty(&report) {
            Ok(mut json) => {
                json.push('\n');
                json
            }
            Err(error) => return failed(stderr, &error),
        },
        Format::Md => diff::document(&report, args.list_limit).to_markdown(),
        Format::Table => to_text(&diff::document(&report, args.list_limit)),
    };
    match stdout
        .write_all(rendered.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(EXIT_FAILURE),
    }
}

fn run_whatif(args: &WhatifArgs, stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    // A stream that cannot be written leaves nothing to report it on.
    let failed = |stderr: &mut dyn Write, error: &dyn std::fmt::Display| {
        let _ = writeln!(stderr, "error: whatif failed, no result was made: {error}");
        ExitCode::from(EXIT_FAILURE)
    };
    // The store is opened to read: a what-if writes nothing to it.
    let store = SnapshotStore::open(args.data_dir.resolve());
    let selected = match store.select(&args.snapshot.selector()) {
        Ok(selected) => selected,
        Err(error) => return failed(stderr, &error),
    };
    // The number of threads comes from here: the analysis reads no environment.
    let pool = match rayon::ThreadPoolBuilder::new()
        .num_threads(args.threads.resolve())
        .build()
    {
        Ok(pool) => pool,
        Err(error) => return failed(stderr, &error),
    };
    let analysis = match Analysis::compute_in(&selected.snapshot.content, &args.config(), &pool) {
        Ok(analysis) => analysis,
        Err(error) => return failed(stderr, &error),
    };
    // The one document: the other two formats are rendered from it and from nothing else.
    // A refused removal gives no document at all.
    let report = match whatif::report(&selected.snapshot, &analysis, &args.request(), Some(&pool)) {
        Ok(report) => report,
        Err(error) => return failed(stderr, &error),
    };
    let rendered = match args.format.format {
        Format::Json => match serde_json::to_string_pretty(&report) {
            Ok(mut json) => {
                json.push('\n');
                json
            }
            Err(error) => return failed(stderr, &error),
        },
        Format::Md => whatif::document(&report, args.list_limit).to_markdown(),
        Format::Table => to_text(&whatif::document(&report, args.list_limit)),
    };
    match stdout
        .write_all(rendered.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(EXIT_FAILURE),
    }
}

fn run_targets(args: &TargetsArgs, stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    // A stream that cannot be written leaves nothing to report it on.
    let failed = |stderr: &mut dyn Write, error: &dyn std::fmt::Display| {
        let _ = writeln!(stderr, "error: targets failed, no report was made: {error}");
        ExitCode::from(EXIT_FAILURE)
    };
    let store = SnapshotStore::open(args.data_dir.resolve());
    let selected = match store.select(&args.snapshot.selector()) {
        Ok(selected) => selected,
        Err(error) => return failed(stderr, &error),
    };
    // The number of threads comes from here: the analysis reads no environment.
    let pool = match rayon::ThreadPoolBuilder::new()
        .num_threads(args.threads.resolve())
        .build()
    {
        Ok(pool) => pool,
        Err(error) => return failed(stderr, &error),
    };
    let analysis = match Analysis::compute_in(&selected.snapshot.content, &args.config(), &pool) {
        Ok(analysis) => analysis,
        Err(error) => return failed(stderr, &error),
    };
    // The one document: the other two formats are rendered from it and from nothing else.
    let report = targets::report(&selected.snapshot, &analysis, &args.query());
    let rendered = match args.format.format {
        Format::Json => match serde_json::to_string_pretty(&report) {
            Ok(mut json) => {
                json.push('\n');
                json
            }
            Err(error) => return failed(stderr, &error),
        },
        Format::Md => targets::document(&report, args.list_limit).to_markdown(),
        Format::Table => to_text(&targets::document(&report, args.list_limit)),
    };
    match stdout
        .write_all(rendered.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(EXIT_FAILURE),
    }
}

fn run_coverage(args: &CoverageArgs, stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    let store = SnapshotStore::open(args.data_dir.resolve());
    let selected = match store.select(&args.snapshot.selector()) {
        Ok(selected) => selected,
        Err(error) => {
            // A stream that cannot be written leaves nothing to report it on.
            let _ = writeln!(
                stderr,
                "error: coverage failed, no report was made: {error}"
            );
            return ExitCode::from(EXIT_FAILURE);
        }
    };
    // The one document: the other two formats are rendered from it and from nothing else.
    let report = coverage::report(&selected.snapshot, &args.config());
    let rendered = match args.format.format {
        Format::Json => match serde_json::to_string_pretty(&report) {
            Ok(mut json) => {
                json.push('\n');
                json
            }
            Err(error) => {
                let _ = writeln!(
                    stderr,
                    "error: coverage failed, no report was made: {error}"
                );
                return ExitCode::from(EXIT_FAILURE);
            }
        },
        Format::Md => coverage::document(&report, args.list_limit).to_markdown(),
        Format::Table => to_text(&coverage::document(&report, args.list_limit)),
    };
    match stdout
        .write_all(rendered.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(EXIT_FAILURE),
    }
}

fn run_ingest(args: &IngestArgs, stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    let from_environment = || env::var(CATALOG_URL_ENV).ok().filter(|url| !url.is_empty());
    let source = if let Some(path) = &args.from_file {
        Source::File(path.clone())
    } else if let Some(url) = args.catalog_url.clone().or_else(from_environment) {
        Source::Catalog { url }
    } else {
        // A stream that cannot be written leaves nothing to report it on.
        let _ = writeln!(
            stderr,
            "error: nothing to ingest: give `--catalog-url <URL>` (or set {CATALOG_URL_ENV}) or `--from-file <PATH>`"
        );
        return ExitCode::from(EXIT_USAGE);
    };
    // The token is read for a catalog only, and from the environment only.
    let token = match source {
        Source::Catalog { .. } => env::var_os(CATALOG_TOKEN_ENV),
        Source::File(_) => None,
    };
    let mut fetch = FetchOptions::default();
    if let Some(millis) = args.retry_backoff_ms {
        fetch.backoff_base = Duration::from_millis(millis);
    }
    let request = IngestRequest {
        source,
        data_dir: args.data_dir.resolve(),
        retention: args.retention,
        fetch,
    };

    // For this command only, and on this thread: the fetch runs on it.
    let _debug = args
        .debug
        .then(|| tracing::subscriber::set_default(crate::serve::logging::debug_subscriber()));
    match ingest(&request, token, &SystemClock) {
        Ok(outcome) => {
            if args.verbose {
                let _ = write!(stderr, "{}", outcome.details());
            }
            if outcome.drift {
                let _ = writeln!(
                    stderr,
                    "warning: the catalog changed between the two passes of every attempt; the snapshot records drift"
                );
            }
            if let Some(error) = &outcome.retention_error {
                let _ = writeln!(
                    stderr,
                    "warning: the snapshot is stored and is the latest, but retention could not finish: {error}"
                );
            }
            match write!(stdout, "{}", outcome.report()).and_then(|()| stdout.flush()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::from(EXIT_FAILURE),
            }
        }
        Err(error) => {
            let _ = writeln!(
                stderr,
                "error: ingest failed, no snapshot was written: {error}"
            );
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// A command that takes the three common arguments, as the read commands will.
    #[derive(Debug, Parser)]
    struct Reader {
        #[command(flatten)]
        data_dir: DataDirArg,
        #[command(flatten)]
        snapshot: SnapshotArg,
        #[command(flatten)]
        format: FormatArg,
    }

    #[test]
    fn the_common_arguments_have_their_defaults() {
        let reader = Reader::try_parse_from(["reader"]).expect("no argument is required");
        assert_eq!(reader.data_dir.data_dir, None);
        assert_eq!(reader.snapshot.selector(), Selector::Latest);
        assert_eq!(reader.format.format, Format::Table);
    }

    #[test]
    fn the_common_arguments_are_read() {
        let id = "ab".repeat(32);
        let reader = Reader::try_parse_from([
            "reader",
            "--data-dir",
            "/somewhere",
            "--snapshot",
            &id,
            "--format",
            "md",
        ])
        .expect("the arguments are valid");
        assert_eq!(reader.data_dir.resolve(), Path::new("/somewhere"));
        assert_eq!(
            reader.snapshot.selector(),
            Selector::Id(id.parse().expect("an id"))
        );
        assert_eq!(reader.format.format, Format::Md);

        let by_path = Reader::try_parse_from(["reader", "--snapshot", "./star.json"])
            .expect("the arguments are valid");
        assert_eq!(
            by_path.snapshot.selector(),
            Selector::Path(PathBuf::from("./star.json"))
        );
        for format in ["table", "json", "md"] {
            Reader::try_parse_from(["reader", "--format", format]).expect("a known format");
        }
        Reader::try_parse_from(["reader", "--format", "yaml"]).expect_err("an unknown format");
    }

    #[test]
    fn ingest_takes_a_catalog_or_a_file_never_both() {
        Cli::try_parse_from(["target", "ingest", "--from-file", "x.yaml"]).expect("a file");
        Cli::try_parse_from(["target", "ingest", "--catalog-url", "http://localhost"])
            .expect("a catalog");
        Cli::try_parse_from([
            "target",
            "ingest",
            "--from-file",
            "x.yaml",
            "--catalog-url",
            "http://localhost",
        ])
        .expect_err("both");
    }

    #[test]
    fn coverage_takes_the_excluded_types() {
        let excluded = |arguments: &[&str]| -> Vec<String> {
            let mut line = vec!["target", "coverage"];
            line.extend_from_slice(arguments);
            match Cli::try_parse_from(line)
                .expect("the arguments are valid")
                .command
            {
                Command::Coverage(args) => args.config().excluded_types.into_iter().collect(),
                Command::Ingest(_)
                | Command::Targets(_)
                | Command::Whatif(_)
                | Command::Diff(_)
                | Command::Dossier(_)
                | Command::Serve(_)
                | Command::Proposal(_)
                | Command::Result(_)
                | Command::Completions(_) => {
                    panic!("coverage was asked")
                }
            }
        };
        assert_eq!(excluded(&[]), ["library"]);
        assert_eq!(excluded(&["--exclude-type", "website"]), ["website"]);
        assert_eq!(
            excluded(&["--exclude-type", "service", "--exclude-type", "library"]),
            ["library", "service"]
        );
        assert_eq!(
            excluded(&["--exclude-type", "service,library"]),
            ["library", "service"]
        );
        assert!(excluded(&["--exclude-type", ""]).is_empty());
        Cli::try_parse_from(["target", "coverage", "--format", "xml"]).expect_err("no such format");
    }

    /// Coverage reads no label, and states the thresholds and the platform entities in its
    /// envelope like every other command: it takes them.
    #[test]
    fn coverage_takes_the_thresholds_and_the_platform_entities() {
        let config = |arguments: &[&str]| -> AnalysisConfig {
            let mut line = vec!["target", "coverage"];
            line.extend_from_slice(arguments);
            match Cli::try_parse_from(line).expect("valid arguments").command {
                Command::Coverage(args) => args.config(),
                _ => panic!("coverage was asked"),
            }
        };
        assert_eq!(config(&[]), AnalysisConfig::default());
        let given = config(&[
            "--top-percent",
            "10",
            "--separated-floor",
            "2",
            "--platform-entity",
            "Resource:default/DB",
        ]);
        assert_eq!(given.thresholds.top_percent, 10);
        assert_eq!(given.thresholds.separated_floor, 2);
        assert!(given.platform_entities.contains("resource:default/db"));
    }

    fn targets_args(arguments: &[&str]) -> TargetsArgs {
        let mut line = vec!["target", "targets"];
        line.extend_from_slice(arguments);
        match Cli::try_parse_from(line)
            .expect("the arguments are valid")
            .command
        {
            Command::Targets(args) => args,
            Command::Ingest(_)
            | Command::Coverage(_)
            | Command::Whatif(_)
            | Command::Diff(_)
            | Command::Dossier(_)
            | Command::Serve(_)
            | Command::Proposal(_)
            | Command::Result(_)
            | Command::Completions(_) => {
                panic!("targets was asked")
            }
        }
    }

    #[test]
    fn targets_has_the_defaults_of_the_spec() {
        let args = targets_args(&[]);
        assert_eq!(args.config(), AnalysisConfig::default());
        assert_eq!(args.query(), TargetsQuery::default());
        assert_eq!(args.format.format, Format::Table);
        assert_eq!(args.snapshot.selector(), Selector::Latest);
        assert!(args.threads.resolve() >= 1);
    }

    #[test]
    fn targets_takes_the_thresholds_the_marking_the_order_and_the_filters() {
        let args = targets_args(&[
            "--top-percent",
            "10",
            "--fan-in-floor",
            "1",
            "--fan-out-floor",
            "2",
            "--transit-floor",
            "3",
            "--potential-spof-floor",
            "4",
            "--separated-floor",
            "6",
            "--platform-entity",
            "Resource:default/DB,component:default/gateway",
            "--exclude-type",
            "",
            "--sort",
            "fan-in",
            "--ascending",
            "--kind",
            "resource,api",
            "--system",
            "system:default/orders",
            "--domain",
            "domain:default/retail",
            "--owner",
            "group:default/team-data",
            "--label",
            "potential-spof",
            "--label",
            "shared-api",
            "--platform",
            "hide",
            "--threads",
            "3",
        ]);
        let config = args.config();
        assert!(config.excluded_types.is_empty());
        assert_eq!(
            config.thresholds,
            Thresholds {
                top_percent: 10,
                fan_in_floor: 1,
                fan_out_floor: 2,
                transit_floor: 3,
                potential_spof_floor: 4,
                separated_floor: 6,
            }
        );
        assert_eq!(
            config.platform_entities.iter().collect::<Vec<_>>(),
            ["component:default/gateway", "resource:default/db"]
        );
        assert_eq!(
            args.query(),
            TargetsQuery {
                sort: Dimension::FanIn,
                descending: false,
                kinds: vec!["resource".to_owned(), "api".to_owned()],
                systems: vec!["system:default/orders".to_owned()],
                domains: vec!["domain:default/retail".to_owned()],
                owners: vec!["group:default/team-data".to_owned()],
                labels: vec![LabelId::PotentialSpof, LabelId::SharedApi],
                platform: PlatformFilter::Hide,
                q: None,
            }
        );
        assert_eq!(args.threads.resolve(), 3);
    }

    #[test]
    fn targets_refuses_what_is_not_a_dimension_a_label_a_percent_or_a_thread_count() {
        for wrong in [
            ["--sort", "score"],
            ["--label", "Potential SPOF"],
            ["--top-percent", "101"],
            ["--threads", "0"],
            ["--platform", "drop"],
            ["--fan-in-floor", "-1"],
        ] {
            let mut line = vec!["target", "targets"];
            line.extend_from_slice(&wrong);
            Cli::try_parse_from(line).expect_err(wrong[1]);
        }
    }

    fn whatif_args(arguments: &[&str]) -> WhatifArgs {
        let mut line = vec!["target", "whatif"];
        line.extend_from_slice(arguments);
        match Cli::try_parse_from(line)
            .expect("the arguments are valid")
            .command
        {
            Command::Whatif(args) => args,
            Command::Ingest(_)
            | Command::Coverage(_)
            | Command::Targets(_)
            | Command::Diff(_)
            | Command::Dossier(_)
            | Command::Serve(_)
            | Command::Proposal(_)
            | Command::Result(_)
            | Command::Completions(_) => {
                panic!("whatif was asked")
            }
        }
    }

    #[test]
    fn dossier_takes_a_ref_and_the_analysis_configuration() {
        let parse = |arguments: &[&str]| {
            let mut line = vec!["target", "dossier"];
            line.extend_from_slice(arguments);
            Cli::try_parse_from(line).map(|cli| match cli.command {
                Command::Dossier(args) => args,
                Command::Ingest(_)
                | Command::Coverage(_)
                | Command::Targets(_)
                | Command::Whatif(_)
                | Command::Diff(_)
                | Command::Serve(_)
                | Command::Proposal(_)
                | Command::Result(_)
                | Command::Completions(_) => panic!("dossier was asked"),
            })
        };
        let defaults = parse(&["resource:default/db"]).expect("valid");
        assert_eq!(defaults.entity_ref, "resource:default/db");
        assert_eq!(defaults.format.format, Format::Table);
        assert_eq!(defaults.snapshot.selector(), Selector::Latest);
        assert_eq!(defaults.edge_limit, dossier::DEFAULT_EDGE_LIMIT);
        assert_eq!(defaults.list_limit, dossier::DEFAULT_LIST_LIMIT);
        assert!((defaults.neighbor_share - dossier::DEFAULT_NEIGHBOR_SHARE).abs() < f64::EPSILON);
        assert_eq!(defaults.config(), AnalysisConfig::default());

        let asked = parse(&[
            "api:default/a",
            "--format",
            "md",
            "--app-base-url",
            "https://backstage.example.com",
            "--edge-limit",
            "3",
            "--neighbor-share",
            "0.75",
            "--exclude-type",
            "website",
            "--platform-entity",
            "component:default/gateway",
        ])
        .expect("valid");
        let options = asked.options();
        assert_eq!(
            options.app_base_url.as_deref(),
            Some("https://backstage.example.com")
        );
        assert_eq!(options.edge_limit, 3);
        assert!((options.neighbor_share_threshold - 0.75).abs() < f64::EPSILON);
        let config = asked.config();
        assert!(config.excluded_types.contains("website"));
        assert!(
            config
                .platform_entities
                .contains("component:default/gateway")
        );

        // A ref is required, and a share is between 0 and 1.
        parse(&[]).expect_err("no ref");
        parse(&["api:default/a", "--neighbor-share", "2"]).expect_err("not a share");
        parse(&["api:default/a", "--neighbor-share", "half"]).expect_err("not a number");
    }

    #[test]
    fn diff_takes_two_selectors_and_a_format() {
        let id = "ab".repeat(32);
        let line = ["target", "diff", &id, "./b.json", "--format", "md"];
        let Command::Diff(args) = Cli::try_parse_from(line).expect("valid").command else {
            panic!("diff was asked")
        };
        assert_eq!(
            Selector::parse(&args.from),
            Selector::Id(id.parse().expect("an id"))
        );
        assert_eq!(
            Selector::parse(&args.to),
            Selector::Path(PathBuf::from("./b.json"))
        );
        assert_eq!(args.format.format, Format::Md);
        assert_eq!(args.list_limit, diff::DEFAULT_LIST_LIMIT);

        let Command::Diff(same) = Cli::try_parse_from(["target", "diff", "latest", "latest"])
            .expect("valid")
            .command
        else {
            panic!("diff was asked")
        };
        assert_eq!(Selector::parse(&same.from), Selector::Latest);
        assert_eq!(same.format.format, Format::Table);
        Cli::try_parse_from(["target", "diff", "latest"]).expect_err("one snapshot only");
        Cli::try_parse_from(["target", "diff"]).expect_err("no snapshot");
        Cli::try_parse_from(["target", "diff", "a", "b", "c"]).expect_err("three snapshots");
    }

    #[test]
    fn whatif_takes_refs_and_edges_and_recomputes_on_request_only() {
        let args = whatif_args(&[
            "--remove",
            "component:default/a",
            "Resource:default/DB",
            "--remove",
            "api:default/x",
            "--remove-edge",
            "component:default/a, Technical ,component:default/b",
            "--remove-edge",
            "component:default/a,api-consumption,api:default/x",
        ]);
        assert_eq!(
            args.request(),
            WhatIfRequest {
                remove: vec![
                    "component:default/a".to_owned(),
                    "Resource:default/DB".to_owned(),
                    "api:default/x".to_owned(),
                ],
                remove_edges: vec![
                    "component:default/a technical component:default/b".to_owned(),
                    "component:default/a api-consumption api:default/x".to_owned(),
                ],
                recompute_betweenness: false,
            }
        );
        assert_eq!(args.config(), AnalysisConfig::default());
        assert_eq!(args.format.format, Format::Table);
        assert_eq!(args.snapshot.selector(), Selector::Latest);

        let edge_only = whatif_args(&[
            "--remove-edge",
            "component:default/a,technical,component:default/b",
            "--recompute-betweenness",
            "--separated-floor",
            "2",
        ]);
        assert!(edge_only.request().remove.is_empty());
        assert!(edge_only.request().recompute_betweenness);
        assert_eq!(edge_only.config().thresholds.separated_floor, 2);
    }

    #[test]
    fn whatif_refuses_no_removal_and_what_is_not_an_edge() {
        Cli::try_parse_from(["target", "whatif"]).expect_err("nothing to remove");
        Cli::try_parse_from(["target", "whatif", "--recompute-betweenness"])
            .expect_err("nothing to remove");
        for wrong in [
            "component:default/a",
            "component:default/a,technical",
            "component:default/a,,component:default/b",
            "a,technical,b,c",
        ] {
            Cli::try_parse_from(["target", "whatif", "--remove-edge", wrong]).expect_err(wrong);
        }
    }

    /// The token has no flag: it comes from the environment only.
    #[test]
    fn no_flag_takes_the_token() {
        for flag in ["--token", "--catalog-token"] {
            Cli::try_parse_from(["target", "ingest", "--from-file", "x.yaml", flag, "value"])
                .expect_err("no such flag");
        }
    }

    fn serve_args(arguments: &[&str]) -> ServeArgs {
        let mut line = vec!["target", "serve"];
        line.extend_from_slice(arguments);
        match Cli::try_parse_from(line)
            .expect("the arguments are valid")
            .command
        {
            Command::Serve(args) => args,
            Command::Ingest(_)
            | Command::Coverage(_)
            | Command::Targets(_)
            | Command::Whatif(_)
            | Command::Diff(_)
            | Command::Dossier(_)
            | Command::Proposal(_)
            | Command::Result(_)
            | Command::Completions(_) => panic!("serve was asked"),
        }
    }

    #[test]
    fn serve_listens_on_loopback_unless_told_otherwise() {
        let args = serve_args(&[]);
        assert_eq!(args.listen.to_string(), "127.0.0.1:8080");
        assert!(args.listen.ip().is_loopback());
        assert_eq!(args.log_level, LogLevel::Info);
        assert_eq!(args.config(), AnalysisConfig::default());
        assert_eq!(args.refresh(None), None, "no catalog, no refresh");

        let args = serve_args(&[
            "--listen",
            "0.0.0.0:9000",
            "--log-level",
            "trace",
            "--exclude-type",
            "website",
            "--separated-floor",
            "2",
            "--platform-entity",
            "Resource:default/DB",
        ]);
        assert_eq!(args.listen.to_string(), "0.0.0.0:9000");
        assert_eq!(args.log_level, LogLevel::Trace);
        let config = args.config();
        assert!(config.excluded_types.contains("website"));
        assert_eq!(config.thresholds.separated_floor, 2);
        assert!(config.platform_entities.contains("resource:default/db"));

        Cli::try_parse_from(["target", "serve", "--listen", "localhost"]).expect_err("no port");
    }

    #[test]
    fn serve_takes_the_app_base_url_from_the_flag_then_the_environment() {
        let args = serve_args(&[]);
        assert_eq!(args.app_base_url(None), None);
        assert_eq!(args.app_base_url(Some("  ".to_owned())), None);
        assert_eq!(
            args.app_base_url(Some("https://from.environment".to_owned())),
            Some("https://from.environment".to_owned())
        );
        let args = serve_args(&["--app-base-url", "https://from.flag"]);
        assert_eq!(
            args.app_base_url(Some("https://from.environment".to_owned())),
            Some("https://from.flag".to_owned())
        );
    }

    #[test]
    fn serve_takes_the_proposals_directory_from_the_flag_then_the_environment() {
        let args = serve_args(&[]);
        assert_eq!(args.proposals_dir(None), None);
        assert_eq!(args.proposals_dir(Some(OsStr::new(""))), None);
        let environment = Some(OsStr::new("from/environment"));
        assert_eq!(
            args.proposals_dir(environment),
            Some(PathBuf::from("from/environment"))
        );
        let args = serve_args(&["--proposals-dir", "from/flag"]);
        assert_eq!(
            args.proposals_dir(environment),
            Some(PathBuf::from("from/flag"))
        );
    }

    #[test]
    fn serve_allows_no_environment_unless_told() {
        let allowed = |args: &ServeArgs, environment| -> Vec<String> {
            args.export(environment)
                .allowed_environments
                .into_iter()
                .collect()
        };
        let args = serve_args(&[]);
        assert!(allowed(&args, None).is_empty());
        assert!(allowed(&args, Some(",")).is_empty());
        assert_eq!(
            allowed(&args, Some("staging,kind-test")),
            ["kind-test", "staging"]
        );
        let args = serve_args(&["--allow-environment", "a,b", "--allow-environment", "c"]);
        assert_eq!(allowed(&args, Some("staging")), ["a,b", "c"]);
    }

    #[test]
    fn serve_bounds_the_what_if_computations() {
        assert_eq!(serve_args(&[]).limits(), Limits::default());
        assert_eq!(Limits::default().whatif_concurrency, 2);
        let args = serve_args(&["--whatif-concurrency", "1"]);
        assert_eq!(args.limits().whatif_concurrency, 1);
        for refused in ["0", "65", "-1", "many"] {
            Cli::try_parse_from(["target", "serve", "--whatif-concurrency", refused])
                .expect_err(refused);
        }
    }

    #[test]
    fn serve_refreshes_when_a_catalog_is_named_with_the_defaults_of_the_spec() {
        let from_flag = serve_args(&["--catalog-url", "http://flag"])
            .refresh(Some("http://environment".to_owned()))
            .expect("a refresh");
        assert_eq!(from_flag.catalog_url, "http://flag");
        assert_eq!(from_flag.interval, Duration::from_secs(300));
        assert_eq!(from_flag.collapse_percent, 50);
        assert_eq!(from_flag.retention, 30);
        assert_eq!(from_flag.fetch, FetchOptions::default());

        let from_environment = serve_args(&[])
            .refresh(Some("http://environment".to_owned()))
            .expect("a refresh");
        assert_eq!(from_environment.catalog_url, "http://environment");
        assert_eq!(serve_args(&[]).refresh(Some(String::new())), None);

        let configured = serve_args(&[
            "--catalog-url",
            "http://flag",
            "--refresh-interval",
            "60",
            "--collapse-threshold",
            "80",
            "--retention",
            "3",
        ])
        .refresh(None)
        .expect("a refresh");
        assert_eq!(configured.interval, Duration::from_secs(60));
        assert_eq!(configured.collapse_percent, 80);
        assert_eq!(configured.retention, 3);

        for refused in [
            &["--refresh-interval", "0"][..],
            &["--collapse-threshold", "101"][..],
            &["--collapse-threshold", "-1"][..],
        ] {
            let mut line = vec!["target", "serve"];
            line.extend_from_slice(refused);
            Cli::try_parse_from(line).expect_err("out of range");
        }
    }

    /// Neither token has a flag: both come from the environment only.
    #[test]
    fn serve_takes_no_token_on_the_command_line() {
        for flag in ["--token", "--api-token", "--catalog-token"] {
            Cli::try_parse_from(["target", "serve", flag, "value"]).expect_err("no such flag");
        }
    }
}
