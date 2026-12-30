//! Why a proposal is not exported: a stable reason id, and the reason in words. A refusal
//! never quotes a URL.

use target_proposal::WorkloadKind;

use crate::selector::SelectorForm;

/// Why a proposal gives no package.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The proposal asks for something the export does not take. Never empty.
    #[error("the export does not take what the proposal asks for: {}", joined(.0))]
    UnsupportedParameter(Vec<UnsupportedParameter>),
}

impl Refusal {
    /// The stable id of the reason.
    #[must_use]
    pub const fn id(&self) -> &'static str {
        match self {
            Self::UnsupportedParameter(_) => "unsupported-parameter",
        }
    }
}

/// A value the contract accepts and the export does not.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnsupportedParameter {
    /// The workload is not a Deployment.
    #[error("`workload.kind` is `{}`, and the export takes `deployment` only", kind_name(*.0))]
    Kind(WorkloadKind),
    /// The selector is not one `key=value`.
    #[error("`workload.selector` is {0}: the export takes `key=value` only")]
    Selector(SelectorForm),
}

/// The kind as a document writes it.
const fn kind_name(kind: WorkloadKind) -> &'static str {
    match kind {
        WorkloadKind::Deployment => "deployment",
        WorkloadKind::StatefulSet => "statefulset",
        WorkloadKind::DaemonSet => "daemonset",
    }
}

fn joined(reasons: &[impl ToString]) -> String {
    let reasons: Vec<String> = reasons.iter().map(ToString::to_string).collect();
    reasons.join("; ")
}
