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
//!
//! `GET /api/v1/snapshots/diff` (spec `http-api`, "Snapshot diff endpoint"; spec
//! `snapshot-management`, "Snapshot diff as set arithmetic"): the diff of two stored
//! snapshots, the document `target diff --format json` prints.
//!
//! | Parameter | Value |
//! |---|---|
//! | `from` | required: the id of snapshot A, the one compared from |
//! | `to` | required: the id of snapshot B, the one compared to |
//! | `snapshot` | optional and checked like everywhere else; the diff does not read it |
//!
//! An id and nothing else: never `latest`, never a path. The two snapshots are read from
//! the data directory, whether the service holds their analysis or not. The body names them
//! as `from` and `to` and has no `snapshot` and no `analysis` member: it reads no analysis,
//! and it must be the same bytes for the same pair on every request, which the last-seen
//! time of a snapshot and the snapshot the service happens to serve would break.

use axum::extract::State;
use axum::response::Response;

use target_core::dto::snapshots::SnapshotEntry;

use target_core::diff;
use target_core::model::SnapshotId;

use super::Routes;
use crate::serve::extract::{Params, Pinned, Ready, pinned_of};
use crate::serve::openapi::{Invalid, Missing, Refused, SnapshotParam};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;
use crate::serve::state::AppState;
use crate::store::{ListEntry, Selected, Selector, SnapshotStore, StoreError};
use target_core::dto::Envelope;
use target_core::dto::diff::DiffReport;
use utoipa::IntoParams;

/// The name of the parameter that names snapshot A of a diff.
pub const FROM_PARAM: &str = "from";
/// The name of the parameter that names snapshot B of a diff.
pub const TO_PARAM: &str = "to";

/// The parameters of a diff.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DiffParams {
    /// The id of snapshot A, the one compared from: 64 lower-case hexadecimal characters.
    #[param(pattern = "^[0-9a-f]{64}$", min_length = 64, max_length = 64)]
    pub from: String,
    /// The id of snapshot B, the one compared to: 64 lower-case hexadecimal characters.
    #[param(pattern = "^[0-9a-f]{64}$", min_length = 64, max_length = 64)]
    pub to: String,
}

/// The routes of the snapshot listing and of the diff.
pub fn routes() -> Routes {
    Routes::new()
        .get("/snapshots", snapshots)
        .get("/snapshots/diff", compare)
}

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

/// The snapshots of the data directory.
///
/// Every stored snapshot, newest last-seen first, with its counts, and which one the service
/// answers unpinned requests from. Nothing from inside a snapshot. The list is whole: a
/// data directory keeps a bounded number of snapshots, so there is no `limit` and no
/// `cursor`. `snapshot` chooses the envelope only.
#[utoipa::path(
    get,
    path = "/api/v1/snapshots",
    operation_id = "listSnapshots",
    tag = "snapshots",
    params(SnapshotParam),
    responses(
        (status = 200, description = "The stored snapshots, in the envelope of the snapshot served.", body = Envelope<Vec<SnapshotEntry>>),
        Invalid,
        Missing,
        Refused
    )
)]
pub(crate) async fn snapshots(
    pinned: Pinned,
    State(state): State<AppState>,
) -> Result<Response, Problem> {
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

/// The id a parameter of the diff names.
fn id_of(params: &Params, name: &str) -> Result<SnapshotId, Problem> {
    params
        .required(name)?
        .parse()
        .map_err(|_| Problem::invalid_parameter(name, "not a snapshot id: 64 hexadecimal digits"))
}

/// Why a stored snapshot could not be read, for the client: one the data directory does
/// not hold is a `404`; anything else is a failure of the service, said in its log.
fn unreadable(error: &StoreError, name: &str) -> Problem {
    if matches!(error, StoreError::UnknownSnapshot { .. }) {
        Problem::new(ProblemKind::NotFound).with_detail(format!(
            "`{name}`: the data directory stores no such snapshot"
        ))
    } else {
        tracing::error!(reason = %error, "a stored snapshot cannot be read for a diff");
        ProblemKind::Internal.into()
    }
}

fn stored_snapshot(store: &SnapshotStore, id: SnapshotId, name: &str) -> Result<Selected, Problem> {
    store
        .select(&Selector::Id(id))
        .map_err(|error| unreadable(&error, name))
}

/// The diff of two stored snapshots.
///
/// Set arithmetic over two contents: the nodes, edges, definition records and findings
/// that were added, removed or changed from `from` to `to`. The document `target diff
/// --format json` prints. It is the one data response without the envelope: it compares
/// two snapshots, named `from` and `to`, so it has no `snapshot` member, and it reads no
/// analysis, so it has no `analysis` member. The same pair gives the same bytes on every
/// request. `snapshot` is checked like everywhere else and not read.
#[utoipa::path(
    get,
    path = "/api/v1/snapshots/diff",
    operation_id = "diffSnapshots",
    tag = "snapshots",
    params(DiffParams, SnapshotParam),
    responses(
        (status = 200, description = "The diff document: `from`, `to` and `data`, without `snapshot` and `analysis`.", body = DiffReport),
        Invalid,
        Missing,
        Refused
    )
)]
pub(crate) async fn compare(
    _ready: Ready,
    State(state): State<AppState>,
    params: Params,
) -> Result<Response, Problem> {
    // Checked like on every endpoint, and not read.
    pinned_of(&state, &params)?;
    let from = id_of(&params, FROM_PARAM)?;
    let to = id_of(&params, TO_PARAM)?;
    let Some(store) = state.store().cloned() else {
        // A service without a data directory stores nothing.
        return Err(Problem::new(ProblemKind::NotFound).with_detail(format!(
            "`{FROM_PARAM}`: the data directory stores no such snapshot"
        )));
    };
    let place = state
        .store_place()
        .ok_or_else(|| Problem::busy(state.limits().retry_after_seconds))?;
    respond::off_the_executor(move || {
        // Held until the two files are read and compared, whatever becomes of the request.
        let _place = place;
        let from = stored_snapshot(&store, from, FROM_PARAM)?;
        let to = stored_snapshot(&store, to, TO_PARAM)?;
        Ok(respond::json_document(&diff::report(
            &from.snapshot,
            &to.snapshot,
        )))
    })
    .await?
}
