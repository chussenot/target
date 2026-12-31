//! `target ingest`, run as a user runs it: the scenarios of specs `catalog-ingestion` and
//! `snapshot-management` at the level of the command, one test per scenario, named after it.
//!
//! Every test starts the binary, with its own data directory and, for a catalog, the mock
//! catalog of `common`. The catalog client and the store have their own tests of the same
//! scenarios (`catalog_client.rs`, `src/store/tests.rs`); here the command is held to what a
//! scenario says of the snapshot, its id, its findings, the outcome report, the exit status
//! and the data directory.
//!
//! Scenarios of `snapshot-management` that are not here: "Interrupted write" (the store's
//! test covers it; a command cannot be killed at a chosen step), the selection scenarios
//! (`coverage.rs`, which has a command that reads a snapshot), everything that runs
//! `targets`, `dossier`, `whatif` or `diff` (tasks 2.x), and "Snapshot being served is kept"
//! (task 3.x, with `serve`).

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::sleep;
use std::time::Duration;

use serde_json::{Value, json};
use target_cli::catalog::{BY_QUERY_PATH, FETCHED_KINDS, FetchOptions, IDENTITY_FIELDS};
use target_cli::store::{Selector, SnapshotStore};
use target_core::model::{Snapshot, SnapshotId};
use target_core::normalize::{Normalized, entity_ref, normalize};

use common::{Drift, MockCatalog, MockConfig, Reply, When, fixture_entities};

const TOKEN: &str = "s3cr3t-recognizable-token-value";
const MARKER: &str = "STACK-TRACE-MARKER-at-catalog-backend";

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// A directory of its own for one test, removed when the test ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "target-ingest-test-{}-{serial}",
            std::process::id()
        ));
        // Left by an earlier run of the same pid, if at all.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the temporary directory is created");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// A data directory that does not exist yet.
    fn data_dir(&self) -> PathBuf {
        self.0.join("data")
    }

    /// Writes entities as an entity YAML file, one document each, and gives its path. Each
    /// document is JSON, which is YAML.
    fn entity_file(&self, name: &str, entities: &[Value]) -> PathBuf {
        let mut text = String::new();
        for entity in entities {
            text.push_str("---\n");
            text.push_str(&entity.to_string());
            text.push('\n');
        }
        self.file(name, &text)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).expect("the file is written");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What one run of the binary gave.
struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Run {
    fn of(output: Output) -> Self {
        Self {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).expect("standard output is UTF-8"),
            stderr: String::from_utf8(output.stderr).expect("standard error is UTF-8"),
        }
    }

    /// The id the command printed, after checking that it succeeded.
    fn id(&self) -> SnapshotId {
        assert_eq!(self.code, Some(0), "stderr: {}", self.stderr);
        let first = self.stdout.lines().next().expect("a first line");
        first
            .strip_prefix("snapshot ")
            .unwrap_or_else(|| panic!("the first line is `snapshot <id>`: {first}"))
            .parse()
            .expect("a snapshot id")
    }

    /// Checks a failure: status 1, nothing on standard output, and one line on standard
    /// error that is a message, not a panic or a debug dump.
    fn failure(&self) -> &str {
        assert_eq!(self.code, Some(1), "stdout: {}", self.stdout);
        assert_eq!(self.stdout, "");
        assert_eq!(self.stderr.lines().count(), 1, "{}", self.stderr);
        assert!(self.stderr.starts_with("error: "), "{}", self.stderr);
        assert!(!self.stderr.contains("panicked"), "{}", self.stderr);
        &self.stderr
    }

    fn output(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

/// The binary, with none of the variables it reads set.
fn target() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_target"));
    command
        .env_remove("TARGET_CATALOG_TOKEN")
        .env_remove("TARGET_CATALOG_URL")
        .env_remove("TARGET_DATA_DIR");
    command
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage")
        .join(name)
}

/// `target ingest --from-file <path> --data-dir <data_dir>`.
fn ingest_file(data_dir: &Path, path: &Path) -> Run {
    let output = target()
        .arg("ingest")
        .arg("--from-file")
        .arg(path)
        .arg("--data-dir")
        .arg(data_dir)
        .output()
        .expect("the binary runs");
    Run::of(output)
}

/// `target ingest --catalog-url <url> --data-dir <data_dir> --verbose`, with the token in
/// the environment and a backoff of one millisecond instead of half a second.
fn ingest_url(data_dir: &Path, url: &str) -> Run {
    let output = target()
        .arg("ingest")
        .args(["--catalog-url", url])
        .arg("--data-dir")
        .arg(data_dir)
        .args(["--verbose", "--retry-backoff-ms", "1"])
        .env("TARGET_CATALOG_TOKEN", TOKEN)
        .output()
        .expect("the binary runs");
    Run::of(output)
}

fn ingest_catalog(data_dir: &Path, catalog: &MockCatalog) -> Run {
    ingest_url(data_dir, &catalog.url())
}

/// Ingests a fixture from its directory.
fn ingest_fixture(data_dir: &Path, fixture: &str) -> Run {
    ingest_file(data_dir, &fixture_path(fixture))
}

/// What normalization gives for entities that are a whole catalog.
fn normalized(entities: &[Value]) -> Normalized {
    let existing: BTreeSet<String> = entities.iter().filter_map(entity_ref).collect();
    normalize(entities, &existing)
}

/// The id a fixture gets, computed without the command.
fn id_of(fixture: &str) -> SnapshotId {
    normalized(&fixture_entities(fixture))
        .content
        .id()
        .expect("the content has an id")
}

/// The stored snapshot of that id.
fn stored(data_dir: &Path, id: &SnapshotId) -> Snapshot {
    SnapshotStore::open(data_dir)
        .select(&Selector::Id(id.clone()))
        .expect("the snapshot is stored")
        .snapshot
}

/// The snapshot `--snapshot latest` selects.
fn latest(data_dir: &Path) -> Snapshot {
    SnapshotStore::open(data_dir)
        .select(&Selector::Latest)
        .expect("a latest snapshot")
        .snapshot
}

fn listed_ids(data_dir: &Path) -> Vec<SnapshotId> {
    SnapshotStore::open(data_dir)
        .list()
        .expect("the snapshots are listed")
        .into_iter()
        .map(|entry| entry.id)
        .collect()
}

fn node_ids(snapshot: &Snapshot) -> Vec<&str> {
    snapshot
        .content
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect()
}

fn findings_of<'a>(snapshot: &'a Snapshot, kind: &str) -> Vec<(&'a str, &'a str)> {
    snapshot
        .content
        .findings
        .iter()
        .filter(|finding| finding.kind == kind)
        .map(|finding| (finding.subject.as_str(), finding.detail.as_str()))
        .collect()
}

