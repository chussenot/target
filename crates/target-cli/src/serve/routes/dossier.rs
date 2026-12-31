//! `GET /api/v1/dossier` (spec `http-api`, "Dossier in Markdown over HTTP"; spec
//! `target-dossier`): the dossier of one target, the document `target dossier` prints.
//!
//! | Parameter | Value |
//! |---|---|
//! | `ref` | required: the entity ref of a Component, an API or a Resource. A query parameter, never a path segment: a ref holds `:` and `/` |
//! | `format` | `json` (default) or `md` |
//! | `listLimit` | 1 to 500, default 20: the most items of a list |
//! | `snapshot` | optional: the snapshot to answer from |
//!
//! With `format=md` the body is Markdown, the bytes `target dossier --format md` prints,
//! and the snapshot id travels in `X-Target-Snapshot`. An error is a problem document
//! whatever the format.
//!
//! The dossier of a hub lists the thousands of entities of its blast radius (spec
//! `http-api`, "Dossier lists bounded over HTTP"). In the JSON body every list that stands
//! beside its count holds its first `listLimit` items and the count stays exact; in
//! Markdown `listLimit` is the `--list-limit` of the command. The command keeps whole lists
//! in JSON.

use axum::extract::State;
use axum::response::Response;

use target_core::dossier::{self, DossierError};

use super::Routes;
use crate::serve::extract::{Params, Pinned, echo};
use crate::serve::openapi::{Invalid, Missing, Refused, SnapshotParam};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;
use crate::serve::state::AppState;
use target_core::dto::dossier::Dossier;
use utoipa::{IntoParams, ToSchema};

/// The name of the parameter that names an entity.
pub const REF_PARAM: &str = "ref";
/// The name of the parameter that chooses the form of a dossier.
pub const FORMAT_PARAM: &str = "format";
/// The name of the parameter that bounds the lists of a dossier.
pub const LIST_LIMIT_PARAM: &str = "listLimit";
/// The items of a list when `listLimit` is not given: the list limit of the command.
pub const DEFAULT_LIST_LIMIT: usize = dossier::DEFAULT_LIST_LIMIT;
/// The most items of a list.
pub const MAX_LIST_LIMIT: usize = 500;

/// The route of the dossier.
pub fn routes() -> Routes {
    Routes::new().get("/dossier", read)
}

/// The form of a dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ToSchema)]
#[schema(rename_all = "lowercase")]
pub enum Format {
    /// The JSON document.
    Json,
    /// Markdown, rendered from the JSON document.
    #[schema(rename = "md")]
    Markdown,
}

/// The parameters of the dossier.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DossierParams {
    /// The entity ref of the target, `kind:namespace/name`: a Component, an API or a
    /// Resource of the dependency projection.
    #[param(rename = "ref", example = "resource:default/db")]
    pub entity_ref: String,
    /// The form of the response: the JSON document, or the Markdown rendered from it.
    /// Without the parameter: `json`.
    #[param(inline)]
    pub format: Option<Format>,
    /// The most items of a list. In JSON every list that stands beside its count (`ids`,
    /// `entities`, `operations`) holds its first `listLimit` items, and the count is the
    /// exact size of the whole list. In Markdown each list and table shows that many and
    /// says how many it leaves out.
    #[param(rename = "listLimit", default = 20, minimum = 1, maximum = 500)]
    pub list_limit: Option<u32>,
}

fn format_of(params: &Params) -> Result<Format, Problem> {
    match params.one(FORMAT_PARAM)? {
        None | Some("json") => Ok(Format::Json),
        Some("md") => Ok(Format::Markdown),
        Some(_) => Err(Problem::invalid_parameter(FORMAT_PARAM, "`json` or `md`")),
    }
}

fn list_limit_of(params: &Params) -> Result<usize, Problem> {
    match params.one(LIST_LIMIT_PARAM)? {
        None => Ok(DEFAULT_LIST_LIMIT),
        Some(value) => match value.parse::<usize>() {
            Ok(limit) if (1..=MAX_LIST_LIMIT).contains(&limit) => Ok(limit),
            _ => Err(Problem::invalid_parameter(
                LIST_LIMIT_PARAM,
                "a number from 1 to 500",
            )),
        },
    }
}

/// Why no dossier was made, in the words of the service: what the client sent is repeated
/// bounded and escaped, and the snapshot id is in no detail.
pub(super) fn refused(error: &DossierError) -> Problem {
    match error {
        DossierError::NotFound { entity_ref, .. } => Problem::new(ProblemKind::NotFound)
            .with_detail(format!(
                "`{}` is not an entity of the snapshot",
                echo(entity_ref)
            )),
        DossierError::NotATarget { entity_ref, kind } => Problem::invalid_parameter(
            REF_PARAM,
            &format!(
                "`{}` is a {kind}, and a {kind} is not a target: a dossier exists for a \
                 Component, an API or a Resource",
                echo(entity_ref),
                kind = echo(kind)
            ),
        ),
        DossierError::ExcludedType {
            entity_ref,
            excluded_type,
        } => Problem::invalid_parameter(
            REF_PARAM,
            &format!(
                "`{}` has the excluded type `{}`: its nodes are crossed by dependency chains \
                 and are never a target",
                echo(entity_ref),
                echo(excluded_type)
            ),
        ),
    }
}

/// The dossier of one target.
///
/// Why the target stands out, what requires it (an upper bound over declared dependencies),
/// what it requires itself, which surfaces to probe, what to ask and what the catalog
/// cannot tell. The document `target dossier` prints: its ten sections stand beside each
/// other, `snapshot` and `analysis` among them, and it has no `data` member. With
/// `format=md` the body is the Markdown rendering of that document and the snapshot id
/// travels in `X-Target-Snapshot`. An error is a problem document whatever the format.
///
/// A list that stands beside its count holds at most `listLimit` items, the first in
/// order, and the count is the exact size of the whole list: the dossier of a hub stays
/// small. The command prints the whole lists.
#[utoipa::path(
    get,
    path = "/api/v1/dossier",
    operation_id = "getDossier",
    tag = "analysis",
    params(DossierParams, SnapshotParam),
    responses(
        (
            status = 200,
            description = "The dossier: JSON by default, Markdown with `format=md`.",
            content(
                (Dossier = "application/json"),
                (String = "text/markdown")
            ),
            headers(
                ("X-Target-Snapshot" = String, description = "The id of the snapshot the dossier was read from. Present with `format=md`, where no JSON member can carry it.")
            )
        ),
        Invalid,
        Missing,
        Refused
    )
)]
pub(crate) async fn read(
    pinned: Pinned,
    State(state): State<AppState>,
    params: Params,
) -> Result<Response, Problem> {
    let format = format_of(&params)?;
    let list_limit = list_limit_of(&params)?;
    let entity_ref = params.required(REF_PARAM)?.to_owned();
    respond::off_the_executor(move || {
        let made = dossier::dossier(
            &pinned.snapshot,
            &pinned.analysis,
            &entity_ref,
            state.dossier_options(),
        )
        .map_err(|error| refused(&error))?;
        Ok(match format {
            Format::Json => {
                let mut made = dossier::bounded(made, list_limit);
                made.snapshot = pinned.info();
                respond::json(&pinned, &made)
            }
            // The bytes of the command: the Markdown of the whole document, as the
            // command limits its lists.
            Format::Markdown => {
                respond::markdown(&pinned, dossier::document(&made, list_limit).to_markdown())
            }
        })
    })
    .await?
}
