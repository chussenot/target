//! The probes (spec `http-api`, "Health and readiness probes"). Outside `/api/`: they need
//! no token, and they say nothing but a status: no snapshot id, version, count or
//! configuration.

use axum::Router;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use crate::serve::respond::JSON;
use crate::serve::state::AppState;

/// The liveness probe.
pub const HEALTHZ: &str = "/healthz";
/// The readiness probe.
pub const READYZ: &str = "/readyz";

/// The two probes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(HEALTHZ, get(healthz))
        .route(READYZ, get(readyz))
}

fn status(status: StatusCode, body: &'static str) -> Response {
    let mut response = (status, body).into_response();
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(JSON));
    response
}

/// `200` whenever the process answers requests.
async fn healthz() -> Response {
    status(StatusCode::OK, r#"{"status":"ok"}"#)
}

/// `200` once a snapshot and its analysis are loaded, and from then on; `503` before.
async fn readyz(State(state): State<AppState>) -> Response {
    if state.is_ready() {
        status(StatusCode::OK, r#"{"status":"ready"}"#)
    } else {
        status(StatusCode::SERVICE_UNAVAILABLE, r#"{"status":"not ready"}"#)
    }
}