/// Every file under `dir`, by its path relative to `dir`, with its bytes. A directory that
/// does not exist holds none.
fn files_under(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.expect("the entry is read").path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                let relative = path.strip_prefix(root).expect("under the root");
                files.insert(
                    relative.to_path_buf(),
                    fs::read(&path).expect("the file is read"),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(dir, dir, &mut files);
    files
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

/// Checks that a failed ingest into an empty data directory wrote no snapshot.
fn assert_nothing_stored(data_dir: &Path) {
    assert!(listed_ids(data_dir).is_empty());
    assert_eq!(
        SnapshotStore::open(data_dir)
            .latest()
            .expect("the pointer is read"),
        None
    );
    assert_eq!(files_under(data_dir), BTreeMap::new());
}

// ---------------------------------------------------------------------------------------
// catalog-ingestion. Requirement: Cursor pagination to exhaustion
// ---------------------------------------------------------------------------------------

#[test]
fn catalog_served_in_small_pages() {
    let temp = TempDir::new();
    let entities = fixture_entities("linear-chain");
    let catalog = MockCatalog::start(MockConfig::serving(entities.clone()).page_size(2));
    let run = ingest_catalog(&temp.data_dir(), &catalog);

    // Every entity of an ingested kind is read: the snapshot is the one of the fixture.
    let snapshot = stored(&temp.data_dir(), &run.id());
    assert_eq!(snapshot.content, normalized(&entities).content);
    let fetched: Vec<String> = entities
        .iter()
        .filter_map(entity_ref)
        .filter(|entity| {
            FETCHED_KINDS
                .iter()
                .any(|kind| entity.starts_with(&format!("{kind}:")))
        })
        .collect();
    for entity in &fetched {
        assert!(snapshot.raw.contains_key(entity), "{entity}");
    }

    // Every request after the first of a pass carries the cursor of the page before it, and
    // the second pass repeats its field selection on every page.
    let requests = catalog.requests();
    assert!(requests.len() > 4, "small pages: {}", requests.len());
    let starts: Vec<usize> = (0..requests.len())
        .filter(|&index| requests[index].param("cursor").is_none())
        .collect();
    assert_eq!(starts.len(), 2, "two passes");
    assert_eq!(starts[0], 0);
    let cursors: BTreeSet<&str> = requests
        .iter()
        .filter_map(|request| request.param("cursor"))
        .collect();
    assert_eq!(
        cursors.len(),
        requests.len() - 2,
        "each cursor is sent once"
    );
    for (index, request) in requests.iter().enumerate() {
        assert_eq!(request.param("limit"), Some("500"));
        assert_eq!(request.param("orderField"), None);
        if index >= starts[1] {
            assert_eq!(request.param("fields"), Some(IDENTITY_FIELDS));
        } else {
            assert_eq!(request.param("fields"), None);
        }
    }
}

#[test]
fn announced_total_is_wrong() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")).total_items(1));
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    assert_eq!(run.id(), id_of("star"));
}

// ---------------------------------------------------------------------------------------
// Requirement: Entity deduplication by ref
// ---------------------------------------------------------------------------------------

#[test]
fn entity_repeated_across_pages() {
    let temp = TempDir::new();
    let entities = fixture_entities("diamond");
    let mut served = entities.clone();
    // The first entity again, three pages later.
    served.insert(6, entities[0].clone());
    let catalog = MockCatalog::start(MockConfig::serving(served).page_size(2));
    let repeated = ingest_catalog(&temp.data_dir(), &catalog);

    let plain_dir = temp.path().join("plain");
    let plain = ingest_catalog(
        &plain_dir,
        &MockCatalog::start(MockConfig::serving(entities)),
    );
    assert_eq!(repeated.id(), plain.id());
    assert_eq!(repeated.id(), id_of("diamond"));
    assert!(
        repeated.stderr.contains("1 duplicate entities dropped"),
        "{}",
        repeated.stderr
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Two-pass fetch
// ---------------------------------------------------------------------------------------

#[test]
fn relation_to_an_entity_of_an_ignored_kind() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("relation-edge-cases")));
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let snapshot = stored(&temp.data_dir(), &run.id());

    let dangling = findings_of(&snapshot, "dangling");
    // The relation to the Location, which exists and is not ingested, is not dangling.
    assert!(
        dangling
            .iter()
            .all(|(_, detail)| !detail.contains("location:default/legacy-host")),
        "{dangling:?}"
    );
    // The relation to the entity that is absent from the catalog is.
    assert_eq!(dangling.len(), 1, "{dangling:?}");
    assert_eq!(dangling[0].0, "component:default/legacy-job");
    assert!(
        dangling[0].1.contains("resource:default/missing-db"),
        "{dangling:?}"
    );
    // The Location is counted and is no node.
    assert_eq!(snapshot.content.kind_counts.get("location"), Some(&1));
    assert!(!node_ids(&snapshot).contains(&"location:default/legacy-host"));
}

// ---------------------------------------------------------------------------------------
// Requirement: Drift detection between passes
// ---------------------------------------------------------------------------------------

#[test]
fn catalog_changes_once_between_the_passes() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star")).drift(Drift::FirstAttempt),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let snapshot = stored(&temp.data_dir(), &run.id());
    assert!(!snapshot.meta.drift);
    assert_eq!(snapshot.id, id_of("star"));
    assert!(run.stderr.contains("fetch: 2 attempts"), "{}", run.stderr);
    assert!(run.stdout.contains("drift: none seen\n"), "{}", run.stdout);
}

#[test]
fn catalog_keeps_changing() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star")).drift(Drift::EveryAttempt),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);

    // It stops after the bounded number of attempts, and still writes a snapshot.
    let attempts = FetchOptions::default().max_fetch_attempts;
    let listings = catalog
        .requests()
        .iter()
        .filter(|request| request.param("cursor").is_none())
        .count();
    assert_eq!(listings, 2 * attempts as usize);
    let snapshot = stored(&temp.data_dir(), &run.id());
    assert!(snapshot.meta.drift);
    assert_eq!(latest(&temp.data_dir()).id, snapshot.id);
    // The etag that kept changing is outside the id.
    assert_eq!(snapshot.id, id_of("star"));
    assert!(run.stdout.contains("drift: recorded"), "{}", run.stdout);
    assert!(run.stderr.contains("warning: "), "{}", run.stderr);
}

// ---------------------------------------------------------------------------------------
// Requirement: Zero-entity ingestion failure
// ---------------------------------------------------------------------------------------

#[test]
fn token_with_the_wrong_permission() {
    let temp = TempDir::new();
    ingest_fixture(&temp.data_dir(), "star").id();
    let before = files_under(&temp.data_dir());

    let catalog = MockCatalog::start(MockConfig::serving(Vec::new()));
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let message = run.failure();
    assert!(message.contains("zero entities"), "{message}");
    assert!(message.contains("token"), "{message}");
    assert!(message.contains("catalog.entity.read"), "{message}");
    // The same snapshots and the same latest pointer as before.
    assert_eq!(files_under(&temp.data_dir()), before);
    assert_eq!(latest(&temp.data_dir()).id, id_of("star"));
}

// ---------------------------------------------------------------------------------------
// Requirement: Authentication failure stops ingestion
// ---------------------------------------------------------------------------------------

#[test]
fn rejected_token() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star")).fault(When::Always, Reply::status(401)),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let message = run.failure();
    assert!(message.contains("401"), "{message}");
    assert_eq!(catalog.requests().len(), 1);
    assert_nothing_stored(&temp.data_dir());
}

