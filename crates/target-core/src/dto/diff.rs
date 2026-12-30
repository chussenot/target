//! The diff document (spec `snapshot-management`, "Snapshot diff as set arithmetic" and
//! "Diff reports changed records"): what two snapshots hold that the other does not, by
//! id.
//!
//! A diff is set arithmetic over two contents. It reads no projection and computes no
//! metric: it says which records were added, removed or changed, and nothing of what that
//! means for an analysis.
//!
//! The two snapshots are `from` (A, the first argument) and `to` (B, the second). A record
//! present only in A is **removed**, one present only in B is **added**, and one present in
//! both whose canonical records differ is **changed**, with the names of the fields that
//! differ. Every list is sorted by id.

use serde::{Deserialize, Serialize};

use super::SnapshotInfo;
use crate::model::Finding;

/// The diff of two snapshots, as `target diff --format json` prints it.
///
/// Not an [`Envelope`](super::Envelope): a diff reads two snapshots and no analysis
/// configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiffReport {
    /// The version of the tool that computed the diff.
    pub tool_version: String,
    /// Snapshot A: what the other is compared with.
    pub from: SnapshotInfo,
    /// Snapshot B.
    pub to: SnapshotInfo,
    /// The diff itself.
    pub data: Diff,
}

/// What two contents hold that the other does not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Diff {
    /// Whether the two snapshots have the same id: every list is then empty.
    pub same_snapshot: bool,
    /// The model schema versions, when they differ.
    #[schema(required)]
    pub schema_version: Option<SchemaVersionChange>,
    /// The nodes, by node id.
    pub nodes: RecordChanges,
    /// The edges, by edge id: `source class target`.
    pub edges: RecordChanges,
    /// The API definition records, by the node id of their API.
    pub definitions: RecordChanges,
    /// The findings. A finding is its kind, subject and detail together: one is added or
    /// removed, never changed.
    pub findings: FindingChanges,
    /// The entity kinds whose number of entities seen differs, ignored kinds included, by
    /// kind.
    pub kind_counts: Vec<KindCountChange>,
}

/// The model schema versions of two snapshots that differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SchemaVersionChange {
    /// The version of A.
    pub from: u32,
    /// The version of B.
    pub to: u32,
}

/// The records of one sort that differ between two snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordChanges {
    /// The ids present only in B, sorted.
    pub added: Vec<String>,
    /// The ids present only in A, sorted.
    pub removed: Vec<String>,
    /// The ids present in both whose canonical records differ, sorted by id.
    pub changed: Vec<ChangedRecord>,
}

impl RecordChanges {
    /// Whether nothing was added, removed or changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

/// One record present in both snapshots whose canonical records differ.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangedRecord {
    /// The id of the record.
    pub id: String,
    /// The names of the fields that differ, as the snapshot writes them, in the order of
    /// the record.
    pub fields: Vec<String>,
}

/// The findings that differ between two snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FindingChanges {
    /// The findings present only in B, by kind, subject and detail.
    pub added: Vec<Finding>,
    /// The findings present only in A, by kind, subject and detail.
    pub removed: Vec<Finding>,
}

impl FindingChanges {
    /// Whether no finding was added or removed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }
}

/// One entity kind whose number of entities seen differs. A kind one snapshot does not
/// count has zero there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KindCountChange {
    /// The kind, as the snapshot writes it.
    pub kind: String,
    /// The number of entities of the kind A saw.
    pub from: u64,
    /// The number of entities of the kind B saw.
    pub to: u64,
}

impl Diff {
    /// Whether the diff holds nothing: no record, no finding, no count and no schema
    /// version differs. True exactly when the two contents are equal.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.schema_version.is_none()
            && self.nodes.is_empty()
            && self.edges.is_empty()
            && self.definitions.is_empty()
            && self.findings.is_empty()
            && self.kind_counts.is_empty()
    }
}
