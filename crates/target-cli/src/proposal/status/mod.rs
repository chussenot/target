//! `target proposal status`: three separate facts for each proposal of a proposals directory,
//! computed each time and stored nowhere
//! (`docs/explanation/decisions/0021-lifecycle-computed-id-and-digest.md`).
//!
//! [`report`] is the document, from what [`read_directory`] found and the snapshot in hand; the
//! table is rendered from it and from nothing else. No fact is ever folded into another, and
//! none is a word for the whole proposal. The files are untrusted: the document holds their text
//! as it is, and the table escapes it.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, ValueEnum};
use serde::Serialize;
use target_core::TOOL_VERSION;
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::dto::proposal::OriginFact;
use target_core::dto::targets::LabelId;
use target_core::dto::{AnalysisInfo, Envelope, SnapshotInfo};
use target_core::model::Snapshot;
use target_core::projection::ProjectionError;
use target_core::proposal::{compare_origin, target_label};
use target_proposal::{Completeness, Reading, RunTime, RunWorkload};

use super::directory::{
    DirectoryError, StoredProposal, StoredProposals, StoredResult, read_directory,
};
use super::{CompletenessName, ReportReason};
use crate::cli::{
    AnalysisArgs, DataDirArg, EXIT_FAILURE, EXIT_USAGE, LabelArgs, PROPOSALS_DIR_ENV, SnapshotArg,
    ThreadsArg,
};
use crate::render::to_text;
use crate::store::{Selected, SnapshotStore, StoreError};

mod table;

/// The arguments of `target proposal status`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ProposalStatusArgs {
    /// The proposals directory: proposals, with their result files beside them. At most 1,000
    /// files of at most 262,144 bytes are read, 16 MiB in all [default: the environment variable
    /// TARGET_PROPOSALS_DIR]
    #[arg(value_name = "DIR")]
    pub directory: Option<PathBuf>,

    /// The output format
    #[arg(long, value_enum, value_name = "FORMAT", default_value_t = StatusFormat::Table)]
    pub format: StatusFormat,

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

/// The output formats of `target proposal status`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum StatusFormat {
    /// Aligned text, for a terminal.
    #[default]
    Table,
    /// JSON.
    Json,
}

impl ProposalStatusArgs {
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

/// The proposals directory to use: the one given, else `environment`, the value of the
/// environment variable `TARGET_PROPOSALS_DIR`, when it is not empty, else none.
#[must_use]
pub fn resolve_proposals_dir(given: Option<&Path>, environment: Option<&OsStr>) -> Option<PathBuf> {
    given
        .or_else(|| environment.map(Path::new))
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(Path::to_path_buf)
}

/// What a proposals directory holds, with the three facts of each proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProposalsReport {
    /// The valid proposals, complete or not, sorted by id.
    pub proposals: Vec<ProposalEntry>,
    /// The results whose proposal is not listed: no file has its id, or several have it.
    /// Sorted by file name.
    pub results_without_proposal: Vec<ResultFact>,
    /// The ids that several files have, sorted. None of these files is listed as a proposal.
    pub duplicates: Vec<DuplicateEntry>,
    /// The files that could not be read, sorted by name.
    pub unread: Vec<UnreadEntry>,
    /// Says that no proposals directory is configured, which is why every list is empty. Absent
    /// when one is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub no_directory: Option<String>,
}

/// Said where a service that was given no proposals directory is asked what one holds.
pub const NO_DIRECTORY: &str = "No proposals directory is configured: the service has no stored \
                                proposal and no result to show.";

/// One stored proposal: which one it is, and three facts that are read separately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProposalEntry {
    /// The name of its file.
    pub file: String,
    /// Its id.
    pub id: String,
    /// Its digest: which version of it is stored.
    pub digest: String,
    /// Its title.
    pub title: String,
    /// The target of its origin.
    pub target_ref: String,
    /// The label it comes from.
    pub label_id: LabelId,
    /// Whether something is left for a person, from the file alone.
    pub completeness: CompletenessFact,
    /// Whether the label it comes from still holds, from the snapshot.
    pub origin: OriginFact,
    /// Its results, from the result files: those of this version first, then by file name.
    /// Empty when there is none.
    pub results: Vec<ResultFact>,
}