#[test]
fn forbidden_in_the_middle_of_paging() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("bridge")).fault(When::Request(1), Reply::status(403)),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let message = run.failure();
    assert!(message.contains("403"), "{message}");
    // The first page, the refused second one, and no repeat of it.
    assert_eq!(catalog.requests().len(), 2);
    assert_nothing_stored(&temp.data_dir());
}

// ---------------------------------------------------------------------------------------
// Requirement: Rate-limit retry honouring Retry-After
// ---------------------------------------------------------------------------------------

/// The one test that waits for real: the binary sleeps the second the catalog asks for,
/// whatever `--retry-backoff-ms` says.
#[test]
fn one_rate_limited_page() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("shared-database")).fault(
            When::Request(1),
            Reply::status(429).header("Retry-After", "1"),
        ),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);

    let requests = catalog.requests();
    // The same request is repeated, no sooner than one second later.
    assert_eq!(requests[1].query, requests[2].query);
    assert_eq!(requests[1].path, requests[2].path);
    let waited = requests[2].at.duration_since(requests[1].at);
    assert!(waited >= Duration::from_secs(1), "{waited:?}");
    // The id is the one of an ingest without rate limiting.
    assert_eq!(run.id(), id_of("shared-database"));
}

// ---------------------------------------------------------------------------------------
// Requirement: Server-error retry with bounded backoff
// ---------------------------------------------------------------------------------------

#[test]
fn transient_server_error() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("cycle")).fault(When::Request(2), Reply::status(503)),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    assert_eq!(run.id(), id_of("cycle"));
    let requests = catalog.requests();
    assert_eq!(requests[2].query, requests[3].query);
    assert!(run.stderr.contains("1 repeated"), "{}", run.stderr);
}

#[test]
fn persistent_server_error() {
    let temp = TempDir::new();
    ingest_fixture(&temp.data_dir(), "star").id();
    let before = files_under(&temp.data_dir());

    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("cycle")).fault(When::Always, Reply::status(500)),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let message = run.failure();
    assert!(message.contains("500"), "{message}");
    assert!(message.contains("retries exhausted"), "{message}");
    // The number of requests is bounded: the first and its repeats.
    assert_eq!(
        catalog.requests().len(),
        FetchOptions::default().max_error_retries as usize + 1
    );
    assert_eq!(files_under(&temp.data_dir()), before);
}

// ---------------------------------------------------------------------------------------
// Requirement: Per-entity decoding
// ---------------------------------------------------------------------------------------

#[test]
fn one_malformed_entity_in_a_page() {
    let temp = TempDir::new();
    let entities = fixture_entities("diamond");
    let mut served = entities.clone();
    served.insert(
        3,
        json!({
            "apiVersion": "backstage.io/v1alpha1",
            "kind": "Component",
            "metadata": {"name": "malformed", "namespace": "default"},
            "spec": "not an object"
        }),
    );
    let catalog = MockCatalog::start(MockConfig::serving(served));
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let snapshot = stored(&temp.data_dir(), &run.id());

    // Every node of `diamond`, and nothing more.
    let diamond = normalized(&entities).content;
    assert_eq!(snapshot.content.nodes, diamond.nodes);
    assert_eq!(snapshot.content.edges, diamond.edges);
    // Exactly one undecodable-entity finding, naming the entity by its ref.
    assert_eq!(
        findings_of(&snapshot, "undecodable-entity"),
        [("component:default/malformed", "spec is not an object")]
    );
    assert_eq!(snapshot.content.findings.len(), diamond.findings.len() + 1);
    assert!(
        run.stdout.contains("undecodable-entity 1"),
        "{}",
        run.stdout
    );
}

/// An entity the client cannot decode at all, here because it nests too deep, is a finding
/// as well, and the same one on every run.
#[test]
fn an_entity_the_client_cannot_decode_is_a_finding() {
    let temp = TempDir::new();
    let entities = fixture_entities("diamond");
    let deep = format!(
        r#"{{"kind":"Component","metadata":{{"name":"Deep","etag":"e"}},"spec":{}1{}}}"#,
        "[".repeat(400),
        "]".repeat(400)
    );
    let config = MockConfig::serving(entities.clone())
        .raw_item(&deep)
        .raw_item(&format!("{}{}", "[".repeat(400), "]".repeat(400)));
    let first = ingest_catalog(&temp.data_dir(), &MockCatalog::start(config.clone()));
    let second = ingest_catalog(&temp.data_dir(), &MockCatalog::start(config));
    assert_eq!(first.id(), second.id());
    assert_ne!(first.id(), id_of("diamond"));

    let snapshot = stored(&temp.data_dir(), &first.id());
    assert_eq!(snapshot.content.nodes, normalized(&entities).content.nodes);
    assert_eq!(
        findings_of(&snapshot, "undecodable-entity"),
        [
            ("component:default/deep", "the entity could not be decoded"),
            (
                "unknown",
                "the entity could not be decoded (1 without a readable ref)"
            ),
        ]
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Ingested entity kinds
// ---------------------------------------------------------------------------------------

#[test]
fn unreferenced_user_and_unknown_kind() {
    let temp = TempDir::new();
    let mut served = fixture_entities("disconnected");
    served.push(
        json!({"apiVersion": "backstage.io/v1alpha1", "kind": "User",
        "metadata": {"name": "idle", "namespace": "default"}, "spec": {"memberOf": []}}),
    );
    served.push(
        json!({"apiVersion": "backstage.io/v1alpha1", "kind": "Location",
        "metadata": {"name": "elsewhere", "namespace": "default"}, "spec": {"type": "url"}}),
    );
    let catalog = MockCatalog::start(MockConfig::serving(served));
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let snapshot = stored(&temp.data_dir(), &run.id());

    // Neither becomes a node.
    assert_eq!(
        snapshot.content.nodes,
        normalized(&fixture_entities("disconnected")).content.nodes
    );
    assert!(!snapshot.raw.contains_key("user:default/idle"));
    assert!(!snapshot.raw.contains_key("location:default/elsewhere"));
    // The per-kind counts include one Location.
    assert_eq!(snapshot.content.kind_counts.get("location"), Some(&1));
    assert_eq!(snapshot.content.kind_counts.get("user"), Some(&1));
    assert!(run.stdout.contains("location 1"), "{}", run.stdout);
    // The metadata lists the kinds ingested.
    assert_eq!(
        snapshot.meta.kinds_ingested,
        [
            "api",
            "component",
            "domain",
            "group",
            "resource",
            "system",
            "user"
        ]
    );
}

#[test]
fn user_that_owns_a_component() {
    let temp = TempDir::new();
    let from_file = ingest_fixture(&temp.data_dir(), "relation-edge-cases");
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("relation-edge-cases")));
    let from_catalog = ingest_catalog(&temp.data_dir(), &catalog);
    assert_eq!(from_file.id(), from_catalog.id());

    let snapshot = stored(&temp.data_dir(), &from_file.id());
    let alice = snapshot
        .content
        .nodes
        .iter()
        .find(|node| node.id == "user:default/alice")
        .expect("the user that owns a component is a node");
    assert_eq!(alice.kind, "user");
    let owned = snapshot
        .content
        .nodes
        .iter()
        .find(|node| node.id == "component:default/solo-owned")
        .expect("the component it owns");
    assert_eq!(owned.owner.as_deref(), Some("user:default/alice"));
    assert!(snapshot.raw.contains_key("user:default/alice"));
}

