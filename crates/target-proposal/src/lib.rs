//! The contract of an experiment proposal: the document a person completes and an adapter
//! renders (`docs/explanation/architecture.md` §12.4).
//!
//! This crate depends on no other crate of TARGET, so that whoever reads a proposal needs
//! neither the graph nor the snapshot (`docs/explanation/decisions/0018-contract-and-adapter-crates.md`):
//! `scripts/crate-deps.sh` holds it. It does no IO, runs no async code and never reads the
//! clock: files are read and written by `target-cli`.
//!
//! It also owns [`canonical_json`], the serialization behind the id of every snapshot, which
//! `target-core` re-exports, and [`label_selector`], the grammar of the names of Kubernetes, which
//! the generation of a draft and the export both hold a selector to.

pub mod canonical_json;
pub mod explanation;
pub mod label_selector;

mod bounds;
mod contract;
mod identity;
mod package;
mod read;
mod result;
mod schema;
mod text;
mod validation;
mod write;

pub use contract::{
    AnalysisConfiguration, Annotation, ApiVersion, BlastRadiusEvidence, DocumentKind,
    DossierPointer, ExecutionRequirements, Fault, FaultKind, FaultScope, Hypothesis,
    HypothesisKind, LabelEvidence, LabelId, LitmusMode, Origin, Probe, ProbeMethod, Proposal,
    RankEvidence, Recovery, ResolutionEntry, ResolutionEvidence, Safety, Sample, SharingEvidence,
    Source, Thresholds, TransitEvidence, Validation, Workload, WorkloadKind,
};
pub use identity::proposal_id;
pub use package::{PackageKind, PackageManifest, PackagedFile};
pub use read::{
    MAX_DOCUMENT_BYTES, MAX_REASONS, Problem, ReadError, Reason, untrusted_json, untrusted_yaml,
};
pub use result::{
    ChaosResultIdentity, Counters, ErrorOutput, ExperimentResult, HYPOTHESIS_PREFIX,
    MAX_RUN_WORKLOADS, OriginalFile, PRECONDITION_PREFIX, ProbeOutcome, ProbeOutcomeRole,
    RESULT_FILE_SUFFIX, Reading, ResultKind, ResultReadError, RunTime, RunWorkload,
};
pub use schema::{result_schema_json, schema_json};
pub use text::shown;
pub use validation::Rule as HintRule;
pub use validation::{CompleteProposal, CompleteWorkload, Completeness, NotComplete};
pub use write::WriteError;
