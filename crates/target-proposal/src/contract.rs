//! The document `ResilienceExperimentProposal`, section by section
//! (`docs/explanation/decisions/0026-contract-identity-and-resolution-section.md`).
//!
//! Rules every type here keeps (ADR 0019):
//!
//! - an unknown field is refused, at any depth;
//! - no floating-point number: durations are whole seconds, shares whole percents, and a
//!   betweenness is decimal text;
//! - no status, no approval record, no time, no credential and no HTTP header: there is no
//!   field for one;
//! - an optional field is absent, never `null`;
//! - a variant of a tagged enum that holds nothing is written `Variant {}`: serde lets unknown
//!   fields through a unit variant.
//!
//! The types say the shape. Which values are allowed together is validation's.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bounds;

// Read one with `Proposal::from_yaml` or `Proposal::from_json`: they refuse what serde alone
// lets through (a `null`, a struct written as a list) and name the field.
/// An experiment proposal: a question about one target, and everything needed to ask it.
///
/// This schema states the shape of the document. `target proposal validate` checks more: the
/// id, the agreement of the values with `resolution`, and the completeness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "ResilienceExperimentProposal")]
pub struct Proposal {
    /// The version of the contract.
    pub api_version: ApiVersion,
    /// What the document is.
    pub kind: DocumentKind,
    /// The id of the question the proposal asks: the same on every snapshot.
    pub id: String,
    /// One line for people.
    pub title: String,
    /// What a reviewer needs to know, in words.
    pub description: String,
    /// The owner of the target, by ref, when one is declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// The team that follows the proposal, when a person names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// Where the proposal comes from.
    pub origin: Origin,
    /// What the experiment asks.
    pub hypothesis: Hypothesis,
    /// What a person says runs the target.
    pub workload: Workload,
    /// What is done to the workload.
    pub fault: Fault,
    /// What is observed.
    pub validation: Validation,
    /// What the executor is asked to respect.
    pub safety: Safety,
    /// What the executor needs.
    pub execution_requirements: ExecutionRequirements,
    /// Where each fact about the world comes from: one entry per fact.
    pub resolution: Vec<ResolutionEntry>,
}

/// The version of the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ApiVersion {
    /// The shape may change before a `v1`.
    #[serde(rename = "target.internal/v1alpha1")]
    V1Alpha1,
}

/// The kind of a proposal document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum DocumentKind {
    /// An experiment proposal.
    ResilienceExperimentProposal,
}

/// Where a proposal comes from: a label of one target on one snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Origin {
    /// The snapshot the label was computed on.
    pub snapshot_id: String,
    /// The version of the tool that computed it.
    pub tool_version: String,
    /// The analysis configuration it was computed under.
    pub analysis: AnalysisConfiguration,
    /// The target that carries the label, by ref.
    pub target_ref: String,
    /// The label.
    pub label_id: LabelId,
    /// The evidence of the label, as the dossier prints it.
    pub evidence: LabelEvidence,
    /// The dossier the origin was copied from.
    pub dossier: DossierPointer,
}

/// The analysis configuration a label depends on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalysisConfiguration {
    /// The component types excluded from the dependency projection, sorted.
    pub excluded_types: Vec<String>,
    /// The thresholds of the labels.
    pub thresholds: Thresholds,
}

/// The thresholds of the labels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Thresholds {
    /// `p`, the top percent of a rank-based label.
    pub top_percent: u8,
    /// The fan-in floor.
    pub fan_in_floor: u64,
    /// The fan-out floor.
    pub fan_out_floor: u64,
    /// The transit floor.
    pub transit_floor: u64,
    /// The potential-SPOF floor.
    pub potential_spof_floor: u64,
    /// `s`, the separated floor.
    pub separated_floor: u64,
}

/// The labels a proposal can come from: those about being required.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LabelId {
    /// Among the highest direct fan-ins.
    FanInHub,
    /// Enough transitive dependents, across systems or owners.
    PotentialSpof,
    /// An API whose consumers span systems or owners.
    SharedApi,
    /// Among the highest betweenness values.
    TransitPoint,
}

/// The evidence of a label: the values the dossier prints for it, as integers and text.
/// `kind` says which rule it supports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LabelEvidence {
    /// `fan-in-hub`.
    Rank(RankEvidence),
    /// `transit-point`.
    Transit(TransitEvidence),
    /// `shared-api`.
    Sharing(SharingEvidence),
    /// `potential-spof`.
    BlastRadius(BlastRadiusEvidence),
}

