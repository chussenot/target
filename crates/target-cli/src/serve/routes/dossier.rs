//! `GET /api/v1/dossier` (spec `http-api`, "Dossier in Markdown over HTTP"; spec
//! `target-dossier`): the dossier of one target, the document `target dossier` prints.
//!
//! | Parameter | Value |
//! |---|---|
//! | `ref` | required: the entity ref of a Component, an API or a Resource. A query parameter, never a path segment: a ref holds `:` and `/` |
//! | `format` | `json` (default) or `md` |
//! | `snapshot` | optional: the snapshot to answer from |
//!
//! With `format=md` the body is Markdown, the bytes `target dossier --format md` prints,
//! and the snapshot id travels in `X-Target-Snapshot`. An error is a problem document
//! whatever the format.

use axum::Router;
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;

use target_core::dossier::{self, DossierError};

use crate::serve::extract::{Params, Pinned, echo};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;
use crate::serve::state::AppState;

/// The name of the parameter that names an entity.
pub const REF_PARAM: &str = "ref";
/// The name of the parameter that chooses the form of a dossier.
pub const FORMAT_PARAM: &str = "format";

/// The route of the dossier.
pub fn router() -> Router<AppState> {
    Router::new().route("/dossier", get(read))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Json,
    Markdown,
}

fn format_of(params: &Params) -> Result<Format, Problem> {
    match params.one(FORMAT_PARAM)? {
        None | Some("json") => Ok(Format::Json),
        Some("md") => Ok(Format::Markdown),
        Some(_) => Err(Problem::invalid_parameter(FORMAT_PARAM, "`json` or `md`")),
    }
}

/// Why no dossier was made, in the words of the service: what the client sent is repeated
/// bounded and escaped, and the snapshot id is in no detail.
fn refused(error: &DossierError) -> Problem {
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

async fn read(
    pinned: Pinned,
    State(state): State<AppState>,
    params: Params,
) -> Result<Response, Problem> {
    let format = format_of(&params)?;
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
                let mut made = made;
                made.snapshot = pinned.info();
                respond::json(&pinned, &made)
            }
            // The bytes of the command: the Markdown of the document, as the command
            // limits its lists.
            Format::Markdown => respond::markdown(
                &pinned,
                dossier::document(&made, dossier::DEFAULT_LIST_LIMIT).to_markdown(),
            ),
        })
    })
    .await?
}
