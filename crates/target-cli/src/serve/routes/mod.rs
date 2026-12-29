//! The routes of the service, one module per resource (spec `http-api`, "Read-only GET
//! endpoint set").
//!
//! | Route | Module |
//! |---|---|
//! | `/healthz`, `/readyz` | [`health`] |
//! | `/api/v1/snapshots` | [`snapshots`] |
//! | `/api/v1/coverage` | [`coverage`] |
//! | `/api/v1/targets` | [`targets`] |
//! | `/api/v1/dossier` | [`dossier`] |
//!
//! A resource module exposes `pub fn router() -> Router<AppState>` with its `GET` routes,
//! written relative to `/api/v1` (`/targets`, `/graph/path`). Its handlers take the shared
//! extractors of `super::extract` and answer with `super::respond::json` or a
//! `super::problem::Problem`. Authentication, the method check, the timeout and the request
//! record are layers of `super::app`: a handler does none of that.

use axum::Router;

use super::state::AppState;

pub mod coverage;
pub mod dossier;
pub mod health;
pub mod snapshots;
pub mod targets;

/// Every route under `/api/v1`. A resource is added by merging its router here.
pub fn api_v1() -> Router<AppState> {
    Router::new()
        .merge(snapshots::router())
        .merge(coverage::router())
        .merge(targets::router())
        .merge(dossier::router())
}
