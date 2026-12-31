//! The document `ResilienceExperimentResult`: what one run of an exported experiment gave, in a
//! small file beside the proposal
//! (`docs/explanation/decisions/0025-results-come-in-by-file.md`).
//!
//! It holds the id and the digest of its proposal and nothing else of it: no label, no rank and
//! no blast radius. What was observed and what is declared are two documents.
//!
//! The rules of the types are those of [`crate::Proposal`] (ADR 0019).

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bounds;
use crate::canonical_json::{CanonicalJsonError, sha256_hex, to_canonical_json};
use crate::contract::ApiVersion;
use crate::explanation;
use crate::label_selector::is_dns_subdomain;
use crate::read::{self, Problem, ReadError, Reason, Reasons, joined};
use crate::write::{self, WriteError};

/// The end of the name of every result file.
pub const RESULT_FILE_SUFFIX: &str = ".result.yaml";

/// What the name of a precondition begins with, before the name of the probe of the proposal.
pub const PRECONDITION_PREFIX: &str = "pre-";

/// What the name of a hypothesis probe begins with.
pub const HYPOTHESIS_PREFIX: &str = "hyp-";

/// The characters of the digest of a result its file name holds.
const NAME_CHARACTERS: usize = 12;

/// The result of one run, bound to one version of a proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExperimentResult {
    /// The version of the contract.
    pub api_version: ApiVersion,
    /// What the document is.
    pub kind: ResultKind,
    /// The id of the proposal.
    pub proposal_id: String,
    /// The whole digest of the proposal: which version of it was run.
    #[schemars(regex(pattern = bounds::DIGEST_PATTERN))]
    pub proposal_digest: String,
    /// What the outcome says of the hypothesis.
    pub reading: Reading,
    /// The reading in words, with its limits: sentences of TARGET, and no other.
    pub explanation: Vec<String>,
    /// The verdict, as Litmus gave it.
    pub verdict: String,
    /// The phase, as Litmus gave it.
    pub phase: String,
    /// When the run was.
    pub time: RunTime,
    /// The workloads Litmus says it selected, for a person to check. Absent when it names none,
    /// and in an older file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = MAX_RUN_WORKLOADS))]
    pub workloads: Option<Vec<RunWorkload>>,
    /// Every probe, in the order of the original.
    pub probes: Vec<ProbeOutcome>,
    /// What Litmus says of an error of the experiment itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_output: Option<ErrorOutput>,
    /// The runs of the engine so far, this one included.
    pub counters: Counters,
    /// Which `ChaosResult` it was.
    pub chaos_result: ChaosResultIdentity,
    /// The file the result was made from. It is not copied.
    pub original: OriginalFile,
}

/// The kind of a result document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ResultKind {
    /// The result of an experiment.
    ResilienceExperimentResult,
}

/// What an outcome says of a hypothesis: observed once, in one environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Reading {
    /// Every probe passed while pods were deleted.
    Supports,
    /// A hypothesis probe failed during the run, after its precondition passed.
    Contradicts,
    /// Everything else.
    Inconclusive,
}

impl Reading {
    /// The reading as a document writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Supports => "supports",
            Self::Contradicts => "contradicts",
            Self::Inconclusive => "inconclusive",
        }
    }
}

/// When a run was. The time of the attachment is never recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind")]
pub enum RunTime {
    /// The last update time the `ChaosEngine` gives for the experiment.
    #[serde(rename = "chaosEngine")]
    ChaosEngine {
        /// The time, in UTC: `2026-01-31T12:00:00Z`.
        at: String,
    },
    /// Nothing given says it.
    #[serde(rename = "notKnown")]
    NotKnown {},
}

impl RunTime {
    /// The time a `ChaosEngine` gives. `None` for a text that is not a time in UTC, as
    /// Kubernetes writes one.
    #[must_use]
    pub fn from_engine(at: &str) -> Option<Self> {
        is_time(at).then(|| Self::ChaosEngine { at: at.to_owned() })
    }
}

/// The most workloads of a run a result keeps.
pub const MAX_RUN_WORKLOADS: usize = 20;

/// The most characters of the kind of a workload.
const MAX_KIND: usize = 63;

/// A workload Litmus says a run selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunWorkload {
    /// Its kind, as Litmus writes it: `deployment`.
    #[schemars(regex(pattern = bounds::KIND_PATTERN))]
    kind: String,
    /// Its name.
    #[schemars(length(max = 253), regex(pattern = bounds::SUBDOMAIN_PATTERN))]
    name: String,
}

