//! What makes a readable document a valid proposal, and a valid proposal a complete one
//! (`docs/explanation/decisions/0026-contract-identity-and-resolution-section.md`).
//!
//! Everything here is a function of the document alone. The reasons are given whatever the order
//! of the fields in the file: the id, the hypothesis, the fault and the probes, then the facts and
//! their entries, up to the end of the list. None of them quotes a URL.

use std::collections::BTreeSet;

use crate::contract::{Probe, Proposal, WorkloadKind};
use crate::read::{Problem, Reason, Reasons, joined, shown};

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
    /// Fails when the document breaks a rule, with the reasons, at most [`crate::MAX_REASONS`] and
    /// one last entry when there are more.
    pub fn validate(&self) -> Result<Completeness, Vec<Reason>> {
        let mut invalid = Reasons::default();
        broken(
            self,
            &mut Judged {
                reasons: &mut invalid,
                fillers: None,
            },
        );
        if !invalid.is_empty() {
            return Err(invalid.given());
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
    /// Fails when the document is not valid or not complete, with the reasons.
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

/// The rules the document breaks.
fn broken(proposal: &Proposal, found: &mut Judged<'_>) {
    rules::broken(proposal, found);
    resolution::inconsistencies(proposal, found);
}

/// Adds the rules a document breaks beside the defects of its shape, which left `fillers`. A rule
/// that reads a value that was refused judged a filler: it says nothing.
pub(crate) fn judge_beside(proposal: &Proposal, fillers: &Fillers, reasons: &mut Reasons) {
    let mut found = Judged {
        reasons,
        fillers: Some(fillers),
    };
    broken(proposal, &mut found);
}

/// Where the rules that are broken go: a list with an end, past the ones that judged a filler.
struct Judged<'a> {
    reasons: &'a mut Reasons,
    fillers: Option<&'a Fillers>,
}

impl Judged<'_> {
    fn add(&mut self, field: impl Into<String>, problem: Problem) {
        let field = field.into();
        if self
            .fillers
            .is_none_or(|fillers| !fillers.explain(&field, &problem))
        {
            self.reasons.push(Reason { field, problem });
        }
    }

    /// Whether there are more reasons than are given: nothing more is worth judging.
    const fn is_done(&self) -> bool {
        self.reasons.is_full()
    }
}

/// The paths of the values that were refused, each replaced by a filler. What a reason asks of
/// them is answered once, or by looking up the path of its field: a document can have as many of
/// both as it has bytes.
pub(crate) struct Fillers {
    paths: BTreeSet<String>,
    of_the_id: bool,
    of_a_probe_name: bool,
    of_the_resolution: bool,
}

impl Fillers {
    pub(crate) fn of(refused: &Reasons) -> Self {
        // A field the contract does not define replaced nothing.
        let paths: BTreeSet<String> = refused
            .iter()
            .filter(|reason| !matches!(reason.problem, Problem::UnknownField { .. }))
            .map(|reason| reason.field.clone())
            .collect();
        let mut fillers = Self {
            of_the_id: false,
            of_a_probe_name: paths.iter().any(|path| {
                path.starts_with("validation.probes[")
                    && (path.ends_with(']') || path.ends_with(".name"))
            }),
            of_the_resolution: paths.iter().any(|path| path.starts_with("resolution")),
            paths,
        };
        fillers.of_the_id = [
            "origin.targetRef",
            "origin.labelId",
            "hypothesis.kind",
            "fault.kind",
        ]
        .into_iter()
        .any(|field| fillers.hold(field));
        fillers
    }

    /// Whether the value at `path`, or one it is in, is a filler.
    fn hold(&self, path: &str) -> bool {
        let above = path
            .match_indices(['.', '['])
            .filter_map(|(end, _)| path.get(..end));
        std::iter::once("")
            .chain(above)
            .chain([path])
            .any(|path| self.paths.contains(path))
    }

    /// Whether a rule says this of a field because it judged a filler.
    fn explain(&self, field: &str, problem: &Problem) -> bool {
        let judged_a_filler = match problem {
            Problem::WrongId { .. } => self.of_the_id,
            // Another fault has other parameters, and the interval is held to the duration.
            Problem::OutOfBounds { .. } if field.starts_with("fault.") => {
                self.hold("fault.kind")
                    || field == "fault.intervalSeconds" && self.hold("fault.durationSeconds")
            }
            Problem::RepeatedName => self.of_a_probe_name,
            Problem::NotAFact { .. } => self.hold("validation.probes"),
            Problem::NoEntry
            | Problem::SeveralEntries
            | Problem::ValueUnder(_)
            | Problem::NoValueUnder(_)
            | Problem::NotFollowing { .. } => self.of_the_resolution,
            _ => false,
        };
        judged_a_filler || self.hold(field)
    }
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

/// The most environments of the list of a proposal that a reason repeats.
const MOST_SHOWN: usize = 10;

/// The environment, when there is one and the proposal itself does not allow it.
fn environment_not_allowed(proposal: &Proposal) -> Option<Reason> {
    let environment = proposal.workload.environment.as_ref()?;
    let allowed = &proposal.safety.allowed_environments;
    (!allowed.contains(environment)).then(|| Reason {
        field: "workload.environment".to_owned(),
        problem: Problem::EnvironmentNotAllowed {
            environment: shown(environment),
            allowed: allowed
                .iter()
                .take(MOST_SHOWN)
                .map(|name| shown(name))
                .collect(),
            more: allowed.len().saturating_sub(MOST_SHOWN),
        },
    })
}