/// Whether a proposal is complete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CompletenessFact {
    /// Complete or not.
    pub outcome: CompletenessName,
    /// What is left for a person. Empty when it is complete.
    pub reasons: Vec<ReportReason>,
}

/// One result file: what one run gave, observed once, in one environment. It changes no label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResultFact {
    /// The name of the file.
    pub file: String,
    /// The id of the proposal it is of.
    pub proposal_id: String,
    /// The digest of the version that was run.
    pub proposal_digest: String,
    /// Whether that is the version stored. Absent when the proposal is not listed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub version: Option<ResultVersion>,
    /// What the outcome says of the hypothesis.
    pub reading: ReadingName,
    /// The reading in a sentence.
    pub summary: String,
    /// Why it reads so, with its limits: the text of the file.
    pub explanation: Vec<String>,
    /// The verdict, as Litmus gave it.
    pub verdict: String,
    /// When the run was.
    pub time: RunTimeFact,
    /// The workloads Litmus says it selected, for a person to check: a selector gives no name to
    /// compare with. Empty when the file names none.
    pub workloads: Vec<RunWorkloadFact>,
}

/// A workload Litmus says a run selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunWorkloadFact {
    /// Its kind, as Litmus writes it.
    pub kind: String,
    /// Its name.
    pub name: String,
}

impl From<&RunWorkload> for RunWorkloadFact {
    fn from(target: &RunWorkload) -> Self {
        Self {
            kind: target.kind().to_owned(),
            name: target.name().to_owned(),
        }
    }
}

/// The workloads of a run in words. Both texts have a form that needs no escape.
pub(super) fn workloads(workloads: &[RunWorkload]) -> String {
    let facts: Vec<RunWorkloadFact> = workloads.iter().map(RunWorkloadFact::from).collect();
    workloads_of(&facts)
}

fn workloads_of(workloads: &[RunWorkloadFact]) -> String {
    if workloads.is_empty() {
        return "none named".to_owned();
    }
    let named: Vec<String> = workloads
        .iter()
        .map(|workload| format!("{} {}", workload.kind, workload.name))
        .collect();
    named.join(", ")
}

/// Which version of the stored proposal a result is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ResultVersion {
    /// The one stored.
    This,
    /// Another.
    Another,
}

/// What an outcome says of a hypothesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ReadingName {
    /// Every probe passed while pods were deleted.
    Supports,
    /// A hypothesis probe failed during the run, after its precondition passed.
    Contradicts,
    /// Everything else.
    Inconclusive,
}

impl From<Reading> for ReadingName {
    fn from(reading: Reading) -> Self {
        match reading {
            Reading::Supports => Self::Supports,
            Reading::Contradicts => Self::Contradicts,
            Reading::Inconclusive => Self::Inconclusive,
        }
    }
}

impl ReadingName {
    /// The identifier.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Supports => "supports",
            Self::Contradicts => "contradicts",
            Self::Inconclusive => "inconclusive",
        }
    }

    /// The reading, after "the result" or "the outcome".
    const fn words(self) -> &'static str {
        match self {
            Self::Supports => "supports the hypothesis",
            Self::Contradicts => "contradicts the hypothesis",
            Self::Inconclusive => "is inconclusive for the hypothesis",
        }
    }
}

/// When a run was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RunTimeFact {
    /// The last update time the `ChaosEngine` gives for the experiment.
    ChaosEngine {
        /// The time, in UTC.
        at: String,
    },
    /// Nothing given says it.
    NotKnown,
}

impl From<&RunTime> for RunTimeFact {
    fn from(time: &RunTime) -> Self {
        match time {
            RunTime::ChaosEngine { at } => Self::ChaosEngine { at: at.clone() },
            RunTime::NotKnown {} => Self::NotKnown,
        }
    }
}

