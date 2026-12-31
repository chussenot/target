//! `GET /api/v1/results` (spec `http-api`, "Results endpoint"): the result documents of the
//! proposals directory that name one proposal.
//!
//! | Parameter | Value |
//! |---|---|
//! | `proposal` | the id of a proposal, stored or not |
//!
//! The answer depends on no snapshot: it carries the version of the tool alone. A result
//! changes no label and no rank.

use axum::extract::State;
use axum::response::Response;
use serde::Serialize;

use target_core::TOOL_VERSION;
use target_core::dto::VersionEnvelope;
use target_proposal::ExperimentResult;
use utoipa::openapi::Ref;
use utoipa::openapi::schema::RefBuilder;
use utoipa::{IntoParams, ToSchema};

use super::Routes;
use crate::proposal::directory::StoredProposals;
use crate::proposal::status::{NO_DIRECTORY, ResultVersion, results_of};
use crate::serve::extract::{Params, Ready};
use crate::serve::openapi::{Invalid, Refused};
use crate::serve::problem::Problem;
use crate::serve::splice::RESULT_SCHEMA;
use crate::serve::state::AppState;
use crate::serve::{respond, stored};

/// The name of the parameter that names a proposal.
pub const PROPOSAL_PARAM: &str = "proposal";

/// The route of the results.
pub fn routes() -> Routes {
    Routes::new().get("/results", list)
}

/// The parameters of the results.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ResultsParams {
    /// The id of a proposal. One that no result names, stored or not, gives an empty list.
    #[param(example = "tgt-hub-selector-97126965a5")]
    pub proposal: String,
}

/// The results of one proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResultsAnswer {
    /// The id asked.
    pub proposal_id: String,
    /// Its results: those of the version stored first, then by file name.
    pub results: Vec<ResultEntry>,
    /// Says that no proposals directory is configured, which is why the list is empty. Absent
    /// when one is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub no_directory: Option<String>,
}

/// One result file: what one run gave, observed once, in one environment. It changes no label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResultEntry {
    /// The name of the file.
    pub file: String,
    /// Whether the version that was run is the one stored. Absent when no stored proposal is
    /// served under the id.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub version: Option<ResultVersion>,
    /// The reading in a sentence.
    pub summary: String,
    /// The document of the file.
    #[schema(schema_with = result_schema)]
    pub result: ExperimentResult,
}

fn result_schema() -> Ref {
    RefBuilder::new()
        .ref_location_from_schema_name(RESULT_SCHEMA)
        .description(Some("The document of the file."))
        .build()
}

fn answer(stored: Option<&StoredProposals>, id: String) -> ResultsAnswer {
    let results = stored.map_or_else(Vec::new, |stored| {
        let proposal = stored
            .proposals
            .iter()
            .find(|stored| stored.proposal.id == id);
        results_of(&id, proposal, &stored.results)
            .into_iter()
            .map(|(stored, fact)| ResultEntry {
                file: fact.file,
                version: fact.version,
                summary: fact.summary,
                result: stored.result.clone(),
            })
            .collect()
    });
    ResultsAnswer {
        proposal_id: id,
        results,
        no_directory: stored.is_none().then(|| NO_DIRECTORY.to_owned()),
    }
}

/// The results of a stored proposal.
///
/// Every result file of the proposals directory that names the id, whole, with whether it was
/// made for the version that is stored or for another one. Each is what one run gave, observed
/// once, in one environment, by somebody else than TARGET: it changes no label and no rank.
///
/// The answer depends on no snapshot and names none. The texts are those of the files, which
/// anybody who can write in the directory wrote: show them as text.
#[utoipa::path(
    get,
    path = "/api/v1/results",
    operation_id = "listResults",
    tag = "proposals",
    params(ResultsParams),
    responses(
        (
            status = 200,
            description = "The results, with the version of the tool and no snapshot. An id with no result gives an empty list. Without a proposals directory the list is empty, and `data.noDirectory` says so.",
            body = VersionEnvelope<ResultsAnswer>
        ),
        Invalid,
        Refused
    )
)]
pub(crate) async fn list(
    _ready: Ready,
    State(state): State<AppState>,
    params: Params,
) -> Result<Response, Problem> {
    let id = params.required(PROPOSAL_PARAM)?.to_owned();
    stored::read(&state, move |stored| {
        Ok(respond::json_document(&VersionEnvelope {
            tool_version: TOOL_VERSION.to_owned(),
            data: answer(stored, id),
        }))
    })
    .await
}
