//! `GET /api/v1/coverage` (spec `catalog-coverage`): the coverage report of the snapshot,
//! the document `target coverage --format json` prints.
//!
//! | Parameter | Value |
//! |---|---|
//! | `snapshot` | optional: the snapshot to answer from |

use axum::Router;
use axum::response::Response;
use axum::routing::get;

use target_core::coverage;

use crate::serve::extract::Pinned;
use crate::serve::problem::Problem;
use crate::serve::respond;
use crate::serve::state::AppState;

/// The route of the coverage report.
pub fn router() -> Router<AppState> {
    Router::new().route("/coverage", get(report))
}

async fn report(pinned: Pinned) -> Result<Response, Problem> {
    respond::off_the_executor(move || {
        let report = coverage::report(&pinned.snapshot, pinned.config());
        respond::json(&pinned, &pinned.stamped(report))
    })
    .await
}
