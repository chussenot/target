//! The `ChaosEngine` of `litmuschaos.io/v1alpha1`, as far as the export writes one.
//!
//! These types are closed, and that is a safety property: the CRD accepts any field directly
//! under `spec` and under `components`, so nothing but these types keeps out a field Litmus
//! 3.33.0 ignores or one that widens a run
//! (`docs/explanation/decisions/0023-inert-export-without-owner-opt-in.md`). A value the export
//! never varies is an enum of one variant: no other can be written.
//!
//! Every text that comes from elsewhere, and every number the CRD wants as a string, is a
//! [`Text`]: its quotes are a property of the type
//! (`docs/explanation/decisions/0019-rust-types-are-the-schema.md`).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_saphyr::DoubleQuoted;

/// A string of the manifest, always written between double quotes.
pub(super) type Text = DoubleQuoted<String>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ChaosEngine {
    pub api_version: ApiVersion,
    pub kind: Kind,
    pub metadata: Metadata,
    pub spec: Spec,
}

#[derive(Debug, Serialize)]
pub(super) enum ApiVersion {
    #[serde(rename = "litmuschaos.io/v1alpha1")]
    V1Alpha1,
}

#[derive(Debug, Serialize)]
pub(super) enum Kind {
    ChaosEngine,
}

#[derive(Debug, Serialize)]
pub(super) struct Metadata {
    pub name: Text,
    pub namespace: Text,
    pub labels: BTreeMap<&'static str, Text>,
    pub annotations: BTreeMap<&'static str, Text>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Spec {
    pub engine_state: EngineState,
    pub appinfo: AppInfo,
    pub chaos_service_account: Text,
    pub job_clean_up_policy: JobCleanUpPolicy,
    pub experiments: [Experiment; 1],
}

/// The state of an exported engine. There is no other: starting it is somebody else's.
#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum EngineState {
    Stop,
}

/// The three coordinates of the workload. None is optional: Litmus would target any pod of the
/// namespace.
#[derive(Debug, Serialize)]
pub(super) struct AppInfo {
    pub appns: Text,
    pub applabel: Text,
    pub appkind: AppKind,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum AppKind {
    Deployment,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum JobCleanUpPolicy {
    Retain,
}

#[derive(Debug, Serialize)]
pub(super) struct Experiment {
    pub name: ExperimentName,
    pub spec: ExperimentSpec,
}

/// The `ChaosExperiment` the engine runs, by name.
#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum ExperimentName {
    PodDelete,
}

#[derive(Debug, Serialize)]
pub(super) struct ExperimentSpec {
    pub components: Components,
    pub probe: Vec<Probe>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Components {
    pub status_check_timeouts: StatusCheckTimeouts,
    pub env: Vec<Variable>,
}

/// Whole seconds: the CRD wants these two as integers.
#[derive(Debug, Serialize)]
pub(super) struct StatusCheckTimeouts {
    pub delay: u16,
    pub timeout: u16,
}

#[derive(Debug, Serialize)]
pub(super) struct Variable {
    pub name: Tunable,
    pub value: Text,
}

/// The tunables of the fault the export writes. `TARGET_PODS`, which overrides the selector,
/// and `NODE_LABEL`, which reads the nodes of the cluster, are not among them.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum Tunable {
    TotalChaosDuration,
    ChaosInterval,
    Force,
    PodsAffectedPerc,
    Sequence,
    RampTime,
    Randomness,
    PodTerminationOrder,
    DefaultHealthCheck,
}

/// An HTTP probe. There is no other type here, and the inline HTTP probe of Litmus 3.33.0 has
/// no field for a header.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Probe {
    pub name: Text,
    #[serde(rename = "type")]
    pub kind: ProbeType,
    pub mode: ProbeMode,
    #[serde(rename = "httpProbe/inputs")]
    pub inputs: HttpInputs,
    pub run_properties: RunProperties,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum ProbeType {
    HttpProbe,
}

#[derive(Debug, Serialize)]
pub(super) enum ProbeMode {
    /// Once, before the fault.
    #[serde(rename = "SOT")]
    StartOfTest,
    /// From before the fault until after the recovery.
    Continuous,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct HttpInputs {
    pub url: Text,
    pub insecure_skip_verify: bool,
    pub method: HttpMethod,
}

/// The method of the request: `get` is the only one.
#[derive(Debug, Serialize)]
pub(super) struct HttpMethod {
    pub get: ExpectedResponse,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ExpectedResponse {
    pub criteria: Text,
    pub response_code: Text,
}

/// The timings are durations as Go writes them, `2s`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RunProperties {
    pub probe_timeout: Text,
    /// Between two attempts of one check.
    pub interval: Text,
    pub attempt: u8,
    /// Between two checks of a continuous probe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub probe_polling_interval: Option<Text>,
    pub stop_on_failure: bool,
}