// ---------------------------------------------------------------------------------------
// Requirement: Catalog token taken from the environment only
// ---------------------------------------------------------------------------------------

#[test]
fn token_missing() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")));
    for token in [None, Some("")] {
        let mut command = target();
        command
            .arg("ingest")
            .args(["--catalog-url", &catalog.url()])
            .arg("--data-dir")
            .arg(temp.data_dir());
        if let Some(token) = token {
            command.env("TARGET_CATALOG_TOKEN", token);
        }
        let run = Run::of(command.output().expect("the binary runs"));
        let message = run.failure();
        assert!(message.contains("TARGET_CATALOG_TOKEN"), "{message}");
    }
    assert!(catalog.requests().is_empty(), "a request was sent");
    assert_nothing_stored(&temp.data_dir());
}

/// The token is sent to the catalog, as a bearer token, and nowhere else.
#[test]
fn the_token_of_the_environment_is_the_one_sent() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")).token(TOKEN));
    ingest_catalog(&temp.data_dir(), &catalog).id();
    for request in catalog.requests() {
        assert_eq!(
            request.headers.get("authorization").map(String::as_str),
            Some(format!("Bearer {TOKEN}").as_str())
        );
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Catalog token never logged or stored
// Requirement: Catalog response bodies never logged
// ---------------------------------------------------------------------------------------

#[test]
fn token_absent_from_every_output() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("linear-chain"))
            .token(TOKEN)
            .fault(When::Request(1), Reply::status(500).body(MARKER)),
    );
    // `--verbose`; `--debug` has its own test below.
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    assert_eq!(run.id(), id_of("linear-chain"));
    assert!(run.stderr.contains("1 repeated"), "{}", run.stderr);

    for text in [&run.stdout, &run.stderr] {
        assert!(!text.contains(TOKEN), "{text}");
        assert!(!text.contains(MARKER), "{text}");
    }
    let files = files_under(&temp.data_dir());
    assert!(!files.is_empty());
    for (path, bytes) in &files {
        assert!(!contains(bytes, TOKEN), "{}", path.display());
        assert!(!contains(bytes, MARKER), "{}", path.display());
    }
}

/// `--debug` prints each request and each step as it happens, a repeated request included,
/// and still no token and no body.
#[test]
fn debug_prints_the_requests_and_the_steps_without_the_token() {
    const MARKER: &str = "body-marker-not-to-be-printed";
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("linear-chain"))
            .token(TOKEN)
            .fault(When::Request(1), Reply::status(500).body(MARKER)),
    );
    let output = target()
        .arg("ingest")
        .args(["--catalog-url", &catalog.url()])
        .arg("--data-dir")
        .arg(temp.data_dir())
        .args(["--debug", "--retry-backoff-ms", "1"])
        .env("TARGET_CATALOG_TOKEN", TOKEN)
        .output()
        .expect("the binary runs");
    let run = Run::of(output);
    assert_eq!(run.id(), id_of("linear-chain"));
    for expected in [
        "pass 1",
        "GET url=",
        "/api/catalog/entities/by-query",
        "answer status=500",
        "repeating after a failure",
        "answer status=200",
        "page read",
        "pass 2",
        "the two passes are compared",
        "normalized: storing the snapshot",
        "stored snapshot=",
    ] {
        assert!(run.stderr.contains(expected), "{expected}: {}", run.stderr);
    }
    for text in [&run.stdout, &run.stderr] {
        assert!(!text.contains(TOKEN), "{text}");
        assert!(!text.contains(MARKER), "{text}");
    }
}

#[test]
fn token_absent_from_a_failure_message() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Always, Reply::EchoAuthorization { status: 401 }),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    run.failure();
    assert!(!run.output().contains(TOKEN), "{}", run.output());
    assert!(!run.output().contains("Bearer"), "{}", run.output());
    assert_nothing_stored(&temp.data_dir());
}

#[test]
fn error_body_with_a_stack_trace() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Always, Reply::status(500).body(MARKER)),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let message = run.failure();
    assert!(!run.output().contains(MARKER), "{}", run.output());
    assert!(message.contains("500"), "{message}");
    // The failure is described by request path, status code and attempt number.
    assert!(message.contains(BY_QUERY_PATH), "{message}");
    assert!(message.contains("attempt 5"), "{message}");
}

// ---------------------------------------------------------------------------------------
// Requirement: Read-only access confined to the configured catalog
// ---------------------------------------------------------------------------------------

#[test]
fn only_get_requests() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("multi-path")));
    ingest_catalog(&temp.data_dir(), &catalog).id();
    let requests = catalog.requests();
    assert!(!requests.is_empty());
    for request in &requests {
        assert_eq!(request.method, "GET");
        assert_eq!(request.path, BY_QUERY_PATH);
    }
}

#[test]
fn redirect_to_another_host() {
    let temp = TempDir::new();
    let other = MockCatalog::start(MockConfig::serving(fixture_entities("star")));
    // The catalog is reached as 127.0.0.1; the redirect names another host.
    let location = format!("http://localhost:{}{BY_QUERY_PATH}?limit=500", other.port());
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Always, Reply::redirect(&location)),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let message = run.failure();
    assert!(message.contains("redirect"), "{message}");
    assert!(
        other.requests().is_empty(),
        "the other host received a request"
    );
    assert_eq!(catalog.requests().len(), 1);
    assert_nothing_stored(&temp.data_dir());
}

// ---------------------------------------------------------------------------------------
// Requirement: Offline ingestion from file
// ---------------------------------------------------------------------------------------

#[test]
fn fixture_from_file_equals_fixture_from_the_mock_catalog() {
    let temp = TempDir::new();
    let file = fixture_path("self-consumption").join("entities.yaml");
    let from_file = ingest_file(&temp.data_dir(), &file);
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("self-consumption")));
    let from_catalog = ingest_catalog(&temp.data_dir(), &catalog);

    assert_eq!(from_file.id(), from_catalog.id());
    assert_eq!(from_file.id(), id_of("self-consumption"));
    // The first snapshot written is the one that stays: it records `file`.
    assert_eq!(listed_ids(&temp.data_dir()), [from_file.id()]);
    assert_eq!(latest(&temp.data_dir()).meta.catalog_url, "file");
    assert!(from_file.stdout.contains("source: file\n"));
    assert!(from_file.stdout.contains("status: stored\n"));
    assert!(from_catalog.stdout.contains("status: already stored"));
}

