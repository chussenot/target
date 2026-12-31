//! `GET /api/v1/proposals` (spec `http-api`, "Stored proposals list endpoint"): the stored
//! proposals, each with its three facts, as `target proposal status` gives them.
//!
//! | Parameter | Value |
//! |---|---|
//! | `ref` | optional: keeps the proposals whose origin names this target |
//! | `snapshot` | optional: the snapshot the origins are compared with |
//!
//! Without a proposals directory the lists are empty and the answer says why.

use axum::extract::State;
use axum::response::Response;

use target_core::dto::Envelope;
use target_core::normalize::normalized_ref;
use utoipa::IntoParams;

use super::{Routes, dossier};
use crate::proposal::directory::StoredProposals;
use crate::proposal::status::{NO_DIRECTORY, ProposalsReport, report};
use crate::serve::extract::{Params, Pinned, echo};
use crate::serve::openapi::{Invalid, Missing, Refused, SnapshotParam};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::state::AppState;
use crate::serve::{respond, stored};

/// The name of the parameter that names a target.
pub const REF_PARAM: &str = dossier::REF_PARAM;

/// The route of the stored proposals.
pub fn routes() -> Routes {
    Routes::new().get("/proposals", list)
}

/// The parameters of the list.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProposalsParams {
    /// Keeps the proposals whose origin names this entity ref, which must be in the snapshot.
    /// The other lists are kept whole: their files name no target. Without the parameter every
    /// stored proposal is listed, those whose target left the snapshot included.
    #[param(rename = "ref", example = "component:default/orders")]
    pub entity_ref: Option<String>,
}

fn as_id(written: &str) -> String {
    normalized_ref(written).unwrap_or_else(|| written.trim().to_lowercase())
}

/// The target asked, as the snapshot writes it.
fn target_of(params: &Params, pinned: &Pinned) -> Result<Option<String>, Problem> {
    let Some(asked) = params.one(REF_PARAM)? else {
        return Ok(None);
    };
    if asked.trim().is_empty() {
        return Err(Problem::invalid_parameter(REF_PARAM, "an empty value"));
    }
    let id = as_id(asked);
    if pinned
        .snapshot
        .content
        .nodes
        .iter()
        .any(|node| node.id == id)
    {
        Ok(Some(id))
    } else {
        Err(Problem::new(ProblemKind::NotFound).with_detail(format!(
            "`{}` is not an entity of the snapshot",
            echo(asked)
        )))
    }
}

/// The stored proposals, with their three facts.
///
/// Each proposal of the proposals directory with its file, id, digest, title, target and label,
/// and three facts that are read separately: whether it is complete, whether the label it comes
/// from still holds on the snapshot, and its results. Nothing is stored: the directory is read
/// at each request and never written. The files that could not be read are listed apart, with
/// their reasons. The document `target proposal status --format json` prints.
///
/// The texts of a proposal are those of its file, which anybody who can write in the directory
/// wrote: show them as text.
#[utoipa::path(
    get,
    path = "/api/v1/proposals",
    operation_id = "listProposals",
    tag = "proposals",
    params(ProposalsParams, SnapshotParam),
    responses(
        (
            status = 200,
            description = "The stored proposals, sorted by id. Without a proposals directory every list is empty, and `data.noDirectory` says so.",
            body = Envelope<ProposalsReport>
        ),
        Invalid,
        Missing,
        Refused
    )
)]
pub(crate) async fn list(
    pinned: Pinned,
    State(state): State<AppState>,
    params: Params,
) -> Result<Response, Problem> {
    let target = target_of(&params, &pinned)?;
    stored::read(&state, move |stored| {
        let served = Some((&*pinned.snapshot, &*pinned.analysis));
        let mut listed = match stored {
            Some(stored) => report(stored, served),
            None => ProposalsReport {
                no_directory: Some(NO_DIRECTORY.to_owned()),
                ..report(&StoredProposals::default(), served)
            },
        };
        // After the report: a result of a proposal that is left out still has its proposal.
        if let Some(target) = target {
            listed
                .proposals
                .retain(|proposal| as_id(&proposal.target_ref) == target);
        }
        Ok(respond::json(&pinned, &pinned.envelope(listed)))
    })
    .await
}