/// A count, its rank and its floor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RankEvidence {
    /// What is counted.
    pub metric: String,
    /// The count.
    pub value: u64,
    /// The floor the count reaches.
    pub floor: u64,
    /// `p`.
    pub top_percent: u8,
    /// The last rank inside the top `p` percent of the population.
    pub top_rank: u64,
    /// The rank of the target.
    pub rank: u64,
    /// The size of the population.
    pub population: u64,
    /// The nodes counted, by ref.
    pub ids: Sample,
}

/// A betweenness, its rank and its floor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransitEvidence {
    /// The normalized betweenness, as the decimal text the dossier prints.
    pub betweenness: String,
    /// The betweenness before normalization, as the decimal text the dossier prints.
    pub before_normalization: String,
    /// The transit floor.
    pub floor: u64,
    /// `p`.
    pub top_percent: u8,
    /// The last rank inside the top `p` percent of the population.
    pub top_rank: u64,
    /// The rank of the target.
    pub rank: u64,
    /// The size of the population.
    pub population: u64,
    /// The fan-in of the target.
    pub fan_in: u64,
    /// The fan-out of the target.
    pub fan_out: u64,
}

/// Who shares an API, and who is declared to provide it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharingEvidence {
    /// The distinct declared systems of the consumers, by ref.
    pub systems: Sample,
    /// The distinct declared owners of the consumers, by ref.
    pub owners: Sample,
    /// The declared consumers, by ref.
    pub ids: Sample,
    /// The id of the `api-provision` edge from the API to its single declared provider, whose
    /// workload the proposal describes.
    pub provision_edge_id: String,
}

/// A blast radius and whom it spans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlastRadiusEvidence {
    /// The count of the blast radius.
    pub value: u64,
    /// What the count is: an upper bound over declared dependencies.
    pub qualifier: String,
    /// The potential-SPOF floor.
    pub floor: u64,
    /// The distinct declared systems of the transitive dependents, by ref.
    pub systems: Sample,
    /// The distinct declared owners of the transitive dependents, by ref.
    pub owners: Sample,
    /// The multi-provider APIs inside the blast radius, by ref.
    pub through_multi_provider_api: Sample,
}

/// A list of ids as the evidence of a label gives it: its exact size and its first ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sample {
    /// The number of ids of the whole list.
    pub total: u64,
    /// The first ids of the whole list, sorted.
    pub sample: Vec<String>,
}

/// Which dossier states the origin. The address of a service is not known to the contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DossierPointer {
    /// The target of the dossier, by ref.
    pub target_ref: String,
    /// The snapshot of the dossier.
    pub snapshot_id: String,
}

/// What the experiment asks, and what would answer it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Hypothesis {
    /// The kind of question.
    pub kind: HypothesisKind,
    /// The hypothesis, in words.
    pub statement: String,
    /// What is expected to be seen.
    pub expected_behaviour: String,
    /// The observations that would support it.
    #[schemars(length(min = 1))]
    pub supported_by: Vec<String>,
    /// The observations that would contradict it.
    #[schemars(length(min = 1))]
    pub contradicted_by: Vec<String>,
}

/// The kinds of hypothesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HypothesisKind {
    /// The target keeps answering while one of its pods, or a stated share below all, is
    /// deleted.
    ReplicaTolerance,
}

/// What a person says runs the target. A fact that is not known is absent, and its entry of
/// `resolution` says why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workload {
    /// The environment the experiment is meant for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    /// The Kubernetes namespace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// The kind of workload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<WorkloadKind>,
    /// The label selector of the pods, as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<String>,
    /// The name of the service account the experiment runs as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_account: Option<String>,
}

/// The kinds of workload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum WorkloadKind {
    /// A Deployment.
    Deployment,
    /// A StatefulSet.
    StatefulSet,
    /// A DaemonSet.
    DaemonSet,
}

/// What is done to the workload. A deletion is never forced: there is no parameter for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fault {
    /// The kind of fault.
    pub kind: FaultKind,
    /// The pods each round deletes.
    pub scope: FaultScope,
    /// How long the fault lasts, in whole seconds.
    #[schemars(range(min = bounds::DURATION_SECONDS.0, max = bounds::DURATION_SECONDS.1))]
    pub duration_seconds: u16,
    /// The time between two rounds of deletion, in whole seconds: at most the duration.
    #[schemars(range(min = bounds::INTERVAL_SECONDS.0, max = bounds::INTERVAL_SECONDS.1))]
    pub interval_seconds: u16,
}