/// Brief §15, point 1: a catalog served in pages smaller than itself, ingested twice by the
/// command, is one snapshot, with the id its file gives, and every page after the first of
/// each pass was asked for with a cursor.
#[test]
fn a_catalog_of_several_pages_ingested_twice_is_one_snapshot_with_the_id_of_its_file() {
    let temp = TempDir::new();
    let entities = fixture_entities("shared-database");
    let catalog = MockCatalog::start(MockConfig::serving(entities.clone()).page_size(3));
    let first = ingest_catalog(&temp.data_dir(), &catalog);
    let pages_of_one_ingest = catalog.requests().len();
    let second = ingest_catalog(&temp.data_dir(), &catalog);

    assert_eq!(first.id(), id_of("shared-database"));
    assert_eq!(second.id(), first.id());
    assert!(first.stdout.contains("status: stored\n"));
    assert!(second.stdout.contains("status: already stored"));
    assert_eq!(listed_ids(&temp.data_dir()), [first.id()]);

    // Two passes, each of more than one page: 23 entities, three to a page.
    let requests = catalog.requests();
    assert_eq!(requests.len(), 2 * pages_of_one_ingest);
    let with_cursor = requests
        .iter()
        .filter(|request| request.param("cursor").is_some())
        .count();
    let first_pages = requests.len() - with_cursor;
    assert_eq!(first_pages, 4, "two passes of two ingests");
    assert!(
        with_cursor >= entities.len().div_ceil(3) - 1,
        "{with_cursor} requests with a cursor"
    );
    assert!(
        first.stderr.contains(&format!(
            "fetch: 1 attempts, {pages_of_one_ingest} requests,"
        )),
        "{}",
        first.stderr
    );
}

/// Every fixture gives one id from its directory, from its entity file and from the mock
/// catalog, and that id is the one of its normalized entities.
#[test]
fn every_fixture_gives_one_id_from_files_and_from_the_mock_catalog() {
    let temp = TempDir::new();
    let fixtures = fs::read_dir(fixture_path("")).expect("the fixtures are listed");
    let mut seen = 0;
    for entry in fixtures {
        let path = entry.expect("the entry is read").path();
        if !path.is_dir() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a fixture name");
        let expected = id_of(name);
        let from_directory = ingest_file(&temp.data_dir(), &path);
        assert_eq!(from_directory.id(), expected, "{name}, from its directory");
        let from_file = ingest_file(&temp.data_dir(), &path.join("entities.yaml"));
        assert_eq!(from_file.id(), expected, "{name}, from its file");
        // Pages of 3, and no more than 20 of them: `real-catalog` would take minutes at 3.
        let entities = fixture_entities(name);
        let page_size = 3.max(entities.len() / 20);
        let catalog = MockCatalog::start(MockConfig::serving(entities).page_size(page_size));
        let from_catalog = ingest_catalog(&temp.data_dir(), &catalog);
        assert_eq!(from_catalog.id(), expected, "{name}, from the mock catalog");
        seen += 1;
    }
    assert!(seen >= 12, "{seen} fixtures");
    assert_eq!(listed_ids(&temp.data_dir()).len(), seen);
}

/// `real-catalog` holds what an ingest keeps and no more: every entity becomes a node, and
/// every relation is one `target` stores. It guards the next dump (`scripts/anonymise.py`).
#[test]
fn real_catalog_holds_only_what_an_ingest_keeps() {
    const STORED: [&str; 10] = [
        "dependsOn",
        "dependencyOf",
        "consumesApi",
        "apiConsumedBy",
        "providesApi",
        "apiProvidedBy",
        "partOf",
        "hasPart",
        "ownedBy",
        "ownerOf",
    ];
    let entities = fixture_entities("real-catalog");
    let nodes: BTreeSet<String> = normalized(&entities)
        .content
        .nodes
        .iter()
        .map(|node| node.id.to_string())
        .collect();
    for entity in &entities {
        let entity_ref = entity_ref(entity).expect("a ref");
        assert!(
            nodes.contains(&entity_ref),
            "{entity_ref} is not a node of an ingest: the fixture holds what `target` ingests"
        );
        for relation in entity["relations"].as_array().expect("relations") {
            let relation = relation["type"].as_str().expect("a type");
            assert!(
                STORED.contains(&relation),
                "{entity_ref} carries `{relation}`, a relation `target` does not store"
            );
        }
    }
    assert_eq!(nodes.len(), entities.len());
}

#[test]
fn canonical_graph_file() {
    let temp = TempDir::new();
    let chain = normalized(&fixture_entities("linear-chain")).content;
    let graph = json!({"nodes": chain.nodes, "edges": chain.edges});
    let path = temp.file("linear-chain.graph.json", &graph.to_string());

    // No catalog is configured and no token is set: there is nothing a request could go to.
    let run = ingest_file(&temp.data_dir(), &path);
    let snapshot = stored(&temp.data_dir(), &run.id());
    assert_eq!(snapshot.content.nodes, chain.nodes);
    assert_eq!(snapshot.content.edges, chain.edges);
    assert!(snapshot.content.findings.is_empty());
    assert!(snapshot.content.definitions.is_empty());
    assert!(snapshot.raw.is_empty());
    assert_eq!(snapshot.meta.catalog_url, "file");
    let kinds: BTreeSet<&str> = chain.nodes.iter().map(|node| node.kind.as_str()).collect();
    assert_eq!(
        snapshot.meta.kinds_ingested,
        kinds.into_iter().collect::<Vec<_>>()
    );
    assert_eq!(
        snapshot.content.kind_counts.values().sum::<u64>(),
        chain.nodes.len() as u64
    );

    // The whole content of a snapshot is a canonical graph file, and gives the same id.
    let whole = temp.file(
        "linear-chain.content.json",
        &serde_json::to_string_pretty(&chain).expect("JSON"),
    );
    assert_eq!(
        ingest_file(&temp.data_dir(), &whole).id(),
        id_of("linear-chain")
    );
}

#[test]
fn a_canonical_graph_file_that_is_not_valid_is_refused() {
    let temp = TempDir::new();
    let chain = normalized(&fixture_entities("linear-chain")).content;
    let mut without_a_node = chain.nodes.clone();
    let dropped = without_a_node.remove(0);
    let mut twice = chain.nodes.clone();
    twice.push(chain.nodes[0].clone());
    let cases = [
        (
            json!({"nodes": without_a_node, "edges": chain.edges}),
            "which is not one of its nodes",
        ),
        (json!({"nodes": twice, "edges": []}), dropped.id.as_str()),
        (
            json!({"schemaVersion": 99, "nodes": [], "edges": []}),
            "schemaVersion",
        ),
        (json!({"nodes": chain.nodes}), "edges"),
        (
            json!({"nodes": [], "edges": [], "surprise": true}),
            "surprise",
        ),
    ];
    for (index, (graph, expected)) in cases.iter().enumerate() {
        let path = temp.file(&format!("graph-{index}.json"), &graph.to_string());
        let run = ingest_file(&temp.data_dir(), &path);
        let message = run.failure();
        assert!(message.contains(&path.display().to_string()), "{message}");
        assert!(message.contains("canonical graph file"), "{message}");
        assert!(message.contains(expected), "{message}");
    }
    assert_nothing_stored(&temp.data_dir());
}

