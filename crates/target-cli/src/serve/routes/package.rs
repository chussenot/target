//! `GET /api/v1/proposal/package` (spec `http-api`, "Package endpoint", "Service allow-list
//! cannot be widened by a request" and "Refusal answered with 200 and a typed body"): the Litmus
//! package of a complete stored proposal, as one JSON document, or the refusal.
//!
//! | Parameter | Value |
//! |---|---|
//! | `id` | the id of a stored proposal |
//!
//! The files are those `target proposal export` writes: `target-litmus` judges and renders for
//! both. The environments are those the operator allowed at start, and no request reaches them.
//! The answer depends on no snapshot: it carries the version of the tool alone. TARGET applies
//! and starts nothing, and writes nothing.

use axum::extract::State;
use axum::response::Response;
use serde::Serialize;

use target_core::TOOL_VERSION;
use target_core::dto::VersionEnvelope;
use target_litmus::{
    ExportConfiguration, Exportable, LITMUS_VERSION, Refusal, RenderError, UnsupportedParameter,
};
use target_proposal::canonical_json::sha256_hex;
use utoipa::{IntoParams, ToSchema};

use super::Routes;
use crate::proposal::ReportReason;
use crate::proposal::directory::StoredProposal;
use crate::serve::extract::{Params, Ready};
use crate::serve::openapi::{Invalid, NotStored, Refused};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;
use crate::serve::state::AppState;
use crate::serve::stored::{self, ID_PARAM};

/// The route of the package.
pub fn routes() -> Routes {
    Routes::new().get("/proposal/package", read)
}

/// The parameters of a package.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PackageParams {
    /// The id of a stored proposal, as `/api/v1/proposals` lists it. No parameter names an
    /// environment: the operator of the service allowed them at its start.
    #[param(example = "tgt-hub-selector-97126965a5")]
    pub id: String,
}

/// The package of a proposal, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum PackageAnswer {
    /// The files somebody else reviews, applies and starts.
    #[serde(rename_all = "camelCase")]
    Package {
        /// The id of the proposal.
        proposal_id: String,
        /// Its digest: which version of it the files are made from.
        proposal_digest: String,
        /// The version of Litmus the files are for.
        litmus_version: String,
        /// The files, sorted by path.
        files: Vec<PackagedFile>,
    },
    /// The refusal of a package. It holds no file.
    #[serde(rename_all = "camelCase")]
    Refusal {
        /// The id of the proposal.
        proposal_id: String,
        /// Its digest: which version of it is refused.
        proposal_digest: String,
        /// The stable id of the reason.
        reason: PackageRefusalReason,
        /// The reason in words.
        explanation: String,
        /// The fields of the proposal it concerns, each with what is wrong. Never empty.
        reasons: Vec<ReportReason>,
    },
}

/// One file of a package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackagedFile {
    /// Its path in the package, with `/` between its parts.
    pub path: String,
    /// The SHA-256 of the UTF-8 bytes of `text`, in lower-case hexadecimal.
    pub sha256: String,
    /// Its text, whole.
    pub text: String,
}

/// Why a proposal gives no package: the ids of `target proposal export`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PackageRefusalReason {
    /// The document is not a valid proposal.
    Invalid,
    /// Something is left for a person.
    Incomplete,
    /// It asks for another fault than `pod-delete`.
    UnsupportedFault,
    /// It asks for something the export does not take.
    UnsupportedParameter,
    /// The operator of the service did not allow its environment.
    EnvironmentNotAllowed,
    /// It is for another version of Litmus.
    LitmusVersionMismatch,
}

impl From<&Refusal> for PackageRefusalReason {
    fn from(refusal: &Refusal) -> Self {
        match refusal {
            Refusal::Unreadable(_) | Refusal::Invalid(_) => Self::Invalid,
            Refusal::Incomplete(_) => Self::Incomplete,
            Refusal::UnsupportedFault { .. } => Self::UnsupportedFault,
            Refusal::UnsupportedParameter(_) => Self::UnsupportedParameter,
            Refusal::EnvironmentNotAllowed { .. } => Self::EnvironmentNotAllowed,
            Refusal::LitmusVersionMismatch { .. } => Self::LitmusVersionMismatch,
        }
    }
}

/// The fields a refusal concerns.
fn concerned(refusal: &Refusal) -> Vec<ReportReason> {
    let whole = |field: &str| {
        vec![ReportReason {
            field: field.to_owned(),
            message: refusal.to_string(),
        }]
    };
    match refusal {
        Refusal::Unreadable(_) => whole(""),
        Refusal::Invalid(reasons) | Refusal::Incomplete(reasons) => {
            reasons.iter().cloned().map(ReportReason::from).collect()
        }
        Refusal::UnsupportedFault { .. } => whole("fault.kind"),
        Refusal::UnsupportedParameter(parameters) => parameters
            .iter()
            .map(|parameter| ReportReason {
                field: match parameter {
                    UnsupportedParameter::Kind(_) => "workload.kind",
                    UnsupportedParameter::Namespace { .. } => "workload.namespace",
                    UnsupportedParameter::Selector(_) => "workload.selector",
                    UnsupportedParameter::ServiceAccount { .. } => "workload.serviceAccount",
                }
                .to_owned(),
                message: parameter.to_string(),
            })
            .collect(),
        Refusal::EnvironmentNotAllowed { .. } => whole("workload.environment"),
        Refusal::LitmusVersionMismatch { .. } => whole("executionRequirements.litmusVersion"),
    }
}

