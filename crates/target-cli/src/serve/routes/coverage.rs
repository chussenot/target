//! `GET /api/v1/coverage` (spec `catalog-coverage`): the coverage report of the snapshot,
//! the document `target coverage --format json` prints.
//!
//! | Parameter | Value |
//! |---|---|
//! | `snapshot` | optional: the snapshot to answer from |

use axum::response::Response;

use target_core::coverage;

use super::Routes;
use crate::serve::extract::Pinned;
use crate::serve::openapi::{Invalid, Missing, Refused, SnapshotParam};
use crate::serve::problem::Problem;
use crate::serve::respond;
use target_core::dto::Envelope;
use target_core::dto::coverage::Coverage;

/// The route of the coverage report.
pub fn routes() -> Routes {
    Routes::new().get("/coverage", report)
}

/// The coverage report of a snapshot.
///
/// What the catalog declares and what it leaves out: the entities by kind and type, the
/// declared dependency edges, the API definitions, the relations, the findings, the
/// attributes and the excluded types. The document `target coverage --format json` prints.
#[utoipa::path(
    get,
    path = "/api/v1/coverage",
    operation_id = "getCoverage",
    tag = "analysis",
    params(SnapshotParam),
    responses(
        (status = 200, description = "The coverage report, in the envelope of its snapshot.", body = Envelope<Coverage>),
        Invalid,
        Missing,
        Refused
    )
)]
pub(crate) async fn report(pinned: Pinned) -> Result<Response, Problem> {
    respond::off_the_executor(move || {
        let report = coverage::report(&pinned.snapshot, pinned.config());
        respond::json(&pinned, &pinned.stamped(report))
    })
    .await
}