#[test]
fn unparseable_file() {
    let temp = TempDir::new();
    let deep = format!("{}1{}", "[".repeat(100), "]".repeat(100));
    let cases = [
        ("prose.txt", "This is neither of the two.\n"),
        ("broken.yaml", "kind: Component\nmetadata: [unclosed\n"),
        ("settings.yaml", "colour: blue\nsize: 3\n"),
        ("list.json", "[1, 2, 3]"),
        ("empty.yaml", ""),
        ("deep.yaml", deep.as_str()),
    ];
    for (name, text) in cases {
        let path = temp.file(name, text);
        let run = ingest_file(&temp.data_dir(), &path);
        let message = run.failure();
        assert!(message.contains(&path.display().to_string()), "{message}");
        assert!(
            message.contains("neither entity YAML nor a canonical graph file"),
            "{message}"
        );
    }

    let binary = temp.path().join("binary.yaml");
    fs::write(&binary, [0xff, 0xfe, 0x00, 0x80]).expect("the file is written");
    let message = ingest_file(&temp.data_dir(), &binary).failure().to_owned();
    assert!(message.contains(&binary.display().to_string()), "{message}");

    let missing = temp.path().join("missing.yaml");
    let message = ingest_file(&temp.data_dir(), &missing).failure().to_owned();
    assert!(
        message.contains(&missing.display().to_string()),
        "{message}"
    );
    assert!(message.contains("cannot be read"), "{message}");

    let empty_dir = temp.path().join("empty-dir");
    fs::create_dir(&empty_dir).expect("the directory is created");
    let message = ingest_file(&temp.data_dir(), &empty_dir)
        .failure()
        .to_owned();
    assert!(
        message.contains(&empty_dir.display().to_string()),
        "{message}"
    );

    assert_nothing_stored(&temp.data_dir());
}

/// A file ingest needs no token and no catalog, and reads neither when they are there.
#[test]
fn a_file_ingest_uses_no_token_and_sends_no_request() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")));
    let output = target()
        .arg("ingest")
        .arg("--from-file")
        .arg(fixture_path("star"))
        .arg("--data-dir")
        .arg(temp.data_dir())
        .env("TARGET_CATALOG_URL", catalog.url())
        .env("TARGET_CATALOG_TOKEN", TOKEN)
        .output()
        .expect("the binary runs");
    assert_eq!(Run::of(output).id(), id_of("star"));
    assert!(catalog.requests().is_empty());
    assert_eq!(latest(&temp.data_dir()).meta.catalog_url, "file");
}

// ---------------------------------------------------------------------------------------
// Requirement: Ingest outcome reporting
// ---------------------------------------------------------------------------------------

#[test]
fn successful_ingest() {
    let temp = TempDir::new();
    let run = ingest_fixture(&temp.data_dir(), "star");
    assert_eq!(run.code, Some(0));
    assert_eq!(run.stderr, "");
    let id = id_of("star");
    let snapshot = stored(&temp.data_dir(), &id);
    let kinds: Vec<String> = snapshot
        .content
        .kind_counts
        .iter()
        .map(|(kind, count)| format!("{kind} {count}"))
        .collect();
    let mut findings: BTreeMap<&str, u64> = BTreeMap::new();
    for finding in &snapshot.content.findings {
        *findings.entry(finding.kind.as_str()).or_default() += 1;
    }
    let findings: Vec<String> = findings
        .iter()
        .map(|(kind, count)| format!("{kind} {count}"))
        .collect();
    assert_eq!(
        run.stdout,
        format!(
            "snapshot {id}\n\
             status: stored\n\
             source: file\n\
             data directory: {}\n\
             nodes: {}\n\
             edges: {}\n\
             findings: {} ({})\n\
             entities by kind: {}\n\
             kinds ingested: api, component, domain, group, resource, system, user\n\
             drift: none seen\n",
            temp.data_dir().display(),
            snapshot.content.nodes.len(),
            snapshot.content.edges.len(),
            snapshot.content.findings.len(),
            findings.join(", "),
            kinds.join(", "),
        )
    );
    // The wording rules of the brief hold for this output too.
    for word in ["redundant", "alternative path", "fallback"] {
        assert!(!run.stdout.contains(word), "{word}");
    }
}

#[test]
fn failure_after_a_previous_success() {
    let temp = TempDir::new();
    let star = ingest_fixture(&temp.data_dir(), "star").id();
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("cycle")).fault(When::Always, Reply::status(500)),
    );
    let run = ingest_catalog(&temp.data_dir(), &catalog);
    let message = run.failure();
    assert!(message.contains("500"), "{message}");
    assert_eq!(latest(&temp.data_dir()).id, star);
    assert_eq!(listed_ids(&temp.data_dir()), [star]);
}

/// Without a catalog and without a file there is nothing to ingest: a usage error.
#[test]
fn neither_a_catalog_nor_a_file() {
    let temp = TempDir::new();
    let output = target()
        .arg("ingest")
        .arg("--data-dir")
        .arg(temp.data_dir())
        .env("TARGET_CATALOG_TOKEN", TOKEN)
        .output()
        .expect("the binary runs");
    let run = Run::of(output);
    assert_eq!(run.code, Some(2));
    assert_eq!(run.stdout, "");
    assert!(run.stderr.contains("--catalog-url"), "{}", run.stderr);
    assert!(run.stderr.contains("--from-file"), "{}", run.stderr);
    assert!(!run.stderr.contains(TOKEN));
    assert_nothing_stored(&temp.data_dir());
}

/// The catalog URL can come from the environment; one that cannot be used fails without a
/// request, and its credentials, if it carries any, are not printed.
#[test]
fn the_catalog_url_is_the_flag_then_the_environment() {
    let temp = TempDir::new();
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")));
    let output = target()
        .arg("ingest")
        .arg("--data-dir")
        .arg(temp.data_dir())
        .env("TARGET_CATALOG_URL", catalog.url())
        .env("TARGET_CATALOG_TOKEN", TOKEN)
        .output()
        .expect("the binary runs");
    let run = Run::of(output);
    assert_eq!(run.id(), id_of("star"));
    assert!(run.stdout.contains(&format!("source: {}\n", catalog.url())));
    assert_eq!(latest(&temp.data_dir()).meta.catalog_url, catalog.url());

    let other = temp.path().join("other");
    let run = ingest_url(&other, "http://user:hunter2@127.0.0.1:9");
    let message = run.failure();
    assert!(message.contains("catalog URL"), "{message}");
    assert!(!message.contains("hunter2"), "{message}");
    assert_nothing_stored(&other);
}

#[test]
fn help_documents_the_exit_status_and_the_token_variable() {
    let output = target()
        .args(["ingest", "--help"])
        .output()
        .expect("the binary runs");
    let run = Run::of(output);
    assert_eq!(run.code, Some(0));
    for expected in [
        "Exit status:",
        "TARGET_CATALOG_TOKEN",
        "TARGET_CATALOG_URL",
        "TARGET_DATA_DIR",
        "--from-file",
        "--catalog-url",
        "--data-dir",
        "--retention",
    ] {
        assert!(run.stdout.contains(expected), "{expected}: {}", run.stdout);
    }
    assert!(!run.stdout.contains("retry-backoff"), "{}", run.stdout);
}

// ---------------------------------------------------------------------------------------
// snapshot-management. Requirement: Content-derived snapshot id
// ---------------------------------------------------------------------------------------

