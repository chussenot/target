//! The draft: fixed templates filled with what the decision read. Nothing here reads the
//! graph, and no text comes from the catalog but refs and the annotations `resolution` copies.
//!
//! The defaults below are facts about the experiment, not about the world: they have no entry
//! in `resolution`, and a person reviews them with the file
//! (`docs/reference/experiment-proposals.md`).

use target_proposal::{
    ApiVersion, DocumentKind, ExecutionRequirements, Fault, FaultKind, FaultScope, Hypothesis,
    HypothesisKind, LabelEvidence, LitmusMode, Origin, Probe, ProbeMethod, Proposal, Recovery,
    Safety, Sample, Validation, proposal_id,
};

use super::decision::{Decision, DecisionError, DraftBasis, decide};
use super::origin::target_label;
use crate::TOOL_VERSION;
use crate::analysis::Analysis;
use crate::dossier::RUNTIME_REDUNDANCY;
use crate::dto::proposal::{Draft, DraftAnswer};
use crate::dto::targets::LabelId;
use crate::dto::{AnalysisInfo, Envelope, SnapshotInfo};
use crate::model::Snapshot;

/// The version of Litmus a draft asks for: the one the export writes for
/// (`docs/explanation/decisions/0022-operator-mode-litmus-3-33.md`).
pub const LITMUS_VERSION: &str = "3.33.0";

const FAULT_SECONDS: u16 = 30;
const ROUND_INTERVAL_SECONDS: u16 = 10;
const EXPECTED_STATUS: u16 = 200;
const REQUEST_TIMEOUT_SECONDS: u16 = 2;
const REQUEST_INTERVAL_SECONDS: u16 = 2;
/// One: a check that got no answer is not hidden by the next attempt
/// (`docs/explanation/decisions/0027-http-probes-get-only.md`).
const REQUEST_ATTEMPTS: u8 = 1;
const RECOVERY_SECONDS: u16 = 180;

/// The answer for `asked` as [`decide`] gives it, with the proposal of a draft written.
///
/// # Errors
///
/// Fails as [`decide`] does, and when a threshold is beyond what a proposal can hold.
pub fn answer(
    snapshot: &Snapshot,
    analysis: &Analysis,
    asked: &str,
    label: Option<LabelId>,
) -> Result<DraftAnswer, DecisionError> {
    let basis = match decide(snapshot, analysis, asked, label)? {
        Decision::Refusal(refusal) => return Ok(DraftAnswer::Refusal(refusal)),
        Decision::Draft(basis) => *basis,
    };
    let label = target_label(basis.origin.label_id);
    let other_labels: Vec<LabelId> = basis
        .other_labels
        .iter()
        .map(|&other| target_label(other))
        .collect();
    let proposal = proposal(basis, label, &other_labels);
    Ok(DraftAnswer::Draft(Box::new(Draft {
        label,
        other_labels,
        digest: proposal.digest()?,
        proposal,
    })))
}

/// [`answer`] with the snapshot and the analysis configuration it was made from: the JSON of
/// `target proposal draft`. The first-ingest time of the hints is there, never in the proposal.
///
/// # Errors
///
/// Fails as [`answer`] does.
pub fn report(
    snapshot: &Snapshot,
    analysis: &Analysis,
    asked: &str,
    label: Option<LabelId>,
) -> Result<Envelope<DraftAnswer>, DecisionError> {
    Ok(Envelope {
        tool_version: TOOL_VERSION.to_owned(),
        snapshot: SnapshotInfo::of(snapshot),
        analysis: AnalysisInfo::with_labels(analysis.config(), snapshot),
        data: answer(snapshot, analysis, asked, label)?,
    })
}

