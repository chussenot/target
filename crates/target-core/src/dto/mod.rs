//! The response types shared by the CLI's JSON output and the HTTP API
//! (`docs/architecture.md` §7). Every response is an [`Envelope`]: the snapshot it was read
//! from, the analysis configuration in force, then the data.
//!
//! A response holds no floating-point value and no time other than what the snapshot itself
//! records: the same snapshot, tool version and configuration serialize to the same bytes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::AnalysisConfig;
use crate::model::{Snapshot, SnapshotId};

pub mod coverage;

/// The snapshot a response was read from.
///
/// The last-seen time of `docs/architecture.md` §7 is not here: the store keeps it outside
/// the snapshot and it moves at every ingest of an unchanged catalog, so it cannot be part
/// of an output that is the same for the same snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotInfo {
    /// The snapshot id.
    pub id: SnapshotId,
    /// When the content was first ingested, as the snapshot records it.
    pub first_ingested_at: String,
    /// The version of the tool that made the snapshot.
    pub tool_version: String,
    /// The catalog the entities were read from, or `file`.
    pub catalog_url: String,
    /// The entity kinds the ingest read in full.
    pub kinds_ingested: Vec<String>,
    /// Whether the catalog was seen to change during the ingest.
    pub drift: bool,
}

impl SnapshotInfo {
    /// What a response says of `snapshot`.
    #[must_use]
    pub fn of(snapshot: &Snapshot) -> Self {
        Self {
            id: snapshot.id.clone(),
            first_ingested_at: snapshot.meta.ingested_at.clone(),
            tool_version: snapshot.meta.tool_version.clone(),
            catalog_url: snapshot.meta.catalog_url.clone(),
            kinds_ingested: snapshot.meta.kinds_ingested.clone(),
            drift: snapshot.meta.drift,
        }
    }
}

/// The analysis configuration a response was computed with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalysisInfo {
    /// The excluded component types, sorted. Exact type names.
    pub excluded_types: Vec<String>,
    /// The number of components each excluded type excludes in this snapshot. A type that
    /// matches no component has a count of zero.
    pub excluded_counts: BTreeMap<String, u64>,
}

impl AnalysisInfo {
    /// The configuration, with the number of components of `snapshot` each type excludes.
    #[must_use]
    pub fn of(config: &AnalysisConfig, snapshot: &Snapshot) -> Self {
        let mut excluded_counts: BTreeMap<String, u64> = config
            .excluded_types
            .iter()
            .map(|excluded| (excluded.clone(), 0))
            .collect();
        for node in &snapshot.content.nodes {
            if node.kind != "component" {
                continue;
            }
            if let Some(count) = node
                .entity_type
                .as_ref()
                .and_then(|declared| excluded_counts.get_mut(declared))
            {
                *count += 1;
            }
        }
        Self {
            excluded_types: config.excluded_types.iter().cloned().collect(),
            excluded_counts,
        }
    }
}

/// One response: where it was read from, how it was computed, and what it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Envelope<T> {
    /// The version of the tool that computed the response.
    pub tool_version: String,
    /// The snapshot the response was read from.
    pub snapshot: SnapshotInfo,
    /// The analysis configuration in force.
    pub analysis: AnalysisInfo,
    /// The response itself.
    pub data: T,
}
