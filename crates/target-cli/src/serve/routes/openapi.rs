//! `GET /api/v1/openapi.json` (spec `http-api`, "OpenAPI document matches the handlers"):
//! the OpenAPI document of the service, the bytes of the committed
//! `openapi/target.openapi.json`.
//!
//! Under `/api/`: behind the token like every other route. It takes no parameter and reads
//! no snapshot, and like every route under `/api/v1` it answers `503` until the first
//! snapshot is loaded: before that the service says nothing of what it serves.

use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

use super::Routes;
use crate::serve::extract::Ready;
use crate::serve::openapi::{Refused, document_json};
use crate::serve::respond::JSON;

/// The route of the document.
pub fn routes() -> Routes {
    Routes::new().get("/openapi.json", read)
}

/// The OpenAPI document of this service.
///
/// The document the Backstage plugin generates its types from: generated from the handlers
/// that are served, and byte for byte the copy committed with the source. It has no envelope:
/// it describes the service, not a snapshot.
#[utoipa::path(
    get,
    path = "/api/v1/openapi.json",
    operation_id = "getOpenApi",
    tag = "contract",
    responses(
        (
            status = 200,
            description = "The OpenAPI document, as JSON.",
            body = Object,
            content_type = "application/json"
        ),
        Refused
    )
)]
pub(crate) async fn read(_ready: Ready) -> Response {
    let mut response = (StatusCode::OK, document_json()).into_response();
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(JSON));
    response
}
