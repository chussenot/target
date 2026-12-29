//! How a handler answers from a pinned snapshot. Every such response says which snapshot it
//! was computed from: in its envelope, and to the request log.

use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use target_core::model::SnapshotId;

use super::problem::ProblemKind;
use super::state::Pinned;

/// The media type of a successful JSON response.
pub const JSON: &str = "application/json";

/// The snapshot a response was computed from, carried by the response for the request log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnsweredFrom(pub SnapshotId);

/// A `200` whose body is `document`, a document computed from `pinned`: one of the reports
/// of `target-core`, which are whole envelopes, or [`Pinned::envelope`] around a payload.
/// The same document the `--format json` of the matching command prints.
pub fn json<T: Serialize>(pinned: &Pinned, document: &T) -> Response {
    let Ok(body) = serde_json::to_vec(document) else {
        return ProblemKind::Internal.into_response();
    };
    let mut response = (StatusCode::OK, body).into_response();
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(JSON));
    answered_from(response, pinned)
}

/// The same response, marked as computed from `pinned`. For a response that is not JSON.
pub fn answered_from(mut response: Response, pinned: &Pinned) -> Response {
    response
        .extensions_mut()
        .insert(AnsweredFrom(pinned.id().clone()));
    response
}