/// An id that several files have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateEntry {
    /// The id.
    pub id: String,
    /// The names of the files, sorted.
    pub files: Vec<String>,
}

/// A file that could not be read, or that is not what its name says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnreadEntry {
    /// The name of the file.
    pub file: String,
    /// Why. Never empty.
    pub reasons: Vec<ReportReason>,
}

/// The facts of what a directory holds. `served` is the snapshot and its one analysis, the same
/// for every proposal; without it every origin is `unknown`.
#[must_use]
pub fn report(stored: &StoredProposals, served: Option<(&Snapshot, &Analysis)>) -> ProposalsReport {
    let listed: BTreeSet<&str> = stored
        .proposals
        .iter()
        .map(|stored| stored.proposal.id.as_str())
        .collect();
    ProposalsReport {
        proposals: stored
            .proposals
            .iter()
            .map(|proposal| entry(proposal, &stored.results, served))
            .collect(),
        results_without_proposal: stored
            .results
            .iter()
            .filter(|result| !listed.contains(result.result.proposal_id.as_str()))
            .map(|result| result_fact(result, None))
            .collect(),
        duplicates: stored
            .duplicates
            .iter()
            .map(|duplicate| DuplicateEntry {
                id: duplicate.id.clone(),
                files: duplicate.files.clone(),
            })
            .collect(),
        unread: stored
            .unread
            .iter()
            .map(|unread| UnreadEntry {
                file: unread.file.clone(),
                reasons: unread.reasons.clone(),
            })
            .collect(),
        no_directory: None,
    }
}

/// One stored proposal with its three facts, those [`report`] lists for it.
#[must_use]
pub fn entry(
    stored: &StoredProposal,
    results: &[StoredResult],
    served: Option<(&Snapshot, &Analysis)>,
) -> ProposalEntry {
    let proposal = &stored.proposal;
    let results = results_of(&proposal.id, Some(stored), results)
        .into_iter()
        .map(|(_, fact)| fact)
        .collect();
    ProposalEntry {
        file: stored.file.clone(),
        id: proposal.id.clone(),
        digest: stored.digest.clone(),
        title: proposal.title.clone(),
        target_ref: proposal.origin.target_ref.clone(),
        label_id: target_label(proposal.origin.label_id),
        completeness: match &stored.completeness {
            Completeness::Complete => CompletenessFact {
                outcome: CompletenessName::Complete,
                reasons: Vec::new(),
            },
            Completeness::Incomplete(reasons) => CompletenessFact {
                outcome: CompletenessName::Incomplete,
                reasons: reasons.iter().cloned().map(ReportReason::from).collect(),
            },
        },
        origin: compare_origin(&proposal.origin, served),
        results,
    }
}

/// The results of the proposal `id` with the fact of each, in their one order: those of the
/// version stored first, then by file name. `proposal` is the stored one, when it is listed.
#[must_use]
pub fn results_of<'a>(
    id: &str,
    proposal: Option<&StoredProposal>,
    results: &'a [StoredResult],
) -> Vec<(&'a StoredResult, ResultFact)> {
    let mut results: Vec<(&StoredResult, ResultFact)> = results
        .iter()
        .filter(|result| result.result.proposal_id == id)
        .map(|result| (result, result_fact(result, proposal)))
        .collect();
    // They come sorted by file name, and the sort is stable.
    results.sort_by_key(|(_, fact)| fact.version);
    results
}

fn result_fact(stored: &StoredResult, proposal: Option<&StoredProposal>) -> ResultFact {
    let result = &stored.result;
    let version = proposal.map(|proposal| {
        if proposal.digest == result.proposal_digest {
            ResultVersion::This
        } else {
            ResultVersion::Another
        }
    });
    // A result names no environment. The proposal does, for the version stored and no other.
    let environment = proposal
        .filter(|_| version == Some(ResultVersion::This))
        .and_then(|proposal| proposal.proposal.workload.environment.as_deref())
        .map_or_else(
            || "one environment".to_owned(),
            |environment| format!("`{environment}`"),
        );
    let reading = ReadingName::from(result.reading);
    ResultFact {
        file: stored.file.clone(),
        proposal_id: result.proposal_id.clone(),
        proposal_digest: result.proposal_digest.clone(),
        version,
        reading,
        summary: format!(
            "The result {}, observed once in {environment}.",
            reading.words()
        ),
        explanation: result.explanation.clone(),
        verdict: result.verdict.clone(),
        time: RunTimeFact::from(&result.time),
        workloads: result
            .workloads()
            .iter()
            .map(RunWorkloadFact::from)
            .collect(),
    }
}

