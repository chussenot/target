//! The rendering of the `ChaosEngine`: stopped, in one namespace, with every value that decides
//! what is deleted written out
//! (`docs/explanation/decisions/0023-inert-export-without-owner-opt-in.md`).

use std::collections::{BTreeMap, BTreeSet};

use serde_saphyr::ser_options;
use target_proposal::canonical_json::CanonicalJsonError;
use target_proposal::{CompleteProposal, Fault, FaultScope};

use crate::exportable::Exportable;
use crate::probe_role::ProbeRole;
use crate::{LITMUS_VERSION, TOOL_VERSION};

mod manifest;

use manifest::{
    ApiVersion, AppInfo, AppKind, ChaosEngine, Components, EngineState, ExpectedResponse,
    Experiment, ExperimentName, ExperimentSpec, HttpInputs, HttpMethod, JobCleanUpPolicy, Kind,
    Metadata, Probe, ProbeMode, ProbeType, RunProperties, Spec, StatusCheckTimeouts, Text, Tunable,
    Variable,
};

/// The characters of the digest a name and a label hold.
pub(crate) const DIGEST_PREFIX: usize = 12;

/// The seconds between two looks at the pods while Litmus waits for them.
const STATUS_CHECK_DELAY_SECONDS: u16 = 2;

/// A file of the package could not be written. No proposal that was read is known to cause it.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The proposal has no digest.
    #[error("the proposal has no digest: {0}")]
    Digest(#[from] CanonicalJsonError),
    /// The YAML writer refused the manifest.
    #[error("the ChaosEngine cannot be written as YAML: {0}")]
    Yaml(String),
    /// The JSON writer refused the manifest of the package.
    #[error("package.json cannot be written: {0}")]
    Json(String),
}

impl Exportable {
    /// The name of the engine: the id of the proposal and the first characters of its digest,
    /// so that a result is bound to one version. At most 48 characters.
    ///
    /// # Errors
    ///
    /// Fails when the proposal has no digest.
    pub fn engine_name(&self) -> Result<String, RenderError> {
        let proposal = self.proposal().proposal();
        Ok(engine_name(&proposal.id, &proposal.digest()?))
    }

    /// The `ChaosEngine`, as YAML with a final line feed: the same proposal always gives the
    /// same bytes.
    ///
    /// # Errors
    ///
    /// Fails when the proposal has no digest or the YAML writer refuses the manifest.
    pub fn chaos_engine(&self) -> Result<String, RenderError> {
        let digest = self.proposal().proposal().digest()?;
        // One line for each text, however long, and never a block scalar.
        let options = ser_options! { folded_wrap_chars: usize::MAX, prefer_block_scalars: false };
        serde_saphyr::to_string_with_options(&self.engine(&digest), options)
            .map_err(|error| RenderError::Yaml(error.to_string()))
    }

    fn engine(&self, digest: &str) -> ChaosEngine {
        let complete = self.proposal();
        let proposal = complete.proposal();
        let workload = complete.workload();
        ChaosEngine {
            api_version: ApiVersion::V1Alpha1,
            kind: Kind::ChaosEngine,
            metadata: Metadata {
                name: text(engine_name(&proposal.id, digest)),
                namespace: text(&workload.namespace),
                labels: self.labels(digest),
                annotations: self.annotations(digest),
            },
            spec: Spec {
                engine_state: EngineState::Stop,
                appinfo: AppInfo {
                    appns: text(&workload.namespace),
                    applabel: text(&workload.selector),
                    // The only kind an `Exportable` has.
                    appkind: AppKind::Deployment,
                },
                chaos_service_account: text(&workload.service_account),
                job_clean_up_policy: JobCleanUpPolicy::Retain,
                experiments: [Experiment {
                    name: ExperimentName::PodDelete,
                    spec: ExperimentSpec {
                        components: Components {
                            status_check_timeouts: StatusCheckTimeouts {
                                delay: STATUS_CHECK_DELAY_SECONDS,
                                timeout: proposal.validation.recovery.within_seconds,
                            },
                            env: tunables(&proposal.fault),
                        },
                        probe: probes(complete),
                    },
                }],
            },
        }
    }

