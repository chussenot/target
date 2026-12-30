//! The answer to a request for the draft of an experiment proposal (spec
//! `proposal-generation`): the draft, or a refusal, the documented answer for a target or a
//! label none is drafted for. A refusal is an answer and not an error, and it holds no proposal.
//!
//! The proposal is a type of `target-proposal`, whose JSON Schema is the authority
//! (`docs/explanation/decisions/0019-rust-types-are-the-schema.md`): it derives no
//! `utoipa::ToSchema`, so [`DraftAnswer`] and [`Draft`] derive none either until a route
//! returns them.

use serde::{Deserialize, Serialize};
use target_proposal::Proposal;

use super::targets::LabelId;

/// The answer to a request for a draft: `outcome` says which.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum DraftAnswer {
    /// A draft is given.
    Draft(Box<Draft>),
    /// None is, and this says why.
    Refusal(Refusal),
}

/// A draft and the label it is for. It is stored nowhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    /// The label asked, or the one chosen when none was.
    pub label: LabelId,
    /// The other labels of the target that would also give a draft, the first by default
    /// first.
    pub other_labels: Vec<LabelId>,
    /// The digest of the proposal: the SHA-256 of its canonical JSON.
    pub digest: String,
    /// The proposal: valid, and incomplete.
    pub proposal: Proposal,
}

/// Why no draft is given. The identifiers are stable.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum RefusalReason {
    /// The API has several declared providers.
    MultiProviderApi,
    /// The API has no declared provider.
    ApiWithoutProvider,
    /// The Resource declares no selector: nothing says it runs as pods.
    ResourceWithoutHints,
    /// A dependency edge was asked.
    EdgeTarget,
    /// The label says that the target is a member of a cycle.
    CycleMember,
    /// The target carries the label, and no draft is given for it on a target of this kind.
    LabelNotSupported,
    /// The target does not carry the label asked.
    LabelNotCarried,
    /// The target carries no label.
    NoLabel,
}

impl RefusalReason {
    /// Every reason.
    pub const ALL: [Self; 8] = [
        Self::MultiProviderApi,
        Self::ApiWithoutProvider,
        Self::ResourceWithoutHints,
        Self::EdgeTarget,
        Self::CycleMember,
        Self::LabelNotSupported,
        Self::LabelNotCarried,
        Self::NoLabel,
    ];

    /// The identifier.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::MultiProviderApi => "multi-provider-api",
            Self::ApiWithoutProvider => "api-without-provider",
            Self::ResourceWithoutHints => "resource-without-hints",
            Self::EdgeTarget => "edge-target",
            Self::CycleMember => "cycle-member",
            Self::LabelNotSupported => "label-not-supported",
            Self::LabelNotCarried => "label-not-carried",
            Self::NoLabel => "no-label",
        }
    }
}

/// The refusal of a draft: why, and what it concerns, a target or an edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Refusal {
    /// The stable identifier of the reason.
    pub reason: RefusalReason,
    /// The reason in words.
    pub explanation: String,
    /// The target asked. Absent when an edge was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub target_ref: Option<String>,
    /// The dependency edge asked, by its id. Absent when a target was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub edge_id: Option<String>,
    /// The label asked, or the one chosen when none was. Absent when neither is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub label: Option<LabelId>,
    /// The other ids the reason cites, sorted: the declared providers of an API.
    pub ids: Vec<String>,
}
