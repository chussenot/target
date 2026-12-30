//! What the export takes of the proposals that are complete.

use target_proposal::{CompleteProposal, WorkloadKind};

use crate::refusal::{Refusal, UnsupportedParameter};
use crate::selector::refused_form;

/// A complete proposal the export takes: the only input of what renders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exportable {
    proposal: CompleteProposal,
}

impl Exportable {
    /// Judges a complete proposal.
    ///
    /// # Errors
    ///
    /// Fails when the workload is not a Deployment or its selector is not one `key=value`.
    pub fn new(proposal: CompleteProposal) -> Result<Self, Refusal> {
        let workload = proposal.workload();
        let mut unsupported = Vec::new();
        if workload.kind != WorkloadKind::Deployment {
            unsupported.push(UnsupportedParameter::Kind(workload.kind));
        }
        if let Some(form) = refused_form(&workload.selector) {
            unsupported.push(UnsupportedParameter::Selector(form));
        }
        if !unsupported.is_empty() {
            return Err(Refusal::UnsupportedParameter(unsupported));
        }
        Ok(Self { proposal })
    }

    /// The proposal.
    #[must_use]
    pub const fn proposal(&self) -> &CompleteProposal {
        &self.proposal
    }
}
