//! Why a proposal is not exported: a stable reason id, and the reason in words. A refusal
//! never quotes a URL.

use target_proposal::{Problem, ReadError, Reason, WorkloadKind};

use crate::LITMUS_VERSION;
use crate::selector::SelectorForm;

/// The field of a document that names its fault.
const FAULT_KIND: &str = "fault.kind";

/// The longest text of a document a refusal shows.
const LONGEST_SHOWN: usize = 64;

/// Why a proposal gives no package. No list is empty.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The file is too large or is not one YAML or JSON document.
    #[error("{0}")]
    Unreadable(ReadError),
    /// The document is not a valid proposal.
    #[error("the document is not a valid proposal: {}", joined(.0))]
    Invalid(Vec<Reason>),
    /// The proposal is valid, and something is left for a person.
    #[error("the proposal is incomplete: {}", joined(.0))]
    Incomplete(Vec<Reason>),
    /// The proposal asks for a fault TARGET does not know. The contract does not read such a
    /// document, whatever else it holds: what is wrong is the fault.
    #[error("the fault `{found}` is not supported: the export takes `pod-delete` only")]
    UnsupportedFault {
        /// The fault asked for, on one line and cut when long.
        found: String,
    },
    /// The proposal asks for something the contract accepts and the export does not.
    #[error("the export does not take what the proposal asks for: {}", joined(.0))]
    UnsupportedParameter(Vec<UnsupportedParameter>),
    /// The environment is not on the list of whoever exports. What that list holds is not said.
    #[error(
        "the environment `{environment}` is not allowed by whoever exports: their list {}",
        if *list_is_empty { "is empty" } else { "does not hold it" }
    )]
    EnvironmentNotAllowed {
        /// The environment, on one line and cut when long.
        environment: String,
        /// Whether the list allows nothing at all, as it does by default.
        list_is_empty: bool,
    },
    /// The proposal is for another Litmus.
    #[error(
        "the proposal asks for Litmus `{asked}`, and the export is for Litmus {LITMUS_VERSION}"
    )]
    LitmusVersionMismatch {
        /// The version asked for, on one line and cut when long.
        asked: String,
    },
}

impl From<ReadError> for Refusal {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::Invalid(reasons) => {
                let fault = reasons.iter().find_map(|reason| match &reason.problem {
                    Problem::UnknownValue { found, .. } if reason.field == FAULT_KIND => {
                        Some(found.clone())
                    }
                    _ => None,
                });
                match fault {
                    Some(found) => Self::UnsupportedFault { found },
                    None => Self::Invalid(reasons),
                }
            }
            ReadError::TooLarge { .. } | ReadError::Unreadable(_) => Self::Unreadable(error),
        }
    }
}

impl Refusal {
    /// The stable id of the reason.
    #[must_use]
    pub const fn id(&self) -> &'static str {
        match self {
            Self::Unreadable(_) | Self::Invalid(_) => "invalid",
            Self::Incomplete(_) => "incomplete",
            Self::UnsupportedFault { .. } => "unsupported-fault",
            Self::UnsupportedParameter(_) => "unsupported-parameter",
            Self::EnvironmentNotAllowed { .. } => "environment-not-allowed",
            Self::LitmusVersionMismatch { .. } => "litmus-version-mismatch",
        }
    }
}

/// A value the contract accepts and the export does not.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnsupportedParameter {
    /// The workload is not a Deployment.
    #[error("`workload.kind` is `{}`, and the export takes `deployment` only", kind_name(*.0))]
    Kind(WorkloadKind),
    /// The namespace is not a name Kubernetes takes. The README of a package writes it in
    /// commands, where another text could be read as something else.
    #[error(
        "`workload.namespace` is `{found}`: the export takes the name of a namespace, at most \
         63 lower-case letters, digits and `-`, with no `-` at an end"
    )]
    Namespace {
        /// The text found, on one line and cut when long.
        found: String,
    },
    /// The selector is not one `key=value`.
    #[error("`workload.selector` is {0}: the export takes `key=value` only")]
    Selector(SelectorForm),
    /// The service account is not a name Kubernetes takes: the engine would name an account no
    /// cluster can hold.
    #[error(
        "`workload.serviceAccount` is `{found}`: the export takes the name of a service account, \
         at most 253 lower-case letters, digits, `-` and `.`, each part between two dots starting \
         and ending with a letter or a digit"
    )]
    ServiceAccount {
        /// The text found, on one line and cut when long.
        found: String,
    },
}

/// The kind as a document writes it.
const fn kind_name(kind: WorkloadKind) -> &'static str {
    match kind {
        WorkloadKind::Deployment => "deployment",
        WorkloadKind::StatefulSet => "statefulset",
        WorkloadKind::DaemonSet => "daemonset",
    }
}

/// Text of a document as a refusal shows it: on one line, and cut when long.
pub(crate) fn shown(text: &str) -> String {
    let mut shown: String = text
        .chars()
        .take(LONGEST_SHOWN)
        .flat_map(char::escape_debug)
        .collect();
    if text.chars().nth(LONGEST_SHOWN).is_some() {
        shown.push('…');
    }
    shown
}

fn joined(reasons: &[impl ToString]) -> String {
    let reasons: Vec<String> = reasons.iter().map(ToString::to_string).collect();
    reasons.join("; ")
}
