//! The routes of the service, one module per resource (spec `http-api`, "Read-only GET
//! endpoint set").
//!
//! | Route | Module |
//! |---|---|
//! | `/healthz`, `/readyz` | [`health`] |
//! | `/api/v1/snapshots`, `/api/v1/snapshots/diff` | [`snapshots`] |
//! | `/api/v1/coverage` | [`coverage`] |
//! | `/api/v1/targets` | [`targets`] |
//! | `/api/v1/dossier` | [`dossier`] |
//! | `/api/v1/graph/neighborhood`, `/api/v1/graph/path`, `/api/v1/graph/overview` | [`graph`] |
//! | `/api/v1/whatif` | [`whatif`] |
//! | `/api/v1/proposal` | [`proposal`] |
//! | `/api/v1/proposal/package` | [`package`] |
//! | `/api/v1/proposals` | [`proposals`] |
//! | `/api/v1/results` | [`results`] |
//! | `/api/v1/openapi.json` | [`openapi`] |
//!
//! A resource module exposes `pub fn routes() -> Routes` with its `GET` routes, written
//! relative to `/api/v1` (`/targets`, `/graph/path`). Its handlers take the shared
//! extractors of `super::extract` and answer with `super::respond::json` or a
//! `super::problem::Problem`. Authentication, the method check, the timeout and the request
//! record are layers of `super::app`: a handler does none of that.
//!
//! A handler carries `#[utoipa::path]`, which describes it for the OpenAPI document
//! (`super::openapi`), and is named there in `paths(...)`. [`Routes`] keeps the path of every
//! route it is given: the contract test compares that list with the paths of the document,
//! so a route cannot be served without being described, nor described without being served.

use axum::Router;
use axum::handler::Handler;
use axum::routing::get;

use super::state::AppState;

pub mod coverage;
pub mod dossier;
pub mod graph;
pub mod health;
pub mod openapi;
pub mod package;
pub mod proposal;
pub mod proposals;
pub mod results;
pub mod snapshots;
pub mod targets;
pub mod whatif;

/// The prefix of every route of the API.
pub const API_V1: &str = "/api/v1";

/// Routes under `/api/v1`, and their paths. The only way to add a route is [`Routes::get`],
/// which records its path: the list is what the router answers, not a copy of it.
#[derive(Debug, Default)]
pub struct Routes {
    router: Router<AppState>,
    paths: Vec<&'static str>,
}

impl Routes {
    /// No route.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same routes and `GET path`, a path relative to `/api/v1`.
    #[must_use]
    pub fn get<H, T>(mut self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.router = self.router.route(path, get(handler));
        self.paths.push(path);
        self
    }

    /// The routes of both.
    #[must_use]
    pub fn merge(mut self, other: Self) -> Self {
        self.router = self.router.merge(other.router);
        self.paths.extend(other.paths);
        self
    }

    /// The full path of every route, sorted: `/api/v1/targets`.
    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .paths
            .iter()
            .map(|path| format!("{API_V1}{path}"))
            .collect();
        paths.sort();
        paths
    }

    /// The router of these routes, to nest under `/api/v1`.
    pub fn into_router(self) -> Router<AppState> {
        self.router
    }
}

/// Every route under `/api/v1`. A resource is added by merging its routes here.
#[must_use]
pub fn api_v1() -> Routes {
    Routes::new()
        .merge(snapshots::routes())
        .merge(coverage::routes())
        .merge(targets::routes())
        .merge(dossier::routes())
        .merge(graph::routes())
        .merge(whatif::routes())
        .merge(proposal::routes())
        .merge(package::routes())
        .merge(proposals::routes())
        .merge(results::routes())
        .merge(openapi::routes())
}
