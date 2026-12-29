//! `GET /api/v1/snapshots` (spec `http-api`, "Snapshot list endpoint"): the snapshots of
//! the data directory, newest last-seen first, and which one the service serves. Nothing
//! from inside a snapshot.
//!
//! | Parameter | Value |
//! |---|---|
//! | `snapshot` | optional: the snapshot whose envelope the response carries |
//!
//! The list is whole: a data directory keeps a bounded number of snapshots (retention), so
//! the endpoint takes no `limit` and no `cursor`.

use axum::Router;
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;

use target_core::dto::snapshots::SnapshotEntry;

use crate::serve::extract::Pinned;
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;
use crate::serve::state::AppState;
use crate::store::{ListEntry, StoreError};

/// The route of the snapshot listing.
pub fn router() -> Router<AppState> {
    Router::new().route("/snapshots", get(snapshots))
}

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

async fn snapshots(pinned: Pinned, State(state): State<AppState>) -> Result<Response, Problem> {
    let stored = stored(&state).await?;
    // The one unpinned requests are answered from, whatever this request is pinned to.
    let served = state.current().map(|current| current.id().clone());
    let entries: Vec<SnapshotEntry> = stored
        .into_iter()
        .map(|entry| SnapshotEntry {
            served: served.as_ref() == Some(&entry.id),
            id: entry.id,
            first_ingested_at: entry.first_ingested,
            last_seen_at: entry.last_seen.to_string(),
            tool_version: entry.tool_version,
            nodes: count(entry.nodes),
            edges: count(entry.edges),
            drift: entry.drift,
            latest: entry.latest,
        })
        .collect();
    Ok(respond::json(&pinned, &pinned.envelope(entries)))
}

/// The listing of the data directory, read on a thread that serves no request. A service
/// without a data directory stores nothing.
async fn stored(state: &AppState) -> Result<Vec<ListEntry>, Problem> {
    let Some(store) = state.store().cloned() else {
        return Ok(Vec::new());
    };
    let place = state
        .store_place()
        .ok_or_else(|| Problem::busy(state.limits().retry_after_seconds))?;
    let listed: Result<Vec<ListEntry>, StoreError> = respond::off_the_executor(move || {
        // Held until the directory is read, whatever becomes of the request.
        let _place = place;
        store.list()
    })
    .await?;
    listed.map_err(|error| {
        // The reason names files of this machine: to the log, never to the client.
        tracing::error!(reason = %error, "the snapshots of the data directory cannot be listed");
        ProblemKind::Internal.into()
    })
}
