//! `target proposal draft`: the answer of `target_core::proposal` for one target, in the format
//! asked. The draft or the refusal is made there; here it is written, and stored nowhere.

use std::io::Write;
use std::process::ExitCode;

use clap::{Args, ValueEnum};
use serde_saphyr::ser_options;
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::dto::proposal::DraftAnswer;
use target_core::dto::targets::LabelId;
use target_core::model::Snapshot;
use target_core::proposal::{self, DecisionError};
use target_proposal::WriteError;

use crate::cli::{
    AnalysisArgs, DataDirArg, EXIT_FAILURE, LabelArgs, SnapshotArg, ThreadsArg, parse_label,
};
use crate::store::SnapshotStore;

/// The arguments of `target proposal draft`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ProposalDraftArgs {
    /// The target: one ref of a Component, an API or a Resource, such as
    /// `component:default/orders`. Read in any case; the namespace `default` may be left out.
    /// The id of a dependency edge, `<source> <class> <target>` in quotes, is always refused
    #[arg(value_name = "ENTITY_REF")]
    pub entity_ref: String,

    /// The label the draft is for [default: the first the target carries of potential-spof,
    /// fan-in-hub and transit-point; shared-api for an API]
    #[arg(long, value_name = "LABEL", value_parser = parse_label)]
    pub label: Option<LabelId>,

    /// The output format
    #[arg(long, value_enum, value_name = "FORMAT", default_value_t = DraftFormat::Yaml)]
    pub format: DraftFormat,

    #[command(flatten)]
    pub snapshot: SnapshotArg,

    #[command(flatten)]
    pub data_dir: DataDirArg,

    #[command(flatten)]
    pub analysis: AnalysisArgs,

    #[command(flatten)]
    pub labels: LabelArgs,

    #[command(flatten)]
    pub threads: ThreadsArg,
}

/// The output formats of `target proposal draft`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum DraftFormat {
    /// YAML: the proposal alone, or the refusal.
    #[default]
    Yaml,
    /// JSON: the same, with the outcome, the labels, the snapshot and the configuration.
    Json,
}

impl ProposalDraftArgs {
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
}

/// Why no answer was printed.
#[derive(Debug, thiserror::Error)]
pub enum DraftError {
    /// The request has no answer.
    #[error(transparent)]
    Decision(#[from] DecisionError),
    /// The draft cannot be written as YAML.
    #[error(transparent)]
    Yaml(#[from] WriteError),
    /// The refusal cannot be written as YAML.
    #[error("the refusal cannot be written as YAML: {0}")]
    RefusalYaml(#[from] serde_saphyr::ser::Error),
    /// The answer cannot be written as JSON.
    #[error("the answer cannot be written as JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// The answer for `asked`, an entity ref or an edge id, under `label` or the default one.
///
/// JSON is the answer with the snapshot and the analysis configuration it was made from. YAML is
/// the proposal alone, which `target proposal validate` reads, or the refusal alone.
///
/// # Errors
///
/// Fails when `asked` names nothing a draft can be asked for, and when no document can hold the
/// answer.
pub fn render(
    snapshot: &Snapshot,
    analysis: &Analysis,
    asked: &str,
    label: Option<LabelId>,
    format: DraftFormat,
) -> Result<String, DraftError> {
    let report = proposal::report(snapshot, analysis, asked, label)?;
    Ok(match (format, &report.data) {
        (DraftFormat::Json, _) => serde_json::to_string_pretty(&report)? + "\n",
        (DraftFormat::Yaml, DraftAnswer::Draft(draft)) => draft.proposal.to_yaml()?,
        // The options a proposal is written with.
        (DraftFormat::Yaml, refusal @ DraftAnswer::Refusal(_)) => {
            serde_saphyr::to_string_with_options(
                refusal,
                ser_options! { folded_wrap_chars: usize::MAX },
            )?
        }
    })
}

/// Runs the command. A refusal is an answer: the status is that of a success.
pub(crate) fn run(
    args: &ProposalDraftArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    // A stream that cannot be written leaves nothing to report it on.
    let failed = |stderr: &mut dyn Write, error: &dyn std::fmt::Display| {
        let _ = writeln!(
            stderr,
            "error: proposal draft failed, no draft was made: {error}"
        );
        ExitCode::from(EXIT_FAILURE)
    };
    // The store is opened to read: a draft writes nothing to it.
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
    let snapshot = &selected.snapshot;
    let analysis = match Analysis::compute_in(&snapshot.content, &args.config(), &pool) {
        Ok(analysis) => analysis,
        Err(error) => return failed(stderr, &error),
    };
    let rendered = match render(
        snapshot,
        &analysis,
        &args.entity_ref,
        args.label,
        args.format,
    ) {
        Ok(rendered) => rendered,
        Err(error) => return failed(stderr, &error),
    };
    match stdout
        .write_all(rendered.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(EXIT_FAILURE),
    }
}