impl RunWorkload {
    /// The workload of this kind and name. `None` when one of them is none: 1 to 63 letters, and a
    /// DNS-1123 subdomain.
    #[must_use]
    pub fn new(kind: &str, name: &str) -> Option<Self> {
        (is_kind(kind) && is_dns_subdomain(name)).then(|| Self {
            kind: kind.to_owned(),
            name: name.to_owned(),
        })
    }

    /// Its kind.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

fn is_kind(text: &str) -> bool {
    (1..=MAX_KIND).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_alphabetic())
}

/// What one probe of a run gave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProbeOutcome {
    /// The name Litmus knows it by.
    pub name: String,
    /// What it was for.
    pub role: ProbeOutcomeRole,
    /// Its verdict, as Litmus gave it.
    pub verdict: String,
    /// What Litmus says of it, without the URLs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// What a probe of a run was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum ProbeOutcomeRole {
    /// Checked once, before the fault.
    Precondition,
    /// Checked through the fault and the recovery.
    Hypothesis,
    /// The package has no such probe.
    Unknown,
}

/// That the experiment ended with an error, whatever Litmus says of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ErrorOutput {
    /// Its code, when it has the form of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    /// The reason, without the URLs. Only an older file has one: it is a text of
    /// the cluster, and nothing reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// The counters of a `ChaosResult`: they add up over the runs of one engine. One the original does
/// not give is absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Counters {
    /// Runs that passed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passed_runs: Option<u64>,
    /// Runs that failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_runs: Option<u64>,
    /// Runs that were stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped_runs: Option<u64>,
}

/// The identifiers of a `ChaosResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChaosResultIdentity {
    /// Its name.
    pub name: String,
    /// Its namespace.
    pub namespace: String,
    /// Its uid: the same for every run of one engine name.
    pub uid: String,
    /// The uid of the engine, when the label is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chaos_uid: Option<String>,
    /// The job of the run, when the label is there: a run stopped after its start loses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_name: Option<String>,
}

/// The file a result was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OriginalFile {
    /// Its name, without a directory.
    pub file_name: String,
    /// The SHA-256 of its bytes, in lower-case hexadecimal.
    #[schemars(regex(pattern = bounds::DIGEST_PATTERN))]
    pub sha256: String,
}

/// Why a text gives no result.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResultReadError {
    /// The text is too large, or not one YAML document within the limits.
    #[error("{0}")]
    Unreadable(ReadError),
    /// The document is not a result. Never empty.
    #[error("the document is not a valid result: {}", joined(.0))]
    Invalid(Vec<Reason>),
}

impl ExperimentResult {
    /// Reads a result from YAML, its rules included. The limits are those of a proposal.
    ///
    /// # Errors
    ///
    /// Fails when the text is too large, is not one YAML document within the limits, or is not a
    /// result.
    pub fn from_yaml(text: &str) -> Result<Self, ResultReadError> {
        let (result, mut reasons) =
            read::shape::<Self>(text).map_err(ResultReadError::Unreadable)?;
        match result {
            Ok(result) if reasons.is_empty() => {
                let broken = result.broken();
                if broken.is_empty() {
                    Ok(result)
                } else {
                    Err(ResultReadError::Invalid(broken.given()))
                }
            }
            Ok(_) => Err(ResultReadError::Invalid(reasons.given())),
            Err(reason) => {
                reasons.push(reason);
                Err(ResultReadError::Invalid(reasons.given()))
            }
        }
    }

    /// The workloads Litmus says the run selected, none when the file names none.
    #[must_use]
    pub fn workloads(&self) -> &[RunWorkload] {
        self.workloads.as_deref().unwrap_or_default()
    }

