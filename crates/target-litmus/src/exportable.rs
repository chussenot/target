//! What the export takes: a complete proposal, for an environment that whoever exports allows.

use std::collections::BTreeSet;

use target_proposal::{CompleteProposal, NotComplete, Proposal, ReadError, WorkloadKind};

use crate::LITMUS_VERSION;
use crate::refusal::{Refusal, UnsupportedParameter, shown};
use crate::selector::refused_form;

/// What whoever exports decides, and no proposal can change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportConfiguration {
    /// The environments they allow, compared as text, exactly. Empty by default, and an empty
    /// list allows none.
    pub allowed_environments: BTreeSet<String>,
}

/// A proposal the export takes: the only input of what renders. It cannot be made for a
/// proposal that is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exportable {
    proposal: CompleteProposal,
}

impl Exportable {
    /// Judges what the reader gave for a proposal file, from its shape to its environment.
    ///
    /// # Errors
    ///
    /// Fails with one reason, the first that holds: the document, its completeness, then what
    /// [`Exportable::new`] refuses.
    pub fn from_document(
        document: Result<Proposal, ReadError>,
        configuration: &ExportConfiguration,
    ) -> Result<Self, Refusal> {
        let complete = document?.into_complete().map_err(|error| match error {
            NotComplete::Invalid(reasons) => Refusal::Invalid(reasons),
            NotComplete::Incomplete(reasons) => Refusal::Incomplete(reasons),
        })?;
        Self::new(complete, configuration)
    }

    /// Judges a complete proposal.
    ///
    /// # Errors
    ///
    /// Fails when the proposal asks for a parameter the export does not take, for an
    /// environment that whoever exports does not allow, or for another version of Litmus.
    pub fn new(
        proposal: CompleteProposal,
        configuration: &ExportConfiguration,
    ) -> Result<Self, Refusal> {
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
        let allowed = &configuration.allowed_environments;
        if !allowed.contains(&workload.environment) {
            return Err(Refusal::EnvironmentNotAllowed {
                environment: shown(&workload.environment),
                list_is_empty: allowed.is_empty(),
            });
        }
        let version = &proposal.proposal().execution_requirements.litmus_version;
        if version != LITMUS_VERSION {
            return Err(Refusal::LitmusVersionMismatch {
                asked: shown(version),
            });
        }
        Ok(Self { proposal })
    }

    /// The proposal.
    #[must_use]
    pub const fn proposal(&self) -> &CompleteProposal {
        &self.proposal
    }
}
