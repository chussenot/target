//! The snapshot listing of the HTTP service (spec `http-api`, "Snapshot list endpoint";
//! spec `snapshot-management`, "Snapshot listing"): what a data directory stores, and
//! nothing from inside a snapshot.

use serde::{Deserialize, Serialize};

use crate::model::SnapshotId;

/// One stored snapshot, as the listing describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotEntry {
    /// The snapshot id.
    pub id: SnapshotId,
    /// When the content was first ingested, as the snapshot records it.
    pub first_ingested_at: String,
    /// The time of the most recent ingest that produced this snapshot.
    pub last_seen_at: String,
    /// The version of the tool that made the snapshot.
    pub tool_version: String,
    /// The number of nodes.
    pub nodes: u64,
    /// The number of edges.
    pub edges: u64,
    /// Whether the catalog was seen to change during the ingest that made the snapshot.
    pub drift: bool,
    /// Whether this is the latest snapshot of the data directory.
    pub latest: bool,
    /// Whether this is the snapshot the service answers unpinned requests from.
    pub served: bool,
}
