//! What makes a readable document a valid proposal, and a valid proposal a complete one
//! (`docs/explanation/decisions/0026-contract-identity-and-resolution-section.md`).
//!
//! Everything here is a function of the document alone. Every reason is given, whatever the
//! order of the fields in the file: the id, the hypothesis, the fault and the probes, then the
//! facts and their entries. None of them quotes a URL.

use crate::contract::{Probe, Proposal, WorkloadKind};
use crate::read::{Problem, Reason, joined, shown};

mod resolution;
mod rules;

pub use resolution::Rule;

/// Whether a valid proposal can be exported as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Completeness {
    /// Every fact is `declared` or `supplied`, a probe exists and the environment is allowed.
    Complete,
    /// The document is valid and something is left for a person: one reason for each defect.
    Incomplete(Vec<Reason>),
}

/// Why a proposal gives no [`CompleteProposal`]. Neither list is empty.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotComplete {
    /// The document breaks a rule.
    #[error("the document is not a valid proposal: {}", joined(.0))]
    Invalid(Vec<Reason>),
    /// The proposal is valid and incomplete.
    #[error("the proposal is incomplete: {}", joined(.0))]
    Incomplete(Vec<Reason>),
}

/// A valid and complete proposal: the only input of an adapter.
///
/// [`Proposal::into_complete`] is the only way to one, so whoever holds one knows that every
/// fact has a value that nobody guessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteProposal {
    proposal: Proposal,
    workload: CompleteWorkload,
}

/// The workload of a complete proposal: no fact is absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteWorkload {
    /// The environment the experiment is meant for.
    pub environment: String,
    /// The Kubernetes namespace.
    pub namespace: String,
    /// The kind of workload.
    pub kind: WorkloadKind,
    /// The label selector of the pods, as written.
    pub selector: String,
    /// The name of the service account the experiment runs as.
    pub service_account: String,
}

impl CompleteProposal {
    /// The document.
    #[must_use]
    pub const fn proposal(&self) -> &Proposal {
        &self.proposal
    }

    /// The facts about the workload.
    #[must_use]
    pub const fn workload(&self) -> &CompleteWorkload {
        &self.workload
    }

    /// The probes, each with its URL. There is at least one.
    pub fn probes(&self) -> impl Iterator<Item = (&Probe, &str)> {
        self.proposal
            .validation
            .probes
            .iter()
            .filter_map(|probe| probe.url.as_deref().map(|url| (probe, url)))
    }
}

impl Proposal {
    /// Judges a document that was read: whether it is valid, and whether it is complete.
    ///
    /// # Errors
    ///
    /// Fails when the document breaks a rule, with every reason.
    pub fn validate(&self) -> Result<Completeness, Vec<Reason>> {
        let invalid = broken(self);
        if !invalid.is_empty() {
            return Err(invalid);
        }
        let mut defects = resolution::unresolved(self);
        if self.validation.probes.is_empty() {
            defects.push(Reason {
                field: "validation.probes".to_owned(),
                problem: Problem::Nothing { what: "probe" },
            });
        }
        defects.extend(environment_not_allowed(self));
        Ok(if defects.is_empty() {
            Completeness::Complete
        } else {
            Completeness::Incomplete(defects)
        })
    }

    /// The proposal as an adapter takes it.
    ///
    /// # Errors
    ///
    /// Fails when the document is not valid or not complete, with every reason.
    pub fn into_complete(self) -> Result<CompleteProposal, NotComplete> {
        if let Completeness::Incomplete(defects) = self.validate().map_err(NotComplete::Invalid)? {
            return Err(NotComplete::Incomplete(defects));
        }
        match complete_workload(&self) {
            Some(workload) => Ok(CompleteProposal {
                proposal: self,
                workload,
            }),
            // Not reached: a complete proposal holds every value. It is a refusal all the
            // same, so that no change of the rules above can turn it into a guess.
            None => Err(NotComplete::Incomplete(vec![Reason {
                field: "workload".to_owned(),
                problem: Problem::MissingField,
            }])),
        }
    }
}

/// Every rule the document breaks.
fn broken(proposal: &Proposal) -> Vec<Reason> {
    let mut reasons = rules::broken(proposal);
    reasons.extend(resolution::inconsistencies(proposal));
    reasons
}

/// The rules a document breaks beside the defects of its shape, `refused`. A rule that reads a
/// value that was refused judged a filler: it says nothing.
pub(crate) fn judged_beside(proposal: &Proposal, refused: &[Reason]) -> Vec<Reason> {
    // A field the contract does not define replaced nothing.
    let fillers: Vec<&str> = refused
        .iter()
        .filter(|reason| !matches!(reason.problem, Problem::UnknownField { .. }))
        .map(|reason| reason.field.as_str())
        .collect();
    let is_filler = |field: &str| fillers.iter().any(|filler| is_in(field, filler));
    let mut reasons = broken(proposal);
    reasons.retain(|reason| {
        let judged_a_filler = match reason.problem {
            Problem::WrongId { .. } => [
                "origin.targetRef",
                "origin.labelId",
                "hypothesis.kind",
                "fault.kind",
            ]
            .into_iter()
            .any(is_filler),
            // Another fault has other parameters, and the interval is held to the duration.
            Problem::OutOfBounds { .. } if reason.field.starts_with("fault.") => {
                is_filler("fault.kind")
                    || reason.field == "fault.intervalSeconds" && is_filler("fault.durationSeconds")
            }
            Problem::RepeatedName => fillers.iter().any(|filler| {
                filler.starts_with("validation.probes[")
                    && (filler.ends_with(']') || filler.ends_with(".name"))
            }),
            Problem::NotAFact { .. } => is_filler("validation.probes"),
            Problem::NoEntry
            | Problem::SeveralEntries
            | Problem::ValueUnder(_)
            | Problem::NoValueUnder(_)
            | Problem::NotFollowing { .. } => fillers
                .iter()
                .any(|filler| filler.starts_with("resolution")),
            _ => false,
        };
        !judged_a_filler && !is_filler(&reason.field)
    });
    reasons
}

/// Whether `path` is `parent` or below it.
fn is_in(path: &str, parent: &str) -> bool {
    parent.is_empty()
        || path
            .strip_prefix(parent)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
}

fn complete_workload(proposal: &Proposal) -> Option<CompleteWorkload> {
    let workload = &proposal.workload;
    Some(CompleteWorkload {
        environment: workload.environment.clone()?,
        namespace: workload.namespace.clone()?,
        kind: workload.kind?,
        selector: workload.selector.clone()?,
        service_account: workload.service_account.clone()?,
    })
}

/// The environment, when there is one and the proposal itself does not allow it.
fn environment_not_allowed(proposal: &Proposal) -> Option<Reason> {
    let environment = proposal.workload.environment.as_ref()?;
    let allowed = &proposal.safety.allowed_environments;
    (!allowed.contains(environment)).then(|| Reason {
        field: "workload.environment".to_owned(),
        problem: Problem::EnvironmentNotAllowed {
            environment: shown(environment),
            allowed: allowed.iter().map(|name| shown(name)).collect(),
        },
    })
}
