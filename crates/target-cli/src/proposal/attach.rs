//! `target result attach`: turns the exported `ChaosResult` of a run somebody else executed into
//! one result file beside its proposal. What the file holds is decided by `target-litmus`; here
//! the files are read, and the result is written whole or not at all.
//!
//! No clock is read and no cluster is asked: the same files give the same result, name and bytes.

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand};
use target_litmus::{ExportedFile, RunRefusal, result_of_run};
use target_proposal::canonical_json::CanonicalJsonError;
use target_proposal::{
    ExperimentResult, MAX_DOCUMENT_BYTES, Proposal, ReadError, RunTime, WriteError,
};

use super::staging::{FileError, Staging, parent_of};
use super::status::workloads;
use crate::cli::EXIT_FAILURE;

/// The arguments of `target result`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ResultArgs {
    /// What to do with the result.
    #[command(subcommand)]
    pub command: ResultCommand,
}

/// The commands of `target result`.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum ResultCommand {
    /// Write the result file of one run beside its proposal.
    ///
    /// The run is one of the package `target proposal export` wrote for this version of the
    /// proposal, exported with `kubectl get chaosresult <engine>-pod-delete -o yaml`. A run of
    /// another proposal, of another version of this one, or one that is not finished is refused.
    ///
    /// The result keeps the verdict of Litmus and adds a reading: it supports the hypothesis,
    /// contradicts it, or is inconclusive. It says what was observed once, in one environment. It
    /// holds no URL of the exported file and changes no label.
    ///
    /// The files named are read, and one file is written: no snapshot, no data directory, no
    /// cluster, no clock. The same files give the same name and the same bytes, so attaching a run
    /// twice changes nothing.
    #[command(after_help = crate::cli::EXIT_STATUS_HELP)]
    Attach(ResultAttachArgs),
}

/// The arguments of `target result attach`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ResultAttachArgs {
    /// The proposal: read as JSON when its extension is `.json`, as YAML otherwise. The result
    /// is written in its directory. No file read may have more than 262,144 bytes
    #[arg(value_name = "PROPOSAL_FILE")]
    pub proposal: PathBuf,

    /// The exported ChaosResult: JSON when its extension is `.json`, YAML otherwise
    #[arg(long, value_name = "CHAOSRESULT_FILE")]
    pub from: PathBuf,

    /// The exported ChaosEngine of the same run: the only file that gives the time of the run.
    /// Without it, the result says the time is not known
    #[arg(long, value_name = "CHAOSENGINE_FILE")]
    pub engine: Option<PathBuf>,
}

/// Why no result was written.
#[derive(Debug, thiserror::Error)]
pub enum AttachError {
    /// The proposal file gives no text.
    #[error("the proposal: {0}")]
    ProposalFile(String),
    /// The proposal file is not a valid proposal.
    #[error("the proposal: {0}")]
    Proposal(ReadError),
    /// An exported file gives no text.
    #[error("{}: {why}", path.display())]
    Exported {
        /// The file.
        path: PathBuf,
        /// Why not.
        why: String,
    },
    /// The run gives no result of this proposal.
    #[error("{0}")]
    Refused(#[from] RunRefusal),
    /// The result has no name.
    #[error("the result has no digest: {0}")]
    Digest(#[from] CanonicalJsonError),
    /// The result cannot be written as YAML.
    #[error(transparent)]
    Yaml(#[from] WriteError),
    /// Nothing would read the result back.
    #[error(
        "the result would have {bytes} bytes, more than the {MAX_DOCUMENT_BYTES} that are read"
    )]
    TooLarge {
        /// Its size.
        bytes: usize,
    },
    /// Something else has the name of the result. It is kept.
    #[error("{} exists and is not this result: it is left as it is", .0.display())]
    Occupied(PathBuf),
    /// The filesystem refused an operation.
    #[error(transparent)]
    File(#[from] FileError),
}

/// What was attached: its text is the report of the command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attached {
    /// The result file.
    pub path: PathBuf,
    /// Whether it was there before, with the same bytes.
    pub already: bool,
    /// What it holds.
    pub result: ExperimentResult,
}

impl fmt::Display for Attached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let done = if self.already {
            "already attached"
        } else {
            "attached"
        };
        writeln!(f, "{done}: {}", self.path.display())?;
        writeln!(f, "reading: {}", self.result.reading.name())?;
        let workloads = workloads(self.result.workloads());
        writeln!(f, "Litmus selected: {workloads}")?;
        match &self.result.time {
            RunTime::ChaosEngine { at } => {
                writeln!(f, "time of the run: {at}, from the ChaosEngine\n")?;
            }
            RunTime::NotKnown {} => writeln!(f, "time of the run: not known\n")?,
        }
        for sentence in &self.result.explanation {
            writeln!(f, "{sentence}")?;
        }
        writeln!(f, "A result changes no label, no rank and no dossier.")
    }
}

