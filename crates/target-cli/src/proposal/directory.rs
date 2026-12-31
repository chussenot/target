//! The proposals directory: the stored proposals and their result files, read and never written
//! (`docs/explanation/decisions/0020-proposals-are-files.md`).
//!
//! The files are untrusted. At most [`MAX_FILES`] are read, each within the bound of the contract
//! and all of them within [`MAX_CONTENT_BYTES`], in the order of their names;
//! a file that cannot be read is listed with its reason and is never given as a proposal. No file
//! is opened but those directly in the directory: no path a file holds is followed, nor a link
//! that leads out of it.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use target_proposal::{
    Completeness, ExperimentResult, MAX_DOCUMENT_BYTES, Proposal, RESULT_FILE_SUFFIX, ReadError,
    ResultReadError,
};

use super::ReportReason;

/// The most files of a directory that are read, proposals and results together: the first ones
/// in the order of their names.
pub const MAX_FILES: usize = 1_000;

/// The most bytes of file content read for one directory. The first file that does not fit in what
/// is left is not opened, nor is any after it, whatever its size.
pub const MAX_CONTENT_BYTES: u64 = 16 * 1024 * 1024;

/// The most files beyond one of the two bounds that are listed by name. One more entry stands for
/// the others.
pub const MAX_LEFT_LISTED: usize = 1_000;

/// The most reasons listed for one unread file. When it has more, one last entry says so.
pub const MAX_UNREAD_REASONS: usize = 10;

/// The most bytes the reasons of the unread files take together, fields and messages. The first
/// file whose reasons do not fit in what is left, and every one after it, is given a fixed one.
pub const MAX_REASON_BYTES: usize = 1024 * 1024;

/// What a proposals directory holds. Every file it reads is in one of the four lists, as is
/// each it leaves aside up to [`MAX_LEFT_LISTED`], and the same directory always gives the same lists.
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
    // The first names alone are kept: how many a directory holds has no bound.
    let mut names = BTreeSet::new();
    let mut beyond = 0_usize;
    for entry in fs::read_dir(&root).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name();
        let is_document = Path::new(&name)
            .extension()
            .is_some_and(|extension| extension == "yaml" || extension == "json");
        // A link to a directory is one of the files, and is listed.
        if is_document && !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            names.insert(name);
            if names.len() > MAX_FILES + MAX_LEFT_LISTED + 1 {
                names.pop_last();
                beyond += 1;
            }
        }
    }

    let mut found = StoredProposals::default();
    let mut by_id: BTreeMap<String, Vec<StoredProposal>> = BTreeMap::new();
    // What is left to read, until a file does not fit in it.
    let mut left = Some(MAX_CONTENT_BYTES);
    let mut left_aside = Vec::new();
    for (index, name) in names.into_iter().enumerate() {
        let file = name.to_string_lossy().into_owned();
        let bound = if index >= MAX_FILES {
            Some(Bound::Files)
        } else if left.is_none() {
            Some(Bound::Content)
        } else {
            None
        };
        if let Some(bound) = bound {
            left_aside.push((file, bound));
            continue;
        }
        let document = match regular_file(&root, &name) {
            Ok((path, size)) => {
                left = left.and_then(|left| left.checked_sub(size));
                if left.is_none() {
                    left_aside.push((file, Bound::Content));
                    continue;
                }
                read_file(&path, &file)
            }
            Err(reasons) => Err(reasons),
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
    // Before what was left aside, whose reasons are short and in a bounded number.
    shorten(&mut found.unread);
    beyond += left_aside.len().saturating_sub(MAX_LEFT_LISTED + 1);
    for (index, (file, bound)) in left_aside.into_iter().take(MAX_LEFT_LISTED + 1).enumerate() {
        let others = if index == MAX_LEFT_LISTED { beyond } else { 0 };
        found.unread.push(UnreadFile {
            file,
            reasons: one(bound.reason(others)),
        });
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

/// The bound of a directory that leaves a file aside.
enum Bound {
    Files,
    Content,
}

impl Bound {
    /// Why a file was not read, and with it how many files after it that are not listed.
    fn reason(&self, others: usize) -> String {
        let why = match self {
            Self::Files => format!("the directory holds more than {MAX_FILES} files"),
            Self::Content => format!(
                "at most {} MiB of the files of a directory are read, in the order of their names",
                MAX_CONTENT_BYTES / (1024 * 1024)
            ),
        };
        let after = match others {
            0 => String::new(),
            1 => ", nor was the one after it, which is not listed".to_owned(),
            others => format!(", nor were the {others} after it, which are not listed"),
        };
        format!("the file was not read{after}: {why}")
    }
}

/// Keeps the reasons of the first files, as many as [`MAX_REASON_BYTES`] takes.
fn shorten(unread: &mut [UnreadFile]) {
    let mut left = Some(MAX_REASON_BYTES);
    for file in unread {
        let size: usize = file
            .reasons
            .iter()
            .map(|reason| reason.field.len() + reason.message.len())
            .sum();
        left = left.and_then(|left| left.checked_sub(size));
        if left.is_none() {
            file.reasons = one(REASONS_LEFT_OUT);
        }
    }
}

const REASONS_LEFT_OUT: &str = "the file could not be read, and its reasons are not listed: those \
                                of the files before it fill the list. `target proposal validate` \
                                gives the reasons of one proposal";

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

/// Where a file is, and how many bytes reading it takes. Nothing is opened.
fn regular_file(root: &Path, name: &OsString) -> Result<(PathBuf, u64), Vec<ReportReason>> {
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
    let metadata = fs::metadata(&path).map_err(failed)?;
    if !metadata.is_file() {
        return Err(one("the file is not a regular file"));
    }
    // One byte beyond the bound of a file is read, to know that it is too large.
    let size = metadata.len().min(MAX_DOCUMENT_BYTES as u64 + 1);
    Ok((path, size))
}

/// One file, by what its name says it is.
fn read_file(path: &Path, file: &str) -> Result<Document, Vec<ReportReason>> {
    if file.ends_with(RESULT_FILE_SUFFIX) {
        read_result(path, file).map(|result| Document::Result(Box::new(result)))
    } else {
        // By its own name: a link of a ConfigMap leads to a file of the same name.
        read_proposal(path, file).map(|proposal| Document::Proposal(Box::new(proposal)))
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
    let more = reasons.len() > MAX_UNREAD_REASONS;
    let mut listed: Vec<ReportReason> = reasons
        .into_iter()
        .take(MAX_UNREAD_REASONS)
        .map(ReportReason::from)
        .collect();
    if more {
        listed.extend(one(format!(
            "the document has more defects than the {MAX_UNREAD_REASONS} reasons listed here: \
             correct these, then read the directory again"
        )));
    }
    listed
}
