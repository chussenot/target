//! The reading of a run, from its verdict and the roles of its probes: the table of
//! `docs/explanation/decisions/0025-results-come-in-by-file.md`.
//!
//! It never claims more than was observed. What the table does not name is inconclusive.

use std::collections::BTreeMap;

use target_proposal::{MAX_RUN_WORKLOADS, ProbeOutcomeRole, Proposal, Reading};

use super::exported::ChaosResult;
use super::{AWAITED, ProbeRole};

/// The verdicts of a run a reading is made from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Pass,
    Fail,
    Stopped,
    Error,
}

impl Verdict {
    fn read(text: &str) -> Option<Self> {
        Some(match text {
            "Pass" => Self::Pass,
            "Fail" => Self::Fail,
            "Stopped" => Self::Stopped,
            "Error" => Self::Error,
            _ => return None,
        })
    }
}

/// The verdicts of a probe a reading is made from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProbeVerdict {
    Passed,
    Failed,
    NotRun,
}

impl ProbeVerdict {
    fn read(text: &str) -> Option<Self> {
        Some(match text {
            "Passed" => Self::Passed,
            "Failed" => Self::Failed,
            "N/A" => Self::NotRun,
            _ => return None,
        })
    }
}

/// The probes of the package of a proposal: each name of Litmus, with its role and the name of
/// the probe of the proposal.
pub(super) struct Package<'a>(BTreeMap<String, (ProbeRole, &'a str)>);

impl<'a> Package<'a> {
    pub(super) fn of(proposal: &'a Proposal) -> Self {
        let probes = &proposal.validation.probes;
        let named = ProbeRole::ALL.into_iter().flat_map(|role| {
            probes
                .iter()
                .map(move |probe| (role.litmus_name(&probe.name), (role, probe.name.as_str())))
        });
        Self(named.collect())
    }

    /// What a probe of a run was for, when the package has it.
    pub(super) fn role(&self, litmus_name: &str) -> ProbeOutcomeRole {
        match self.0.get(litmus_name) {
            Some((ProbeRole::Precondition, _)) => ProbeOutcomeRole::Precondition,
            Some((ProbeRole::Hypothesis, _)) => ProbeOutcomeRole::Hypothesis,
            None => ProbeOutcomeRole::Unknown,
        }
    }
}

/// A reading, and the sentences that say what it does and does not mean.
pub(super) struct Judged {
    pub(super) reading: Reading,
    pub(super) explanation: Vec<String>,
}

const OBSERVED_ONCE: &str = "It was observed once, in one environment.";
const ORDER_NOT_SHOWN: &str = "The ChaosResult does not show whether the hypothesis probe failed \
                               before or after the first deletion.";
const PODS_NOT_SHOWN: &str = "The file does not show how many pods served the target, nor a check \
                              that was missed or passed at a later attempt: one pod replaced in \
                              time gives the same result.";
const WORKLOADS_TO_CHECK: &str = "A person has to check that the workloads Litmus says it selected are \
                                the one of the proposal: its selector gives no name to compare \
                                with.";
const MORE_WORKLOADS: &str = "Litmus says it selected more workloads than the 20 listed.";
const ENDED_WITH_AN_ERROR: &str = "The experiment itself ended with an error.";
const NOTHING_DELETED: &str = "Nothing was deleted: the ChaosResult names no target.";

pub(super) fn judge(run: &ChaosResult, package: &Package<'_>) -> Judged {
    let (reading, why) = read(run, package);
    let outcome = match reading {
        Reading::Supports => "supports the hypothesis",
        Reading::Contradicts => "contradicts the hypothesis",
        Reading::Inconclusive => "is inconclusive for the hypothesis",
    };
    let mut explanation = vec![format!("The outcome {outcome}. {OBSERVED_ONCE}")];
    explanation.extend(why.map(ToOwned::to_owned));
    if !run.workloads.is_empty() {
        explanation.push(WORKLOADS_TO_CHECK.to_owned());
    }
    if run.workloads.len() > MAX_RUN_WORKLOADS {
        explanation.push(MORE_WORKLOADS.to_owned());
    }
    match reading {
        Reading::Supports => explanation.push(PODS_NOT_SHOWN.to_owned()),
        Reading::Contradicts => explanation.push(ORDER_NOT_SHOWN.to_owned()),
        Reading::Inconclusive => {}
    }
    if run.workloads.is_empty() {
        explanation.push(NOTHING_DELETED.to_owned());
    }
    Judged {
        reading,
        explanation,
    }
}

/// The reading, and why, unless the last sentences of [`judge`] say it.
fn read(run: &ChaosResult, package: &Package<'_>) -> (Reading, Option<&'static str>) {
    let inconclusive = |why| (Reading::Inconclusive, Some(why));
    // First: Litmus writes `Stopped` or `Fail` over the phase and the verdict of a run that ended
    // in an error with a failed probe, and nothing else says it (`updateResultAttributes` of litmus-go 3.33.0).
    if run.error_output.is_some() {
        return inconclusive(ENDED_WITH_AN_ERROR);
    }
    let Some(verdict) = Verdict::read(&run.verdict) else {
        return inconclusive("TARGET does not know the verdict Litmus gave.");
    };
    // A probe of the proposal to what its two probes gave. Nothing is read from a run whose probes
    // are not those of the package, each once.
    let mut given: BTreeMap<&str, [Option<ProbeVerdict>; 2]> = BTreeMap::new();
    let mut known = 0;
    for probe in &run.probes {
        let Some((role, name)) = package.0.get(&probe.name) else {
            return inconclusive("The run has a probe that the package does not have.");
        };
        let Some(verdict) = ProbeVerdict::read(&probe.verdict) else {
            return inconclusive(if probe.verdict == AWAITED {
                "A probe has no verdict yet."
            } else {
                "TARGET does not know the verdict Litmus gave for a probe."
            });
        };
        let [precondition, hypothesis] = given.entry(name).or_default();
        let place = match role {
            ProbeRole::Precondition => precondition,
            ProbeRole::Hypothesis => hypothesis,
        };
        if place.replace(verdict).is_some() {
            return inconclusive("The run gives a probe more than once.");
        }
        known += 1;
    }
    if known == 0 || known != package.0.len() {
        return inconclusive("The run does not give every probe of the package.");
    }

    let any = |verdict| {
        given
            .values()
            .flatten()
            .any(|found| *found == Some(verdict))
    };
    if verdict == Verdict::Error {
        return inconclusive(ENDED_WITH_AN_ERROR);
    }
    if given
        .values()
        .any(|[precondition, _]| *precondition == Some(ProbeVerdict::Failed))
    {
        return inconclusive(
            "A precondition failed: the target was not answering before the fault.",
        );
    }
    if run.workloads.is_empty() {
        return (Reading::Inconclusive, None);
    }
    let all_passed = !any(ProbeVerdict::Failed) && !any(ProbeVerdict::NotRun);
    let stopped_answering = given
        .values()
        .any(|probe| *probe == [Some(ProbeVerdict::Passed), Some(ProbeVerdict::Failed)]);
    match verdict {
        Verdict::Pass if all_passed => (
            Reading::Supports,
            Some("Every probe passed, from before the first deletion to the end of the run."),
        ),
        Verdict::Fail | Verdict::Stopped if stopped_answering => (
            Reading::Contradicts,
            Some("A hypothesis probe failed during the run, after its precondition had passed."),
        ),
        Verdict::Stopped if !any(ProbeVerdict::Failed) => {
            inconclusive("The run was stopped, and no probe had failed.")
        }
        _ => inconclusive("The verdict and the probes are not a combination that TARGET reads."),
    }
}
