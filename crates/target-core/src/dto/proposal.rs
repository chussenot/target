//! The answer to a request for the draft of an experiment proposal (spec
//! `proposal-generation`): the draft, or a refusal, the documented answer for a target or a
//! label none is drafted for. A refusal is an answer and not an error, and it holds no proposal.
//!
//! The proposal is a type of `target-proposal`, whose JSON Schema is the authority
//! (`docs/explanation/decisions/0019-rust-types-are-the-schema.md`): it derives no
//! `utoipa::ToSchema`. [`Draft`] refers to it by the name [`PROPOSAL_SCHEMA`], under which the
//! service copies that schema into the OpenAPI document.

use serde::{Deserialize, Serialize};
use target_proposal::Proposal;
use utoipa::openapi::schema::{ObjectBuilder, OneOfBuilder, RefBuilder, Schema, Type};
use utoipa::openapi::{Ref, RefOr};
use utoipa::{PartialSchema, ToSchema};

use super::targets::LabelId;

/// The name of the schema of a proposal in the OpenAPI document. Its definitions are named
/// after it: `ProposalOrigin`.
pub const PROPOSAL_SCHEMA: &str = "Proposal";

/// The answer to a request for a draft: `outcome` says which.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum DraftAnswer {
    /// A draft is given.
    Draft(Box<Draft>),
    /// None is, and this says why.
    Refusal(Refusal),
}

/// Written by hand: `outcome` stands among the members of a closed object, and the derive would
/// hold that object and one with `outcome` alone to the same value, which nothing satisfies.
impl PartialSchema for DraftAnswer {
    fn schema() -> RefOr<Schema> {
        OneOfBuilder::new()
            .description(Some(
                "The answer to a request for a draft: `outcome` says which.",
            ))
            .item(with_outcome::<Draft>("draft"))
            .item(with_outcome::<Refusal>("refusal"))
            .into()
    }
}

impl ToSchema for DraftAnswer {
    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        Draft::schemas(schemas);
        Refusal::schemas(schemas);
    }
}

/// The object of `T`, with the member that says it is this outcome.
fn with_outcome<T: PartialSchema>(outcome: &str) -> RefOr<Schema> {
    let mut schema = T::schema();
    if let RefOr::T(Schema::Object(object)) = &mut schema {
        object.required.insert(0, "outcome".to_owned());
        object.properties.insert(
            "outcome".to_owned(),
            ObjectBuilder::new()
                .schema_type(Type::String)
                .enum_values(Some([outcome]))
                .into(),
        );
    }
    schema
}

fn proposal_schema() -> Ref {
    RefBuilder::new()
        .ref_location_from_schema_name(PROPOSAL_SCHEMA)
        .description(Some("The proposal: valid, and incomplete."))
        .build()
}

/// A draft and the label it is for. It is stored nowhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
    #[schema(schema_with = proposal_schema)]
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
#[schema(as = DraftRefusalReason)]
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

/// Whether the label a stored proposal comes from is still what the served snapshot gives, under
/// the analysis configuration in force (spec `execution-results`, "Origin comparison"). Computed
/// each time it is asked, and written nowhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OriginFact {
    /// What the comparison found.
    pub outcome: OriginOutcome,
    /// The snapshot the proposal says its label was computed on.
    pub proposal_snapshot_id: String,
    /// The snapshot the label was recomputed on. Absent when none is served.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub served_snapshot_id: Option<String>,
    /// Each difference, in the order of the contract. Empty but for `changed`.
    pub differences: Vec<OriginDifference>,
    /// What the comparison does not read, in words: to show wherever the fact is.
    pub not_compared: String,
}

/// What the comparison of an origin found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum OriginOutcome {
    /// The target carries the label with the same evidence, under the same configuration. The
    /// snapshot may be another.
    Current,
    /// The label is gone, or the configuration or a value of the evidence differs.
    Changed,
    /// The target is not in the served snapshot.
    Gone,
    /// No snapshot is served.
    Unknown,
}

impl OriginOutcome {
    /// The identifier.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Changed => "changed",
            Self::Gone => "gone",
            Self::Unknown => "unknown",
        }
    }
}

/// One value of an origin that is no longer what the analysis gives. The texts come from a file
/// anybody can write: they are escaped, and cut when long.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OriginDifference {
    /// The path of the value in the proposal, such as
    /// `origin.analysis.thresholds.potentialSpofFloor`. `origin.labelId` when the target no
    /// longer carries the label.
    pub field: String,
    /// The value in the proposal. Of a list, the items the other side does not hold.
    pub proposal: String,
    /// The value now, in the same form. Absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub now: Option<String>,
    /// The difference in words.
    pub explanation: String,
}