/// The document of the command. With a snapshot, the envelope of every command that reads one;
/// without, the version of the tool alone, since nothing was analysed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum StatusDocument {
    /// The origins were compared with a snapshot.
    Compared(Box<Envelope<ProposalsReport>>),
    /// Nothing was ingested: every origin is `unknown`.
    #[serde(rename_all = "camelCase")]
    NoSnapshot {
        /// The version of the tool that computed the document.
        tool_version: String,
        /// The report.
        data: ProposalsReport,
    },
}

/// Why no status was printed.
#[derive(Debug, thiserror::Error)]
pub enum StatusError {
    /// The directory cannot be read.
    #[error(transparent)]
    Directory(#[from] DirectoryError),
    /// The snapshot cannot be read.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The threads of the analysis cannot be started.
    #[error(transparent)]
    Threads(#[from] rayon::ThreadPoolBuildError),
    /// The snapshot cannot be analysed.
    #[error(transparent)]
    Analysis(#[from] ProjectionError),
    /// The document cannot be written as JSON.
    #[error("the document cannot be written as JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// The output of the command for one directory.
///
/// # Errors
///
/// Fails when the directory, or a snapshot that is there or that was named, cannot be read. A
/// data directory in which nothing was ingested is no failure.
pub fn render(directory: &Path, args: &ProposalStatusArgs) -> Result<String, StatusError> {
    let stored = read_directory(directory)?;
    // The store is opened to read.
    let store = SnapshotStore::open(args.data_dir.resolve());
    let selected = match store.select(&args.snapshot.selector()) {
        Ok(selected) => Some(selected),
        Err(StoreError::NoLatest { .. }) => None,
        Err(error) => return Err(error.into()),
    };
    let document = match selected {
        Some(Selected { snapshot, .. }) => {
            let config = args.config();
            // The number of threads comes from here: the analysis reads no environment.
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(args.threads.resolve())
                .build()?;
            let analysis = Analysis::compute_in(&snapshot.content, &config, &pool)?;
            StatusDocument::Compared(Box::new(Envelope {
                tool_version: TOOL_VERSION.to_owned(),
                snapshot: SnapshotInfo::of(&snapshot),
                analysis: AnalysisInfo::with_labels(&config, &snapshot),
                data: report(&stored, Some((&snapshot, &analysis))),
            }))
        }
        None => StatusDocument::NoSnapshot {
            tool_version: TOOL_VERSION.to_owned(),
            data: report(&stored, None),
        },
    };
    Ok(match args.format {
        StatusFormat::Table => to_text(&table::document(&document)),
        StatusFormat::Json => serde_json::to_string_pretty(&document)? + "\n",
    })
}

/// Runs the command. `environment` is the value of `TARGET_PROPOSALS_DIR`.
pub(crate) fn run(
    args: &ProposalStatusArgs,
    environment: Option<&OsStr>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    // A stream that cannot be written leaves nothing to report it on.
    let Some(directory) = resolve_proposals_dir(args.directory.as_deref(), environment) else {
        let _ = writeln!(
            stderr,
            "error: no proposals directory: give one, or set {PROPOSALS_DIR_ENV}"
        );
        return ExitCode::from(EXIT_USAGE);
    };
    let rendered = match render(&directory, args) {
        Ok(rendered) => rendered,
        Err(error) => {
            let _ = writeln!(stderr, "error: proposal status failed: {error}");
            return ExitCode::from(EXIT_FAILURE);
        }
    };
    match stdout
        .write_all(rendered.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(EXIT_FAILURE),
    }
}