#[test]
fn entity_order_does_not_change_the_id() {
    let temp = TempDir::new();
    let entities = fixture_entities("diamond");
    let mut shuffled = entities.clone();
    shuffled.reverse();
    shuffled.rotate_left(3);
    for entity in &mut shuffled {
        if let Some(relations) = entity.get_mut("relations").and_then(Value::as_array_mut) {
            relations.reverse();
        }
    }
    assert_ne!(shuffled, entities);

    let original = ingest_fixture(&temp.data_dir(), "diamond");
    let reordered = ingest_file(
        &temp.data_dir(),
        &temp.entity_file("shuffled.yaml", &shuffled),
    );
    assert_eq!(original.id(), reordered.id());
    assert_eq!(listed_ids(&temp.data_dir()).len(), 1);

    // Through a catalog that returns them in the other order as well.
    let catalog = MockCatalog::start(MockConfig::serving(shuffled));
    assert_eq!(
        ingest_catalog(&temp.data_dir(), &catalog).id(),
        original.id()
    );
}

#[test]
fn catalog_url_does_not_change_the_id() {
    let temp = TempDir::new();
    let first = MockCatalog::start(MockConfig::serving(fixture_entities("diamond")));
    let second = MockCatalog::start(MockConfig::serving(fixture_entities("diamond")));
    assert_ne!(first.url(), second.url());

    // Each into its own data directory, so that each writes its own metadata.
    let (dir_a, dir_b, dir_c) = (
        temp.path().join("a"),
        temp.path().join("b"),
        temp.path().join("c"),
    );
    let from_first = ingest_catalog(&dir_a, &first);
    // The same catalog under another URL: `localhost` instead of `127.0.0.1`.
    let from_second = ingest_url(&dir_b, &format!("http://localhost:{}/", second.port()));
    let from_file = ingest_fixture(&dir_c, "diamond");

    assert_eq!(from_first.id(), from_second.id());
    assert_eq!(from_first.id(), from_file.id());
    assert_eq!(latest(&dir_a).meta.catalog_url, first.url());
    assert_eq!(
        latest(&dir_b).meta.catalog_url,
        format!("http://localhost:{}/", second.port())
    );
    assert_eq!(latest(&dir_c).meta.catalog_url, "file");
}

#[test]
fn a_model_change_gives_a_new_id() {
    let temp = TempDir::new();
    let first = ingest_fixture(&temp.data_dir(), "linear-chain");

    // `a` no longer depends on `b`: the declaration and both sides of the pair go.
    let mut entities = fixture_entities("linear-chain");
    let mut removed = 0;
    for entity in &mut entities {
        let own = entity_ref(entity).expect("a ref");
        let other = match own.as_str() {
            "component:default/a" => "component:default/b",
            "component:default/b" => "component:default/a",
            _ => continue,
        };
        if own == "component:default/a" {
            entity["spec"]["dependsOn"] = json!([]);
        }
        let relations = entity["relations"].as_array_mut().expect("relations");
        let before = relations.len();
        relations.retain(|relation| {
            !(relation["targetRef"] == other
                && matches!(
                    relation["type"].as_str(),
                    Some("dependsOn" | "dependencyOf")
                ))
        });
        removed += before - relations.len();
    }
    assert_eq!(removed, 2, "one dependency, seen from both sides");

    let second = ingest_file(
        &temp.data_dir(),
        &temp.entity_file("shorter-chain.yaml", &entities),
    );
    assert_ne!(first.id(), second.id());
    assert_eq!(listed_ids(&temp.data_dir()).len(), 2);
    let (before, after) = (
        stored(&temp.data_dir(), &first.id()),
        stored(&temp.data_dir(), &second.id()),
    );
    assert_eq!(after.content.nodes, before.content.nodes);
    assert_eq!(after.content.edges.len(), before.content.edges.len() - 1);
}

// ---------------------------------------------------------------------------------------
// Requirement: Raw entities and metadata outside the id
// ---------------------------------------------------------------------------------------

#[test]
fn volatile_fields_change() {
    let temp = TempDir::new();
    let first = ingest_fixture(&temp.data_dir(), "shared-database");

    let mut entities = fixture_entities("shared-database");
    for (index, entity) in entities.iter_mut().enumerate() {
        entity["metadata"]["uid"] = json!(format!("uid-{index}"));
        entity["metadata"]["etag"] = json!(format!("etag-{index}"));
        entity["metadata"]["annotations"] = json!({"example.com/added": "yes"});
    }
    let second = ingest_file(
        &temp.data_dir(),
        &temp.entity_file("volatile.yaml", &entities),
    );
    assert_eq!(first.id(), second.id());
    assert_eq!(listed_ids(&temp.data_dir()).len(), 1);
}

