//! `target proposal`: reads a proposal file and says what the contract of `target-proposal`
//! says of it. A file is untrusted: no more of it is read than the contract takes, and no
//! output quotes a value but through the reasons of the contract, which quote no URL.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use serde::Serialize;
use target_proposal::{Completeness, MAX_DOCUMENT_BYTES, MAX_REASONS, Proposal, ReadError, Reason};

pub mod attach;
pub mod directory;
pub mod export;
mod staging;
pub mod status;

pub use staging::FileError;

/// Said of every valid proposal: the document only declares that an approval is asked for.
const NO_APPROVAL: &str = "TARGET records no approval: `safety.approvalRequired` is a \
                           declaration for whoever runs the experiment.";

/// What `target proposal validate` says of one file: the document of `--format json`. The text
/// format is rendered from it and from nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "verdict",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ValidationReport {
    /// The file is a valid proposal, complete or not.
    Valid {
        /// The id of the proposal.
        id: String,
        /// Its version: the SHA-256 of the canonical JSON of the document.
        digest: String,
        /// Whether something is left for a person.
        completeness: CompletenessName,
        /// Why it is incomplete. Empty when it is complete.
        reasons: Vec<ReportReason>,
        /// What the document declares.
        approval_required: bool,
        /// What TARGET does of it.
        approval: &'static str,
    },
    /// The file is a document, and no valid proposal.
    Invalid {
        /// The reasons. Never empty, and at most [`MAX_REASONS`] with one last entry when there are
        /// more.
        reasons: Vec<ReportReason>,
    },
    /// The file could not be read as one YAML or JSON document.
    Unreadable {
        /// The one reason.
        reasons: Vec<ReportReason>,
    },
}

/// Whether a valid proposal is complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum CompletenessName {
    /// It can be exported.
    Complete,
    /// Something is left for a person.
    Incomplete,
}

impl CompletenessName {
    /// The word a report writes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Incomplete => "incomplete",
        }
    }
}

/// A reason: a field, and a sentence that names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct ReportReason {
    /// The path of the field. Empty for the whole document.
    pub field: String,
    /// What is wrong, in words.
    pub message: String,
}

impl From<Reason> for ReportReason {
    fn from(reason: Reason) -> Self {
        Self {
            message: reason.to_string(),
            field: reason.field,
        }
    }
}

/// Validates one file: JSON when its extension is `json`, YAML otherwise.
#[must_use]
pub fn validate(path: &Path) -> ValidationReport {
    let proposal = match read(path) {
        Ok(Ok(proposal)) => proposal,
        Ok(Err(ReadError::Invalid(reasons))) => return invalid(reasons),
        Ok(Err(error)) => return unreadable(error.to_string()),
        Err(message) => return unreadable(message),
    };
    let (completeness, reasons) = match proposal.validate() {
        Ok(Completeness::Complete) => (CompletenessName::Complete, Vec::new()),
        Ok(Completeness::Incomplete(reasons)) => (CompletenessName::Incomplete, reasons),
        Err(reasons) => return invalid(reasons),
    };
    match proposal.digest() {
        Ok(digest) => ValidationReport::Valid {
            digest,
            completeness,
            reasons: reasons.into_iter().map(ReportReason::from).collect(),
            approval_required: proposal.safety.approval_required,
            approval: NO_APPROVAL,
            id: proposal.id,
        },
        // Not reached: the reader takes no number canonical JSON cannot write.
        Err(error) => unreadable(error.to_string()),
    }
}

fn invalid(reasons: Vec<Reason>) -> ValidationReport {
    ValidationReport::Invalid {
        reasons: reasons.into_iter().map(ReportReason::from).collect(),
    }
}

fn unreadable(message: String) -> ValidationReport {
    ValidationReport::Unreadable {
        reasons: vec![ReportReason {
            field: String::new(),
            message,
        }],
    }
}

/// The proposal of a file, or what the contract says of its text: JSON when its extension is
/// `json`, YAML otherwise. The outer error is of a file that gives no text.
fn read(path: &Path) -> Result<Result<Proposal, ReadError>, String> {
    let text = match read_text(path)? {
        Ok(text) => text,
        Err(error) => return Ok(Err(error)),
    };
    let is_json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    Ok(if is_json {
        Proposal::from_json(&text)
    } else {
        Proposal::from_yaml(&text)
    })
}

/// The text of a file. Of a file beyond the bound of the contract, one byte more than the bound
/// is read.
fn read_text(path: &Path) -> Result<Result<String, ReadError>, String> {
    let failed = |error: io::Error| format!("the file cannot be read: {error}");
    let file = File::open(path).map_err(failed)?;
    let size = file.metadata().map_err(failed)?.len();
    let mut bytes = Vec::new();
    file.take(MAX_DOCUMENT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() > MAX_DOCUMENT_BYTES {
        let bytes = usize::try_from(size).unwrap_or(usize::MAX).max(bytes.len());
        return Ok(Err(ReadError::TooLarge { bytes }));
    }
    String::from_utf8(bytes)
        .map(Ok)
        .map_err(|_| "the file is not UTF-8 text".to_owned())
}

impl ValidationReport {
    /// Why the command fails, on one line. `None` for a valid proposal, complete or not.
    #[must_use]
    pub fn failure(&self) -> Option<String> {
        match self {
            Self::Valid { .. } => None,
            Self::Invalid { reasons } => Some(format!(
                "the document is not a valid proposal, {}",
                counted(reasons)
            )),
            Self::Unreadable { reasons } => Some(
                reasons
                    .iter()
                    .map(|reason| reason.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
        }
    }

    /// The text format.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Valid {
                id,
                digest,
                completeness,
                reasons,
                approval,
                ..
            } => {
                let completeness = completeness.name();
                let mut text = format!("valid, {completeness}\nid:     {id}\ndigest: {digest}\n\n");
                if !reasons.is_empty() {
                    let _ = writeln!(text, "To complete it, {}:", counted(reasons));
                    text.push_str(&listed(reasons));
                    text.push('\n');
                }
                text.push_str(approval);
                text.push('\n');
                text
            }
            Self::Invalid { reasons } => format!("invalid\n\n{}", listed(reasons)),
            Self::Unreadable { reasons } => format!("unreadable\n\n{}", listed(reasons)),
        }
    }
}

fn counted(reasons: &[ReportReason]) -> String {
    match reasons.len() {
        1 => "1 reason".to_owned(),
        count if count > MAX_REASONS => format!("more than {MAX_REASONS} reasons"),
        count => format!("{count} reasons"),
    }
}

fn listed(reasons: &[ReportReason]) -> String {
    reasons.iter().fold(String::new(), |mut text, reason| {
        let _ = writeln!(text, "  - {}", reason.message);
        text
    })
}