    /// Short values only: a label holds at most 63 characters and no `:`.
    fn labels(&self, digest: &str) -> BTreeMap<&'static str, Text> {
        BTreeMap::from([
            (
                "target.internal/proposal-id",
                text(&self.proposal().proposal().id),
            ),
            (
                "target.internal/proposal-digest",
                text(digest_prefix(digest)),
            ),
            ("target.internal/tool-version", text(TOOL_VERSION)),
            ("target.internal/litmus-version", text(LITMUS_VERSION)),
        ])
    }

    fn annotations(&self, digest: &str) -> BTreeMap<&'static str, Text> {
        let complete = self.proposal();
        let proposal = complete.proposal();
        let observed: BTreeSet<&str> = proposal
            .validation
            .probes
            .iter()
            .map(|probe| probe.observes.as_str())
            .collect();
        let observed: Vec<&str> = observed.into_iter().collect();
        BTreeMap::from([
            (
                "target.internal/environment",
                text(&complete.workload().environment),
            ),
            ("target.internal/digest", text(digest)),
            (
                "target.internal/target-ref",
                text(&proposal.origin.target_ref),
            ),
            ("target.internal/observed-refs", text(observed.join(","))),
            (
                "target.internal/snapshot-id",
                text(&proposal.origin.snapshot_id),
            ),
        ])
    }
}

pub(crate) fn engine_name(id: &str, digest: &str) -> String {
    format!("{id}-{}", digest_prefix(digest))
}

/// A digest is hexadecimal: a byte is a character.
pub(crate) fn digest_prefix(digest: &str) -> &str {
    digest.get(..DIGEST_PREFIX).unwrap_or(digest)
}

/// Every tunable that decides what is deleted, how and for how long: the installed
/// `ChaosExperiment` and the code of the fault have different defaults.
fn tunables(fault: &Fault) -> Vec<Variable> {
    let percent = match fault.scope {
        // Litmus deletes one pod when the share is zero.
        FaultScope::OnePod {} => 0,
        FaultScope::Percent { percent } => percent,
    };
    [
        (
            Tunable::TotalChaosDuration,
            fault.duration_seconds.to_string(),
        ),
        (Tunable::ChaosInterval, fault.interval_seconds.to_string()),
        (Tunable::Force, "false".to_owned()),
        (Tunable::PodsAffectedPerc, percent.to_string()),
        (Tunable::Sequence, "parallel".to_owned()),
        (Tunable::RampTime, "0".to_owned()),
        (Tunable::Randomness, "false".to_owned()),
        (Tunable::PodTerminationOrder, "random".to_owned()),
        (Tunable::DefaultHealthCheck, "true".to_owned()),
    ]
    .into_iter()
    .map(|(name, value)| Variable {
        name,
        value: text(value),
    })
    .collect()
}

/// Two Litmus probes for each probe of the proposal, on its URL: the precondition, then the
/// hypothesis (`docs/explanation/decisions/0027-http-probes-get-only.md`).
///
/// Every precondition is before any hypothesis probe. Litmus starts the probes in the order of
/// the list, so in the order of the proposal the first hypothesis probe would already run, and
/// could fail, while the precondition of the second is checked
/// (`docs/explanation/studies/litmus-confirmations.md`, `pair-before-two`).
fn probes(complete: &CompleteProposal) -> Vec<Probe> {
    [ProbeRole::Precondition, ProbeRole::Hypothesis]
        .into_iter()
        .flat_map(|role| {
            complete
                .probes()
                .map(move |(probe, url)| litmus_probe(role, probe, url))
        })
        .collect()
}

fn litmus_probe(role: ProbeRole, probe: &target_proposal::Probe, url: &str) -> Probe {
    let interval = seconds(probe.interval_seconds);
    let (mode, probe_polling_interval) = match role {
        ProbeRole::Precondition => (ProbeMode::StartOfTest, None),
        ProbeRole::Hypothesis => (ProbeMode::Continuous, Some(interval.clone())),
    };
    Probe {
        name: text(role.litmus_name(&probe.name)),
        kind: ProbeType::HttpProbe,
        mode,
        inputs: HttpInputs {
            url: text(url),
            insecure_skip_verify: false,
            method: HttpMethod {
                get: ExpectedResponse {
                    criteria: text("=="),
                    response_code: text(probe.expected_status.to_string()),
                },
            },
        },
        run_properties: RunProperties {
            probe_timeout: seconds(probe.timeout_seconds),
            interval,
            attempt: probe.attempts,
            probe_polling_interval,
            stop_on_failure: true,
        },
    }
}

/// A duration as Go writes it.
fn seconds(seconds: u16) -> Text {
    text(format!("{seconds}s"))
}

fn text(value: impl Into<String>) -> Text {
    serde_saphyr::DoubleQuoted(value.into())
}