fn proposal(basis: DraftBasis, label: LabelId, other_labels: &[LabelId]) -> Proposal {
    let DraftBasis {
        origin,
        owner,
        observed_ref: observed,
        workload,
        probe_url,
        ..
    } = basis;
    let kind = HypothesisKind::ReplicaTolerance;
    let fault = Fault {
        kind: FaultKind::PodDelete,
        scope: FaultScope::OnePod {},
        duration_seconds: FAULT_SECONDS,
        interval_seconds: ROUND_INTERVAL_SECONDS,
    };
    let mut resolution = workload.resolution;
    resolution.push(probe_url);
    Proposal {
        api_version: ApiVersion::V1Alpha1,
        kind: DocumentKind::ResilienceExperimentProposal,
        id: proposal_id(&origin.target_ref, origin.label_id, kind, fault.kind),
        title: format!(
            "{} keeps answering while one of its pods is deleted ({})",
            name(&observed),
            label.display_text()
        ),
        description: description(&origin.target_ref, label, other_labels),
        owner,
        team: None,
        hypothesis: Hypothesis {
            kind,
            statement: statement(&origin, label, &observed),
            expected_behaviour: format!(
                "The probe on `{observed}` answers {EXPECTED_STATUS} from before the first \
                 deletion until the pods are running again."
            ),
            supported_by: vec![format!(
                "Every check of the probe on `{observed}` passed, from before the first deletion \
                 until the pods were running again."
            )],
            contradicted_by: vec![format!(
                "The probe on `{observed}` passed before the first deletion and failed after it."
            )],
        },
        origin,
        workload: workload.workload,
        fault,
        validation: Validation {
            probes: vec![Probe {
                name: name(&observed).to_owned(),
                observes: observed.clone(),
                method: ProbeMethod::Get,
                url: None,
                expected_status: EXPECTED_STATUS,
                timeout_seconds: REQUEST_TIMEOUT_SECONDS,
                interval_seconds: REQUEST_INTERVAL_SECONDS,
                attempts: REQUEST_ATTEMPTS,
            }],
            recovery: Recovery {
                within_seconds: RECOVERY_SECONDS,
            },
        },
        safety: Safety {
            approval_required: true,
            allowed_environments: Vec::new(),
            abort_conditions: vec![format!(
                "The probe on `{observed}` stops answering {EXPECTED_STATUS}."
            )],
            constraints: vec![
                "The workload runs at least two replicas: the catalog does not say how many."
                    .to_owned(),
            ],
            permissions: vec!["Delete pods in the namespace of the workload.".to_owned()],
        },
        execution_requirements: ExecutionRequirements {
            litmus_version: LITMUS_VERSION.to_owned(),
            litmus_mode: LitmusMode::Operator,
            cluster: vec![
                format!("The CRDs and the operator of Litmus {LITMUS_VERSION}."),
                "The service account named in the workload section.".to_owned(),
            ],
        },
        resolution,
    }
}

/// What a draft is, and the labels it is not for: in YAML the proposal is the whole answer.
fn description(target: &str, label: LabelId, other_labels: &[LabelId]) -> String {
    let mut text = format!(
        "Draft made by TARGET for `{target}` under the label {} (`{}`).",
        label.display_text(),
        label.id()
    );
    if !other_labels.is_empty() {
        let others: Vec<String> = other_labels
            .iter()
            .map(|other| format!("{} (`{}`)", other.display_text(), other.id()))
            .collect();
        text.push_str(" The target also carries ");
        text.push_str(&others.join(" and "));
        text.push_str(match other_labels {
            [_] => ", which gives another draft.",
            _ => ", each of which gives another draft.",
        });
    }
    text.push_str(
        " A person supplies every fact that `resolution` marks `inferred` or `missing`, and \
         checks those marked `declared`: they are as old as the first ingest of the snapshot.",
    );
    text
}

/// The hypothesis in words, why it is asked of this target, and what the catalog cannot say of
/// it.
fn statement(origin: &Origin, label: LabelId, observed: &str) -> String {
    let target = &origin.target_ref;
    let provider = if observed == target {
        String::new()
    } else {
        format!(" It is the only declared provider of `{target}`.")
    };
    format!(
        "`{observed}` keeps answering while one of its pods is deleted.{provider} `{target}` \
         carries the label {}: {}. The catalog does not say whether several pods run it: this \
         is the unknown `{RUNTIME_REDUNDANCY}` of the dossier.",
        label.display_text(),
        evidence(&origin.evidence)
    )
}

/// The evidence of a label in words, from its counts alone.
fn evidence(evidence: &LabelEvidence) -> String {
    match evidence {
        LabelEvidence::BlastRadius(evidence) => format!(
            "its blast radius is {}, an {}, with {} among the dependents",
            evidence.value,
            evidence.qualifier,
            spread(&evidence.systems, &evidence.owners)
        ),
        LabelEvidence::Rank(evidence) => format!(
            "its {} is {} over declared dependencies, rank {} of {}",
            evidence.metric, evidence.value, evidence.rank, evidence.population
        ),
        LabelEvidence::Transit(evidence) => format!(
            "its betweenness is {} over declared dependencies, rank {} of {}, with a fan-in of \
             {} and a fan-out of {}",
            evidence.betweenness,
            evidence.rank,
            evidence.population,
            evidence.fan_in,
            evidence.fan_out
        ),
        LabelEvidence::Sharing(evidence) => format!(
            "it has {}, with {} among them",
            counted(evidence.ids.total, "declared consumer"),
            spread(&evidence.systems, &evidence.owners)
        ),
    }
}

fn spread(systems: &Sample, owners: &Sample) -> String {
    format!(
        "{} and {}",
        counted(systems.total, "declared system"),
        counted(owners.total, "declared owner")
    )
}

fn counted(count: u64, what: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {what}{plural}")
}

/// The name in a ref.
fn name(entity_ref: &str) -> &str {
    entity_ref
        .rsplit_once('/')
        .map_or(entity_ref, |(_, name)| name)
}
