//! The proposals directory: the stored proposals and their result files, read and never written
//! (`docs/explanation/decisions/0020-proposals-are-files.md`).
//!
//! The files are untrusted. At most [`MAX_FILES`] are read, each within the bound of the contract;
//! a file that cannot be read is listed with its reason and is never given as a proposal. No file
//! is opened but those directly in the directory: no path a file holds is followed, nor a link
//! that leads out of it.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use target_proposal::{
    Completeness, ExperimentResult, Proposal, RESULT_FILE_SUFFIX, ReadError, ResultReadError,
};

use super::ReportReason;

/// The most files of a directory that are read, proposals and results together: the first ones
/// in the order of their names.
pub const MAX_FILES: usize = 1_000;

/// What a proposals directory holds. Every file it reads is in one of the four lists, and the
/// same directory always gives the same lists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredProposals {
    /// The valid proposals, complete or not, sorted by id. No two have the same.
    pub proposals: Vec<StoredProposal>,
    /// The valid results, sorted by file name, whether their proposal is stored here or not.
    pub results: Vec<StoredResult>,
    /// The ids several files have, sorted. None of these files is among the proposals.
    pub duplicates: Vec<DuplicateId>,
    /// The files that give neither, sorted by name.
    pub unread: Vec<UnreadFile>,
}

/// A stored proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProposal {
    /// The name of its file.
    pub file: String,
    /// The document.
    pub proposal: Proposal,
    /// Its digest: which version of it this is.
    pub digest: String,
    /// Whether something is left for a person.
    pub completeness: Completeness,
}

/// A result file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredResult {
    /// The name of the file.
    pub file: String,
    /// The document. It names its proposal by id and digest.
    pub result: ExperimentResult,
}

/// An id that several files have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateId {
    /// The id.
    pub id: String,
    /// The files, sorted.
    pub files: Vec<String>,
}

/// A file that was not read, or that is not what its name says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadFile {
    /// The name of the file.
    pub file: String,
    /// Why. Never empty.
    pub reasons: Vec<ReportReason>,
}

/// The directory itself cannot be read.
#[derive(Debug, thiserror::Error)]
#[error("the proposals directory {}: {source}", path.display())]
pub struct DirectoryError {
    /// The directory.
    pub path: PathBuf,
    /// Why not.
    pub source: io::Error,
}

/// Reads the `.yaml` and `.json` files directly in a directory. Its subdirectories and every other
/// file are not looked at.
///
/// # Errors
///
/// Fails when the directory cannot be read. A file that cannot be is listed.
pub fn read_directory(directory: &Path) -> Result<StoredProposals, DirectoryError> {
    let failed = |source| DirectoryError {
        path: directory.to_path_buf(),
        source,
    };
    let root = fs::canonicalize(directory).map_err(failed)?;
    let mut names = Vec::new();
    for entry in fs::read_dir(&root).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name();
        let is_document = Path::new(&name)
            .extension()
            .is_some_and(|extension| extension == "yaml" || extension == "json");
        // A link to a directory is one of the files, and is listed.
        if is_document && !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            names.push(name);
        }
    }
    names.sort_unstable();

    let mut found = StoredProposals::default();
    let mut by_id: BTreeMap<String, Vec<StoredProposal>> = BTreeMap::new();
    for (index, name) in names.into_iter().enumerate() {
        let file = name.to_string_lossy().into_owned();
        let document = if index < MAX_FILES {
            read_file(&root, &name, &file)
        } else {
            Err(one(format!(
                "the file was not read: the directory holds more than {MAX_FILES} files"
            )))
        };
        match document {
            Ok(Document::Proposal(proposal)) => {
                let id = proposal.proposal.id.clone();
                by_id.entry(id).or_default().push(*proposal);
            }
            Ok(Document::Result(result)) => found.results.push(*result),
            Err(reasons) => found.unread.push(UnreadFile { file, reasons }),
        }
    }
    for (id, proposals) in by_id {
        if proposals.len() == 1 {
            found.proposals.extend(proposals);
        } else {
            found.duplicates.push(DuplicateId {
                id,
                files: proposals.into_iter().map(|stored| stored.file).collect(),
            });
        }
    }
    Ok(found)
}

enum Document {
    Proposal(Box<StoredProposal>),
    Result(Box<StoredResult>),
}

fn one(message: impl Into<String>) -> Vec<ReportReason> {
    vec![ReportReason {
        field: String::new(),
        message: message.into(),
    }]
}

/// One file, by what its name says it is.
fn read_file(root: &Path, name: &OsString, file: &str) -> Result<Document, Vec<ReportReason>> {
    if name.to_str().is_none() {
        return Err(one("the name of the file is not UTF-8"));
    }
    let failed = |error: io::Error| one(format!("the file cannot be read: {error}"));
    let path = fs::canonicalize(root.join(name)).map_err(failed)?;
    // A mounted ConfigMap is made of links that stay below its directory.
    if !path.starts_with(root) {
        return Err(one("the file is a link that leads out of the directory"));
    }
    // Asked before the file is opened: opening a pipe waits for a writer.
    if !fs::metadata(&path).map_err(failed)?.is_file() {
        return Err(one("the file is not a regular file"));
    }
    if file.ends_with(RESULT_FILE_SUFFIX) {
        read_result(&path, file).map(|result| Document::Result(Box::new(result)))
    } else {
        // By its own name: a link of a ConfigMap leads to a file of the same name.
        read_proposal(&path, file).map(|proposal| Document::Proposal(Box::new(proposal)))
    }
}

fn read_proposal(path: &Path, file: &str) -> Result<StoredProposal, Vec<ReportReason>> {
    let proposal = super::read(path)
        .map_err(one)?
        .map_err(|error| match error {
            ReadError::Invalid(reasons) => reported(reasons),
            error => one(error.to_string()),
        })?;
    let completeness = proposal.validate().map_err(reported)?;
    let digest = proposal.digest().map_err(|error| one(error.to_string()))?;
    Ok(StoredProposal {
        file: file.to_owned(),
        proposal,
        digest,
        completeness,
    })
}

/// A result whose name does not follow from what it holds was changed after it was written.
fn read_result(path: &Path, file: &str) -> Result<StoredResult, Vec<ReportReason>> {
    let text = super::read_text(path)
        .map_err(one)?
        .map_err(|error| one(error.to_string()))?;
    let result = ExperimentResult::from_yaml(&text).map_err(|error| match error {
        ResultReadError::Invalid(reasons) => reported(reasons),
        error @ ResultReadError::Unreadable(_) => one(error.to_string()),
    })?;
    let name = result.file_name().map_err(|error| one(error.to_string()))?;
    if name != file {
        return Err(one(
            "the name of the file does not follow from what it holds: a result is written by \
             `target result attach` and is not edited",
        ));
    }
    Ok(StoredResult {
        file: file.to_owned(),
        result,
    })
}

fn reported(reasons: Vec<target_proposal::Reason>) -> Vec<ReportReason> {
    reasons.into_iter().map(ReportReason::from).collect()
}