/// The package of a stored proposal for the environments `configuration` allows, or the refusal.
fn answer(
    stored: &StoredProposal,
    configuration: &ExportConfiguration,
) -> Result<PackageAnswer, RenderError> {
    let proposal_id = stored.proposal.id.clone();
    let proposal_digest = stored.digest.clone();
    match Exportable::from_document(Ok(stored.proposal.clone()), configuration) {
        Ok(exportable) => Ok(PackageAnswer::Package {
            proposal_id,
            proposal_digest,
            litmus_version: LITMUS_VERSION.to_owned(),
            files: exportable
                .package()?
                .files()
                .iter()
                .map(|file| PackagedFile {
                    path: file.path.to_owned(),
                    sha256: sha256_hex(file.text.as_bytes()),
                    text: file.text.clone(),
                })
                .collect(),
        }),
        Err(refusal) => Ok(PackageAnswer::Refusal {
            proposal_id,
            proposal_digest,
            reason: PackageRefusalReason::from(&refusal),
            explanation: refusal.to_string(),
            reasons: concerned(&refusal),
        }),
    }
}

/// The Litmus package of a complete stored proposal.
///
/// The files `target proposal export` writes for the same file and the same allowed
/// environments, byte for byte, each with its path, its SHA-256 and its text. The engine among
/// them is stopped: somebody else reviews, applies and starts it. TARGET runs no experiment,
/// writes no file and builds no archive.
///
/// `data.outcome` is `package` or `refusal`. A refusal is an answer and not an error, with a
/// stable reason: the proposal is incomplete, say, or the operator of the service did not allow
/// its environment. No parameter allows one.
///
/// The answer depends on no snapshot and names none.
#[utoipa::path(
    get,
    path = "/api/v1/proposal/package",
    operation_id = "getProposalPackage",
    tag = "proposals",
    params(PackageParams),
    responses(
        (
            status = 200,
            description = "The package, or the refusal, with the version of the tool and no snapshot.",
            body = VersionEnvelope<PackageAnswer>
        ),
        Invalid,
        NotStored,
        Refused
    )
)]
pub(crate) async fn read(
    _ready: Ready,
    State(state): State<AppState>,
    params: Params,
) -> Result<Response, Problem> {
    let id = params.required(ID_PARAM)?.to_owned();
    let configuration = state.export_configuration().clone();
    stored::read(&state, move |stored| {
        let data = answer(stored::find(stored, &id)?, &configuration).map_err(|error| {
            tracing::error!(reason = %error, "a package could not be rendered");
            Problem::from(ProblemKind::Internal)
        })?;
        Ok(respond::json_document(&VersionEnvelope {
            tool_version: TOOL_VERSION.to_owned(),
            data,
        }))
    })
    .await
}

#[cfg(test)]
mod tests {
    use target_proposal::{Proposal, ReadError, WorkloadKind};

    use super::*;

    /// Every id is the one of the command, and every refusal says what it concerns.
    #[test]
    fn reasons_are_those_of_the_command() {
        let invalid = Proposal::from_yaml("kind: Pod").expect_err("not a proposal");
        let ReadError::Invalid(reasons) = invalid.clone() else {
            panic!("a document of another shape: {invalid:?}");
        };
        for (refusal, field) in [
            (Refusal::Unreadable(ReadError::Unreadable("x".into())), ""),
            (Refusal::Invalid(reasons.clone()), reasons[0].field.as_str()),
            (
                Refusal::Incomplete(reasons.clone()),
                reasons[0].field.as_str(),
            ),
            (
                Refusal::UnsupportedFault {
                    found: "pod-cpu-hog".to_owned(),
                },
                "fault.kind",
            ),
            (
                Refusal::UnsupportedParameter(vec![UnsupportedParameter::Kind(
                    WorkloadKind::DaemonSet,
                )]),
                "workload.kind",
            ),
            (
                Refusal::EnvironmentNotAllowed {
                    environment: "production".to_owned(),
                    list_is_empty: true,
                },
                "workload.environment",
            ),
            (
                Refusal::LitmusVersionMismatch {
                    asked: "2.0.0".to_owned(),
                },
                "executionRequirements.litmusVersion",
            ),
        ] {
            let reason = PackageRefusalReason::from(&refusal);
            assert_eq!(
                serde_json::to_value(reason).expect("JSON"),
                refusal.id(),
                "{refusal:?}"
            );
            let concerned = concerned(&refusal);
            assert_eq!(concerned[0].field, field, "{refusal:?}");
            assert!(!concerned[0].message.is_empty());
        }
    }
}
