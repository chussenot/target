//! The response types shared by the CLI's JSON output and the HTTP API
//! (`docs/explanation/architecture.md` §7). Every response is an [`Envelope`]: the snapshot it was read
//! from, the analysis configuration in force, then the data.
//!
//! A response holds no time other than what the snapshot itself records, and no
//! floating-point value other than a betweenness, which is rounded to 12 significant digits
//! and computed in a fixed order (`docs/explanation/decisions/0009-deterministic-betweenness.md`): the same
//! snapshot, tool version and configuration serialize to the same bytes.
//!
//! Every type here derives `utoipa::ToSchema`: the OpenAPI document of the HTTP service is
//! generated from the types that are serialized, with their doc comments as descriptions,
//! and the Backstage plugin generates its types from that document. So a doc comment here is
//! read by the users of the API, and the wording rules hold in it; two types of one name
//! need `#[schema(as = ...)]`, since a schema is stored under the name of its type; a member
//! that is always written, `null` included, is marked `#[schema(required)]`, and one that is
//! left out when absent `#[schema(nullable = false)]`. The exceptions are in [`proposal`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::{AnalysisConfig, Thresholds};
use crate::model::{Snapshot, SnapshotId};

pub mod coverage;
pub mod diff;
pub mod dossier;
pub mod graph;
pub mod proposal;
pub mod snapshots;
pub mod targets;
pub mod whatif;

/// The snapshot a response was read from.
///
/// The last-seen time of `docs/explanation/architecture.md` §7 is the one member only the HTTP service
/// writes: the store keeps it outside the snapshot and it moves at every ingest of an
/// unchanged catalog, so the output of a command, which is the same bytes for the same
/// snapshot, leaves it out. Everything else is the same in both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotInfo {
    /// The snapshot id.
    pub id: SnapshotId,
    /// When the content was first ingested, as the snapshot records it.
    pub first_ingested_at: String,
    /// The time of the most recent ingest that produced this snapshot. Written by the HTTP
    /// service only; absent from the output of a command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub last_seen_at: Option<String>,
    /// The version of the tool that made the snapshot: the one of the first ingest that
    /// produced this content.
    pub tool_version: String,
    /// The catalog the entities were read from by the first ingest that produced this
    /// content, or `file`. A later ingest of the same content from another source leaves the
    /// snapshot untouched and is not named here.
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
            last_seen_at: None,
            tool_version: snapshot.meta.tool_version.clone(),
            catalog_url: snapshot.meta.catalog_url.clone(),
            kinds_ingested: snapshot.meta.kinds_ingested.clone(),
            drift: snapshot.meta.drift,
        }
    }
}

/// The analysis configuration a response was computed with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalysisInfo {
    /// The excluded component types, sorted. Exact type names.
    pub excluded_types: Vec<String>,
    /// The number of components each excluded type excludes in this snapshot. A type that
    /// matches no component has a count of zero.
    pub excluded_counts: BTreeMap<String, u64>,
    /// The thresholds of the labels. Present in every response of a command and of the
    /// service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub thresholds: Option<ThresholdsInfo>,
    /// The configured platform entities, by ref. Present in every response of a command
    /// and of the service; empty when the operator marks none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub platform_entities: Option<Vec<String>>,
}

/// The thresholds of the labels, as a response prints them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThresholdsInfo {
    /// `p`: the top percent of a rank-based label.
    pub top_percent: u32,
    /// The fan-in floor.
    pub fan_in_floor: u64,
    /// The fan-out floor.
    pub fan_out_floor: u64,
    /// The transit floor, compared with a betweenness before normalization.
    pub transit_floor: u64,
    /// The potential-SPOF floor.
    pub potential_spof_floor: u64,
    /// `s`: the `separated` floor.
    pub separated_floor: u64,
}

impl From<Thresholds> for ThresholdsInfo {
    fn from(thresholds: Thresholds) -> Self {
        Self {
            top_percent: thresholds.top_percent,
            fan_in_floor: thresholds.fan_in_floor,
            fan_out_floor: thresholds.fan_out_floor,
            transit_floor: thresholds.transit_floor,
            potential_spof_floor: thresholds.potential_spof_floor,
            separated_floor: thresholds.separated_floor,
        }
    }
}

impl AnalysisInfo {
    /// The configuration of a response: the excluded types as [`AnalysisInfo::of`] gives
    /// them, the thresholds and the platform entities. Every response carries this one, so
    /// that the `analysis` member is the same on every endpoint answered from one snapshot
    /// (spec `http-api`, "Response envelope").
    #[must_use]
    pub fn with_labels(config: &AnalysisConfig, snapshot: &Snapshot) -> Self {
        Self {
            thresholds: Some(config.thresholds.into()),
            platform_entities: Some(config.platform_entities.iter().cloned().collect()),
            ..Self::of(config, snapshot)
        }
    }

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
            thresholds: None,
            platform_entities: None,
        }
    }
}

/// One response: where it was read from, how it was computed, and what it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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

/// One response that depends on no snapshot, and says so by naming none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VersionEnvelope<T> {
    /// The version of the tool that computed the response.
    pub tool_version: String,
    /// The response itself.
    pub data: T,
}