/// Attaches the run `chaos_result` was exported from to the proposal of a file.
///
/// # Errors
///
/// Fails when a file cannot be read, the run is refused, or the result cannot be written. No file
/// is then written.
pub fn attach(
    proposal: &Path,
    chaos_result: &Path,
    chaos_engine: Option<&Path>,
) -> Result<Attached, AttachError> {
    let document = valid_proposal(proposal)?;
    let run = Exported::read(chaos_result)?;
    let engine = chaos_engine.map(Exported::read).transpose()?;
    let result = result_of_run(
        &document,
        run.as_file(),
        engine.as_ref().map(Exported::as_file),
    )?;
    let text = result.to_yaml()?;
    if text.len() > MAX_DOCUMENT_BYTES {
        return Err(AttachError::TooLarge { bytes: text.len() });
    }
    let path = parent_of(proposal).join(result.file_name()?);
    let already = !write_new(&path, &text)?;
    Ok(Attached {
        path,
        already,
        result,
    })
}

fn valid_proposal(path: &Path) -> Result<Proposal, AttachError> {
    let proposal = super::read(path)
        .map_err(AttachError::ProposalFile)?
        .map_err(AttachError::Proposal)?;
    match proposal.validate() {
        // An incomplete proposal has no package. The engine name says so: no run has it.
        Ok(_) => Ok(proposal),
        Err(reasons) => Err(AttachError::Proposal(ReadError::Invalid(reasons))),
    }
}

/// An exported file, with the name it had where the command ran.
struct Exported {
    name: String,
    text: String,
}

impl Exported {
    fn read(path: &Path) -> Result<Self, AttachError> {
        let failed = |why: String| AttachError::Exported {
            path: path.to_path_buf(),
            why,
        };
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| failed("the file has no name in UTF-8".to_owned()))?;
        let text = super::read_text(path)
            .map_err(failed)?
            .map_err(|error| failed(error.to_string()))?;
        Ok(Self {
            name: name.to_owned(),
            text,
        })
    }

    fn as_file(&self) -> ExportedFile<'_> {
        ExportedFile {
            name: &self.name,
            text: &self.text,
        }
    }
}

/// Writes a new file whole. Says whether it wrote it: not when it was there with the same bytes.
fn write_new(path: &Path, text: &str) -> Result<bool, AttachError> {
    if fs::symlink_metadata(path).is_err() && Staging::beside(path)?.become_file(path, text)? {
        return Ok(true);
    }
    match super::read_text(path) {
        Ok(Ok(found)) if found == text => Ok(false),
        _ => Err(AttachError::Occupied(path.to_path_buf())),
    }
}

/// Runs the command.
pub(crate) fn run(
    args: &ResultAttachArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    match attach(&args.proposal, &args.from, args.engine.as_deref()) {
        // The result is in place, whatever becomes of the report.
        Ok(attached) => match write!(stdout, "{attached}").and_then(|()| stdout.flush()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(EXIT_FAILURE),
        },
        Err(error) => {
            // A stream that cannot be written leaves nothing to report it on.
            let _ = writeln!(
                stderr,
                "error: result attach failed, nothing was written: {error}"
            );
            ExitCode::from(EXIT_FAILURE)
        }
    }
}
