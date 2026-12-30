//! What the fixture tests of this crate share: reading the entity files of `fixtures/` and
//! normalizing them. The files are read here, in the tests: `target-core` itself does no IO.

// Each test binary uses its own part of this module.
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use target_core::TOOL_VERSION;
use target_core::analysis::Analysis;
use target_core::config::{AnalysisConfig, Thresholds};
use target_core::model::{CATALOG_URL_FILE, Content, Meta, Snapshot};
use target_core::normalize::{Normalized, entity_ref, normalize};

/// The fixtures that hold a shape and the island (spec `graph-analytics`, conventions, and
/// the design of the change `experiment-proposals` for the last three).
pub const SHAPE_FIXTURES: [&str; 14] = [
    "linear-chain",
    "star",
    "fan-out",
    "diamond",
    "shared-database",
    "bridge",
    "cycle",
    "disconnected",
    "multi-path",
    "library-pass-through",
    "self-consumption",
    "workload-hints",
    "workload-hints-changed",
    "proposal-rows",
];

/// The path of a file of a fixture.
pub fn fixture_path(fixture: &str, file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage")
        .join(fixture)
        .join(file)
}

/// The entities of a fixture, as the catalog API would return them.
pub fn entities(fixture: &str) -> Vec<Value> {
    let yaml = fs::read_to_string(fixture_path(fixture, "entities.yaml"))
        .unwrap_or_else(|error| panic!("{fixture}: {error}"));
    serde_saphyr::from_multiple(&yaml).unwrap_or_else(|error| panic!("{fixture}: {error}"))
}

/// The `expected.json` of a fixture.
pub fn expected(fixture: &str) -> Value {
    let json = fs::read_to_string(fixture_path(fixture, "expected.json"))
        .unwrap_or_else(|error| panic!("{fixture}: {error}"));
    serde_json::from_str(&json).unwrap_or_else(|error| panic!("{fixture}: {error}"))
}

/// Normalizes entities the way a file ingest does: every entity of the file exists.
pub fn normalize_all(entities: &[Value]) -> Normalized {
    let existing: BTreeSet<String> = entities.iter().filter_map(entity_ref).collect();
    normalize(entities, &existing)
}

/// The normalized content of a fixture.
pub fn content(fixture: &str) -> Content {
    normalize_all(&entities(fixture)).content
}

/// The id of the Component `name` of a fixture.
pub fn component(name: &str) -> String {
    format!("component:default/{name}")
}

/// The id of the API `name` of a fixture.
pub fn api(name: &str) -> String {
    format!("api:default/{name}")
}

/// The id of the Resource `name` of a fixture.
pub fn resource(name: &str) -> String {
    format!("resource:default/{name}")
}

/// The ids of the Components `names`, in the order of the ids.
pub fn components(names: &[&str]) -> Vec<String> {
    let mut ids: Vec<String> = names.iter().map(|name| component(name)).collect();
    ids.sort_unstable();
    ids
}

/// The snapshot of entities read from a file, as `target ingest --from-file` makes it.
pub fn snapshot_of(entities: &[Value]) -> Snapshot {
    let Normalized { content, raw } = normalize_all(entities);
    let meta = Meta {
        catalog_url: CATALOG_URL_FILE.to_owned(),
        ingested_at: "2026-01-01T00:00:00.000Z".to_owned(),
        tool_version: TOOL_VERSION.to_owned(),
        kinds_ingested: vec![
            "api".to_owned(),
            "component".to_owned(),
            "resource".to_owned(),
        ],
        drift: false,
    };
    Snapshot::new(content, raw, meta).unwrap_or_else(|error| panic!("{error}"))
}

/// The snapshot of a fixture.
pub fn snapshot(fixture: &str) -> Snapshot {
    snapshot_of(&entities(fixture))
}

/// The analysis of a snapshot under the default configuration but for these thresholds.
pub fn analysis_with(snapshot: &Snapshot, change: impl FnOnce(&mut Thresholds)) -> Analysis {
    let mut thresholds = Thresholds::default();
    change(&mut thresholds);
    let config = AnalysisConfig::default().with_thresholds(thresholds);
    Analysis::compute(&snapshot.content, &config).unwrap_or_else(|error| panic!("{error}"))
}