#[test]
fn stored_raw_entity_carries_no_definition_text() {
    let temp = TempDir::new();
    let run = ingest_fixture(&temp.data_dir(), "api-definitions");
    let snapshot = stored(&temp.data_dir(), &run.id());
    let apis = snapshot
        .raw
        .iter()
        .filter(|(id, _)| id.starts_with("api:"))
        .count();
    assert!(apis > 0);
    assert_eq!(snapshot.content.definitions.len(), apis);
    for (id, entity) in &snapshot.raw {
        let entity = entity.to_value().expect("a raw entity is JSON");
        assert!(entity["spec"].is_object(), "{id}");
        assert!(entity["spec"].get("definition").is_none(), "{id}");
    }
    // Nor does the file hold the text of one anywhere else.
    let definitions: Vec<String> = fixture_entities("api-definitions")
        .iter()
        .filter_map(|entity| entity["spec"]["definition"].as_str().map(str::to_owned))
        .filter(|definition| definition.len() > 40)
        .collect();
    assert!(!definitions.is_empty());
    let file = fs::read(SnapshotStore::open(temp.data_dir()).snapshot_path(&snapshot.id))
        .expect("the snapshot file is read");
    for definition in &definitions {
        let quoted = serde_json::to_string(definition).expect("JSON");
        assert!(!contains(&file, &quoted[1..quoted.len() - 1]));
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Idempotent ingestion
// ---------------------------------------------------------------------------------------

#[test]
fn two_runs_on_the_same_fixture() {
    let temp = TempDir::new();
    let catalog =
        MockCatalog::start(MockConfig::serving(fixture_entities("multi-path")).page_size(2));
    let first = ingest_catalog(&temp.data_dir(), &catalog);
    let second = ingest_catalog(&temp.data_dir(), &catalog);
    assert_eq!(first.id(), second.id());
    assert_eq!(listed_ids(&temp.data_dir()), [first.id()]);
    assert!(first.stdout.contains("status: stored\n"));
    assert!(second.stdout.contains("status: already stored"));
    // But for the status line, the two reports are the same, byte for byte.
    let rest = |run: &Run| -> Vec<String> {
        run.stdout
            .lines()
            .filter(|line| !line.starts_with("status: "))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(rest(&first), rest(&second));
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot immutability
// Requirement: Last-seen time per snapshot
// ---------------------------------------------------------------------------------------

#[test]
fn re_ingest_leaves_the_file_untouched() {
    let temp = TempDir::new();
    let first = ingest_fixture(&temp.data_dir(), "bridge");
    let store = SnapshotStore::open(temp.data_dir());
    let path = store.snapshot_path(&first.id());
    let bytes = fs::read(&path).expect("the snapshot file is read");
    let first_ingested = stored(&temp.data_dir(), &first.id()).meta.ingested_at;

    sleep(Duration::from_millis(20));
    // Later, and from a catalog: another raw part and another catalog URL are on offer.
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("bridge")));
    let second = ingest_catalog(&temp.data_dir(), &catalog);
    assert_eq!(first.id(), second.id());
    assert_eq!(fs::read(&path).expect("the snapshot file is read"), bytes);
    let after = stored(&temp.data_dir(), &first.id());
    assert_eq!(after.meta.ingested_at, first_ingested);
    assert_eq!(after.meta.catalog_url, "file");
}

#[test]
fn unchanged_catalog_ingested_later() {
    let temp = TempDir::new();
    let first = ingest_fixture(&temp.data_dir(), "star");
    let store = SnapshotStore::open(temp.data_dir());
    let t1 = store.list().expect("listed")[0].last_seen;
    sleep(Duration::from_millis(20));
    let second = ingest_fixture(&temp.data_dir(), "star");
    assert_eq!(first.id(), second.id());

    let listing = store.list().expect("listed");
    assert_eq!(listing.len(), 1);
    assert_eq!(listing[0].first_ingested, t1.to_string());
    assert!(listing[0].last_seen > t1);
}

// ---------------------------------------------------------------------------------------
// Requirement: Latest pointer
// Requirement: Snapshot listing
// ---------------------------------------------------------------------------------------

#[test]
fn pointer_follows_the_last_successful_ingest() {
    let temp = TempDir::new();
    let star = ingest_fixture(&temp.data_dir(), "star").id();
    sleep(Duration::from_millis(5));
    let cycle = ingest_fixture(&temp.data_dir(), "cycle").id();
    assert_eq!(latest(&temp.data_dir()).id, cycle);

    // "Listing two snapshots": `cycle` first and marked latest, each with both times.
    let listing = SnapshotStore::open(temp.data_dir()).list().expect("listed");
    assert_eq!(listing.len(), 2);
    assert_eq!((&listing[0].id, listing[0].latest), (&cycle, true));
    assert_eq!((&listing[1].id, listing[1].latest), (&star, false));
    for entry in &listing {
        assert_eq!(entry.first_ingested, entry.last_seen.to_string());
    }
}

#[test]
fn catalog_returns_to_an_earlier_state() {
    let temp = TempDir::new();
    let star = ingest_fixture(&temp.data_dir(), "star").id();
    ingest_fixture(&temp.data_dir(), "cycle").id();
    let again = ingest_fixture(&temp.data_dir(), "star").id();
    assert_eq!(star, again);
    assert_eq!(latest(&temp.data_dir()).id, star);
    assert_eq!(listed_ids(&temp.data_dir()).len(), 2);
}

// ---------------------------------------------------------------------------------------
// Requirement: Data directory
// ---------------------------------------------------------------------------------------

#[test]
fn two_data_directories_are_independent() {
    let temp = TempDir::new();
    let (a, b) = (temp.path().join("a"), temp.path().join("b"));
    ingest_fixture(&a, "star").id();
    assert_eq!(listed_ids(&a).len(), 1);
    assert!(listed_ids(&b).is_empty());
    assert!(!b.exists());
}

/// The directory cannot be written whoever runs the test, root included: its place is taken
/// by a file, or it lies under one.
#[test]
fn read_only_data_directory() {
    let temp = TempDir::new();
    let occupied = temp.file("occupied", "not a directory");
    for data_dir in [occupied.clone(), occupied.join("data")] {
        let run = ingest_fixture(&data_dir, "star");
        let message = run.failure();
        assert!(
            message.contains(&format!("`{}`", data_dir.display())),
            "{message}"
        );
        assert!(message.contains("cannot be written"), "{message}");
    }
    assert_eq!(
        fs::read(&occupied).expect("the file is read"),
        b"not a directory"
    );
}

/// "A data directory that does not exist SHALL be created by `ingest`", and "the tool SHALL
/// write nowhere else".
#[test]
fn ingest_creates_the_data_directory_and_writes_nowhere_else() {
    let temp = TempDir::new();
    let data_dir = temp.path().join("not/yet/there");
    let id = ingest_fixture(&data_dir, "star").id();
    let written: Vec<PathBuf> = files_under(temp.path()).into_keys().collect();
    assert_eq!(
        written,
        [
            PathBuf::from(format!("not/yet/there/last-seen/{id}")),
            PathBuf::from("not/yet/there/latest"),
            PathBuf::from(format!("not/yet/there/snapshots/{id}.json")),
        ]
    );
}

/// The data directory is the flag, else `TARGET_DATA_DIR`, else `data` under the working
/// directory.
#[test]
fn the_data_directory_is_the_flag_then_the_environment_then_the_default() {
    let temp = TempDir::new();
    let (by_flag, by_environment, working) = (
        temp.path().join("flag"),
        temp.path().join("environment"),
        temp.path().join("working"),
    );
    fs::create_dir(&working).expect("the directory is created");
    let run = |flag: Option<&Path>, environment: Option<&Path>| {
        let mut command = target();
        command
            .current_dir(&working)
            .arg("ingest")
            .arg("--from-file")
            .arg(fixture_path("star"));
        if let Some(flag) = flag {
            command.arg("--data-dir").arg(flag);
        }
        if let Some(environment) = environment {
            command.env("TARGET_DATA_DIR", environment);
        }
        Run::of(command.output().expect("the binary runs")).id()
    };

    run(Some(&by_flag), Some(&by_environment));
    assert_eq!(listed_ids(&by_flag).len(), 1);
    assert!(!by_environment.exists());

    run(None, Some(&by_environment));
    assert_eq!(listed_ids(&by_environment).len(), 1);
    assert!(!working.join("data").exists());

    run(None, None);
    assert_eq!(listed_ids(&working.join("data")).len(), 1);
}

// ---------------------------------------------------------------------------------------
// Requirement: Retention of the newest snapshots
// ---------------------------------------------------------------------------------------

#[test]
fn oldest_snapshot_removed() {
    let temp = TempDir::new();
    let star = ingest_fixture(&temp.data_dir(), "star").id();
    sleep(Duration::from_millis(5));
    let cycle = ingest_fixture(&temp.data_dir(), "cycle").id();
    sleep(Duration::from_millis(5));

    let output = target()
        .arg("ingest")
        .arg("--from-file")
        .arg(fixture_path("diamond"))
        .arg("--data-dir")
        .arg(temp.data_dir())
        .args(["--retention", "2"])
        .output()
        .expect("the binary runs");
    let run = Run::of(output);
    let diamond = run.id();
    assert!(
        run.stdout.contains("retention: 1 removed\n"),
        "{}",
        run.stdout
    );
    assert_eq!(listed_ids(&temp.data_dir()), [diamond, cycle]);
    assert!(
        SnapshotStore::open(temp.data_dir())
            .select(&Selector::Id(star))
            .is_err()
    );
}