/// The kinds of fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum FaultKind {
    /// Pods are deleted.
    PodDelete,
}

/// The pods a round of deletion takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum FaultScope {
    /// One of the selected pods.
    OnePod {},
    /// A share of the selected pods.
    Percent {
        /// The share, in whole percents.
        #[schemars(range(min = bounds::PERCENT.0, max = bounds::PERCENT.1))]
        percent: u8,
    },
}

/// What is observed during the experiment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Validation {
    /// The probes, at most 20.
    #[schemars(length(max = bounds::MAX_PROBES))]
    pub probes: Vec<Probe>,
    /// The recovery observation.
    pub recovery: Recovery,
}

/// One HTTP request, repeated: it observes one entity and carries no header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Probe {
    /// The name of the probe, unique in the proposal.
    pub name: String,
    /// The entity the probe observes, by ref.
    pub observes: String,
    /// The method of the request.
    pub method: ProbeMethod,
    /// The URL: `http` or `https`, with a host, and with no user information, query, fragment or
    /// `{{`. Absent until a person supplies it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = bounds::URL_PATTERN))]
    pub url: Option<String>,
    /// The status that counts as an answer.
    #[schemars(range(min = bounds::STATUS.0, max = bounds::STATUS.1))]
    pub expected_status: u16,
    /// How long one request may take, in whole seconds.
    #[schemars(range(min = bounds::SOME_SECONDS.0, max = bounds::SOME_SECONDS.1))]
    pub timeout_seconds: u16,
    /// The time between two requests, in whole seconds.
    #[schemars(range(min = bounds::SOME_SECONDS.0, max = bounds::SOME_SECONDS.1))]
    pub interval_seconds: u16,
    /// How many times a request is tried before the probe fails.
    #[schemars(range(min = bounds::ATTEMPTS.0, max = bounds::ATTEMPTS.1))]
    pub attempts: u8,
}

/// The method of a probe: always `GET`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum ProbeMethod {
    /// `GET`.
    Get,
}

/// The recovery observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recovery {
    /// The whole seconds within which the pods must be running again.
    #[schemars(range(min = bounds::SOME_SECONDS.0, max = bounds::SOME_SECONDS.1))]
    pub within_seconds: u16,
}

/// What the executor is asked to respect. These are declarations: TARGET records no approval
/// and enforces none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Safety {
    /// Whether the executor is asked to have the experiment approved.
    pub approval_required: bool,
    /// The environments the experiment is meant for.
    pub allowed_environments: Vec<String>,
    /// When to stop the experiment.
    pub abort_conditions: Vec<String>,
    /// What must hold before it starts. Nothing checks it.
    pub constraints: Vec<String>,
    /// What the service account must be allowed to do.
    pub permissions: Vec<String>,
}

/// What the executor needs. No credential.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionRequirements {
    /// The version of Litmus.
    pub litmus_version: String,
    /// The mode of Litmus.
    pub litmus_mode: LitmusMode,
    /// What the cluster must already have.
    pub cluster: Vec<String>,
}

/// The modes of Litmus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LitmusMode {
    /// Plain manifests, read by the operator.
    Operator,
}

/// Where one fact about the world comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolutionEntry {
    /// The path of the fact in the document, as the reader writes a path:
    /// `workload.selector`, `validation.probes[0].url`.
    pub field: String,
    /// Where the fact comes from.
    pub source: Source,
    /// The rule that produced the entry, when one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// What the rule read and what it says of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<ResolutionEvidence>,
    /// The guessed value, for an inferred fact only: a guess is never among the values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

/// The four sources of a fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    /// Read from the catalog by a rule.
    Declared,
    /// Written by a person in the file.
    Supplied,
    /// Guessed by TARGET: the value is absent.
    Inferred,
    /// Nothing known: the value is absent.
    Missing,
}

/// What a rule read, and what it says of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolutionEvidence {
    /// The annotation of the catalog entity, copied as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotation: Option<Annotation>,
    /// The reasoning, one sentence each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasoning: Vec<String>,
    /// For the URL of a probe: the paths of the declared `GET` operations that need no
    /// parameter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path_candidates: Vec<String>,
}

/// An annotation of a catalog entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Annotation {
    /// The key.
    pub key: String,
    /// The text, as written.
    pub text: String,
}