    /// The rules the types do not say.
    fn broken(&self) -> Reasons {
        const DIGEST: &str = "a SHA-256 in lower-case hexadecimal";
        let mut reasons = Reasons::default();
        let mut add = |field: String, problem| reasons.push(Reason { field, problem });
        let not = |expected: &str| Problem::Type {
            expected: expected.to_owned(),
        };
        if !is_digest(&self.proposal_digest) {
            add("proposalDigest".to_owned(), not(DIGEST));
        }
        if !self.reading_follows() {
            add("reading".to_owned(), Problem::ReadingNotFollowing);
        }
        match self.explanation.first() {
            None => add("explanation".to_owned(), Problem::NotTheOutcome),
            Some(first) if first != explanation::outcome(self.reading) => {
                add("explanation[0]".to_owned(), Problem::NotTheOutcome);
            }
            Some(_) => {}
        }
        for (index, line) in self.explanation.iter().enumerate().skip(1) {
            if !explanation::is_line(self.reading, line) {
                add(format!("explanation[{index}]"), Problem::NotALine);
            }
        }
        if let RunTime::ChaosEngine { at } = &self.time
            && !is_time(at)
        {
            let expected = "a time in UTC, such as `2026-01-31T12:00:00Z`";
            add("time.at".to_owned(), not(expected));
        }
        if self.workloads().len() > MAX_RUN_WORKLOADS {
            add("workloads".to_owned(), not("at most 20 workloads"));
        }
        for (index, workload) in self.workloads().iter().enumerate().take(MAX_RUN_WORKLOADS) {
            if !is_kind(&workload.kind) {
                let expected = "a kind of 1 to 63 letters";
                add(format!("workloads[{index}].kind"), not(expected));
            }
            if !is_dns_subdomain(&workload.name) {
                let expected = "a DNS-1123 subdomain";
                add(format!("workloads[{index}].name"), not(expected));
            }
        }
        if !is_digest(&self.original.sha256) {
            add("original.sha256".to_owned(), not(DIGEST));
        }
        reasons
    }

    /// Whether the reading can be the one of the verdict and the probes beside it. This finds a
    /// file that contradicts itself, and says nothing of where a consistent one comes from.
    fn reading_follows(&self) -> bool {
        let with = |role, verdict: &'static str| {
            self.probes
                .iter()
                .filter(move |probe| probe.role == role && probe.verdict == verdict)
        };
        // Nothing is read from a run with a probe the package does not have.
        let of_the_package = self
            .probes
            .iter()
            .all(|probe| probe.role != ProbeOutcomeRole::Unknown);
        // Nor from one that ended with an error.
        let readable = of_the_package && self.error_output.is_none();
        match self.reading {
            Reading::Inconclusive => true,
            Reading::Supports => {
                readable
                    && self.verdict == "Pass"
                    && with(ProbeOutcomeRole::Hypothesis, "Passed")
                        .next()
                        .is_some()
                    && self.probes.iter().all(|probe| probe.verdict == "Passed")
            }
            Reading::Contradicts => {
                let answered: BTreeSet<&str> = with(ProbeOutcomeRole::Precondition, "Passed")
                    .filter_map(|probe| probe.name.strip_prefix(PRECONDITION_PREFIX))
                    .collect();
                let stopped_answering = with(ProbeOutcomeRole::Hypothesis, "Failed")
                    .filter_map(|probe| probe.name.strip_prefix(HYPOTHESIS_PREFIX))
                    .any(|name| answered.contains(name));
                readable
                    && matches!(self.verdict.as_str(), "Fail" | "Stopped")
                    && with(ProbeOutcomeRole::Precondition, "Failed")
                        .next()
                        .is_none()
                    && stopped_answering
            }
        }
    }

    /// The result as YAML with a final line feed: the same result always gives the same bytes.
    ///
    /// # Errors
    ///
    /// Fails when the YAML writer refuses the value, which no result is known to cause.
    pub fn to_yaml(&self) -> Result<String, WriteError> {
        write::yaml(self)
    }

    /// The name of its file: the id of the proposal and the start of the SHA-256 of the canonical
    /// JSON of the result, so that two different results never share one.
    ///
    /// # Errors
    ///
    /// Fails when a counter is beyond 2^53 - 1, which no result that was read holds.
    pub fn file_name(&self) -> Result<String, CanonicalJsonError> {
        let mut digest = sha256_hex(&to_canonical_json(self)?);
        digest.truncate(NAME_CHARACTERS);
        Ok(format!("{}.{digest}{RESULT_FILE_SUFFIX}", self.proposal_id))
    }
}

/// Whether a text is a SHA-256 in lower-case hexadecimal.
fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Whether a text is a time as Kubernetes writes one: RFC 3339, in UTC, to the second.
fn is_time(text: &str) -> bool {
    let shape = text.len() == 20
        && text
            .bytes()
            .zip(b"dddd-dd-ddTdd:dd:ddZ")
            .all(|(byte, expected)| match expected {
                b'd' => byte.is_ascii_digit(),
                _ => byte == *expected,
            });
    let within = |range: std::ops::Range<usize>, least: u8, most: u8| {
        text.get(range)
            .and_then(|digits| digits.parse::<u8>().ok())
            .is_some_and(|value| (least..=most).contains(&value))
    };
    shape
        && within(5..7, 1, 12)
        && within(8..10, 1, 31)
        && within(11..13, 0, 23)
        && within(14..16, 0, 59)
        && within(17..19, 0, 60)
}
