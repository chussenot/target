//! How a handler answers from a pinned snapshot. Every such response says which snapshot it
//! was computed from: in its envelope, and to the request log.

use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use target_core::model::SnapshotId;

use super::problem::{Problem, ProblemKind};
use super::state::Pinned;

/// The media type of a successful JSON response.
pub const JSON: &str = "application/json";

/// The media type of a Markdown response.
pub const MARKDOWN: &str = "text/markdown; charset=utf-8";

/// The media type of a YAML response (RFC 9512, which gives it no `charset`).
pub const YAML: &str = "application/yaml";

/// The response header that carries the snapshot id of a response that is not JSON and so
/// has no envelope to carry it.
pub const SNAPSHOT_HEADER: HeaderName = HeaderName::from_static("x-target-snapshot");

/// The snapshot a response was computed from, carried by the response for the request log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnsweredFrom(pub SnapshotId);

/// A `200` whose body is `document`, a document computed from `pinned`: one of the reports
/// of `target-core`, which are whole envelopes, or [`Pinned::envelope`] around a payload.
/// The same document the `--format json` of the matching command prints.
pub fn json<T: Serialize>(pinned: &Pinned, document: &T) -> Response {
    answered_from(json_document(document), pinned)
}

/// A `200` whose body is `document`, a document that was not computed from the snapshot
/// the service serves: the diff of two stored snapshots.
pub fn json_document<T: Serialize>(document: &T) -> Response {
    let Ok(body) = serde_json::to_vec(document) else {
        return ProblemKind::Internal.into_response();
    };
    let mut response = (StatusCode::OK, body).into_response();
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(JSON));
    response
}

/// The same response, marked as computed from `pinned`. For a response that is not JSON.
pub fn answered_from(mut response: Response, pinned: &Pinned) -> Response {
    response
        .extensions_mut()
        .insert(AnsweredFrom(pinned.id().clone()));
    response
}

/// A `200` whose body is `text`, a Markdown document computed from `pinned`. The snapshot
/// id travels in `X-Target-Snapshot`.
pub fn markdown(pinned: &Pinned, text: String) -> Response {
    without_envelope(pinned, MARKDOWN, text)
}

/// The same for a YAML document.
pub fn yaml(pinned: &Pinned, text: String) -> Response {
    without_envelope(pinned, YAML, text)
}

fn without_envelope(pinned: &Pinned, media_type: &'static str, text: String) -> Response {
    let mut response = (StatusCode::OK, text).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(media_type));
    // An id is 64 hexadecimal digits: always a header value.
    if let Ok(id) = HeaderValue::from_str(pinned.id().as_str()) {
        headers.insert(SNAPSHOT_HEADER, id);
    }
    answered_from(response, pinned)
}

/// Runs `work` on a thread that serves no request, and gives what it made. A handler reads
/// a report this way: the executor keeps answering while a large one is built.
///
/// # Errors
///
/// A `500` when the work panicked. The reason goes to the log, by the panic hook.
pub async fn off_the_executor<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Problem> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| ProblemKind::Internal.into())
}
