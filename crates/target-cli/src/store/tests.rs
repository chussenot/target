//! The scenarios of spec `snapshot-management` that rest on the store, one test per
//! scenario, named after it. The two diff requirements belong to task 2.9, and the scenarios
//! that run `target targets`, `whatif` and `dossier` to tasks 2.8 and 2.10.
//!
//! The spec words its scenarios with the `target` commands; no command reads or writes a
//! snapshot before task 1.8, so these tests ingest, select and list through the library, as
//! the commands will. Each test has its own data directory under the system's temporary
//! directory and a clock it sets itself.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use target_core::model::{Content, Node, SCHEMA_VERSION, SOURCE_BACKSTAGE, SnapshotId};
use target_core::normalize::{INGESTED_KINDS, Normalized, entity_ref, normalize};

use super::*;

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// A directory of its own for one test, removed when the test ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("target-store-test-{}-{serial}", process::id()));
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
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const T1: &str = "2026-12-29T10:00:00.000Z";
const T2: &str = "2026-12-29T11:00:00.000Z";
const T3: &str = "2026-12-29T12:00:00.000Z";
const T4: &str = "2026-12-29T13:00:00.000Z";

fn at(time: &str) -> FixedClock {
    FixedClock(time.parse().expect("a time in the store's format"))
}

/// The entities of a fixture, as the catalog API would return them.
fn entities(fixture: &str) -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage")
        .join(fixture)
        .join("entities.yaml");
    let yaml = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{fixture}: {error}"));
    serde_saphyr::from_multiple(&yaml).unwrap_or_else(|error| panic!("{fixture}: {error}"))
}

/// Normalizes entities the way a file ingest does: every entity of the file exists.
fn normalized(entities: &[Value]) -> Normalized {
    let existing: BTreeSet<String> = entities.iter().filter_map(entity_ref).collect();
    normalize(entities, &existing)
}

fn origin(catalog_url: &str) -> Origin {
    Origin {
        catalog_url: catalog_url.to_owned(),
        kinds_ingested: INGESTED_KINDS.iter().map(|&kind| kind.to_owned()).collect(),
        drift: false,
    }
}

/// Ingests a fixture from its files at the given time.
fn ingest(store: &SnapshotStore, fixture: &str, time: &str) -> Ingested {
    ingest_entities(store, &entities(fixture), time)
}

fn ingest_entities(store: &SnapshotStore, entities: &[Value], time: &str) -> Ingested {
    let Normalized { content, raw } = normalized(entities);
    store
        .ingest(content, raw, origin("file"), &at(time))
        .expect("the ingest succeeds")
}

/// The id a fixture gets, computed without any store.
fn id_of(fixture: &str) -> SnapshotId {
    normalized(&entities(fixture))
        .content
        .id()
        .expect("the fixture has an id")
}

fn listed_ids(store: &SnapshotStore) -> Vec<SnapshotId> {
    store
        .list()
        .expect("the listing succeeds")
        .into_iter()
        .map(|entry| entry.id)
        .collect()
}

fn select_id(store: &SnapshotStore, id: &SnapshotId) -> Result<Selected, StoreError> {
    store.select(&Selector::Id(id.clone()))
}

fn assert_unknown(store: &SnapshotStore, id: &SnapshotId) {
    match select_id(store, id) {
        Err(StoreError::UnknownSnapshot { value }) => assert_eq!(value, id.as_str()),
        other => panic!("expected an unknown snapshot, got {other:?}"),
    }
}

/// A content of one component, different for every `serial`.
fn tiny_content(serial: usize) -> Content {
    let name = format!("service-{serial}");
    Content {
        schema_version: SCHEMA_VERSION,
        nodes: vec![Node {
            id: format!("component:default/{name}"),
            kind: "component".to_owned(),
            entity_type: Some("service".to_owned()),
            name,
            namespace: "default".to_owned(),
            title: None,
            owner: None,
            system: None,
            domain: None,
            lifecycle: None,
            tags: Vec::new(),
            source: SOURCE_BACKSTAGE.to_owned(),
        }],
        edges: Vec::new(),
        definitions: BTreeMap::new(),
        findings: Vec::new(),
        kind_counts: BTreeMap::from([("component".to_owned(), 1)]),
    }
}

/// Every file under `dir`, by its path relative to `dir`, with its bytes.
fn files_under(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("the directory is read") {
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

// ---------------------------------------------------------------------------------------
// Requirement: Content-derived snapshot id
// ---------------------------------------------------------------------------------------

/// Scenario "Catalog URL does not change the id", at the store: the catalog URL is recorded
/// in the metadata and nowhere in the id. Task 1.8 runs it with mock catalogs.
#[test]
fn catalog_url_does_not_change_the_id() {
    let temp = TempDir::new();
    let Normalized { content, raw } = normalized(&entities("diamond"));
    let mut ids = BTreeSet::new();
    for (place, catalog_url) in [
        ("a", "http://127.0.0.1:7007"),
        ("b", "https://backstage.example.org"),
        ("c", "file"),
    ] {
        let store = SnapshotStore::open(temp.path().join(place));
        let ingested = store
            .ingest(content.clone(), raw.clone(), origin(catalog_url), &at(T1))
            .expect("the ingest succeeds");
        let selected = store.select(&Selector::Latest).expect("latest is selected");
        assert_eq!(selected.snapshot.meta.catalog_url, catalog_url);
        ids.insert(ingested.id);
    }
    assert_eq!(ids, BTreeSet::from([id_of("diamond")]));
}

// ---------------------------------------------------------------------------------------
// Requirement: Raw entities and metadata outside the id
// ---------------------------------------------------------------------------------------

#[test]
fn volatile_fields_change() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let first = ingest(&store, "shared-database", T1);

    let mut changed = entities("shared-database");
    for (index, entity) in changed.iter_mut().enumerate() {
        entity["metadata"]["uid"] = json!(format!("uid-{index}"));
        entity["metadata"]["etag"] = json!(format!("etag-{index}"));
        entity["metadata"]["annotations"] = json!({ "example.org/refreshed": "yes" });
    }
    let second = ingest_entities(&store, &changed, T2);

    assert_eq!(second.id, first.id);
    assert!(!second.created);
    assert_eq!(listed_ids(&store), std::slice::from_ref(&first.id));
    let snapshots = files_under(&temp.data_dir().join("snapshots"));
    assert_eq!(snapshots.len(), 1, "the data directory holds one snapshot");
}

#[test]
fn stored_raw_entity_carries_no_definition_text() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let ingested = ingest(&store, "api-definitions", T1);

    let bytes = fs::read(store.snapshot_path(&ingested.id)).expect("the snapshot file is read");
    let file: Value = serde_json::from_slice(&bytes).expect("the snapshot file is JSON");
    let raw = file["raw"].as_object().expect("the raw part is an object");
    assert!(!raw.is_empty());
    for (id, entity) in raw {
        assert!(
            entity.pointer("/spec/definition").is_none(),
            "{id} carries a definition"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Idempotent ingestion
// ---------------------------------------------------------------------------------------

#[test]
fn two_runs_on_the_same_fixture() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    assert!(listed_ids(&store).is_empty(), "the data directory is empty");

    let first = ingest(&store, "multi-path", T1);
    let second = ingest(&store, "multi-path", T2);

    assert_eq!(first.id, second.id);
    assert!(first.created);
    assert!(!second.created);
    assert_eq!(listed_ids(&store), [first.id]);
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot immutability
// ---------------------------------------------------------------------------------------

#[test]
fn re_ingest_leaves_the_file_untouched() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let first = ingest(&store, "bridge", T1);
    let path = store.snapshot_path(&first.id);
    let before = fs::read(&path).expect("the snapshot file is read");

    // Later, from another catalog URL, with drift, and with other raw entities.
    let mut later = entities("bridge");
    for entity in &mut later {
        entity["metadata"]["etag"] = json!("changed");
    }
    let Normalized { content, raw } = normalized(&later);
    let again = Origin {
        drift: true,
        ..origin("https://backstage.example.org")
    };
    let second = store
        .ingest(content, raw, again, &at(T2))
        .expect("the ingest succeeds");

    assert_eq!(second.id, first.id);
    assert_eq!(fs::read(&path).expect("the snapshot file is read"), before);
    let selected = select_id(&store, &first.id).expect("the snapshot is selected");
    assert_eq!(selected.snapshot.meta.ingested_at, T1);
    assert_eq!(selected.snapshot.meta.catalog_url, "file");
    assert!(!selected.snapshot.meta.drift);
}

/// The store's part of scenario "Analysis commands leave the file untouched": selecting and
/// listing write nothing at all. The commands themselves arrive with tasks 2.8 to 2.10.
#[test]
fn reading_leaves_the_data_directory_untouched() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let ingested = ingest(&store, "bridge", T1);
    let before = files_under(&temp.data_dir());

    store.select(&Selector::Latest).expect("latest is selected");
    select_id(&store, &ingested.id).expect("the id is selected");
    store
        .select(&Selector::Path(store.snapshot_path(&ingested.id)))
        .expect("the path is selected");
    store.list().expect("the listing succeeds");

    assert_eq!(files_under(&temp.data_dir()), before);
}

// ---------------------------------------------------------------------------------------
// Requirement: Last-seen time per snapshot
// ---------------------------------------------------------------------------------------

#[test]
fn unchanged_catalog_ingested_later() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let first = ingest(&store, "star", T1);
    let second = ingest(&store, "star", T2);
    assert_eq!(second.last_seen, at(T2).0);

    let listing = store.list().expect("the listing succeeds");
    assert_eq!(listing.len(), 1);
    assert_eq!(listing[0].id, first.id);
    assert_eq!(listing[0].first_ingested, T1);
    assert_eq!(listing[0].last_seen.to_string(), T2);

    let selected = select_id(&store, &first.id).expect("the snapshot is selected");
    assert_eq!(selected.last_seen, Some(at(T2).0));
}

/// The last-seen time lives outside the snapshot file, in the data directory.
#[test]
fn the_last_seen_time_is_kept_outside_the_snapshot_file() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let ingested = ingest(&store, "star", T1);
    ingest(&store, "star", T2);

    let record = temp.data_dir().join("last-seen").join(ingested.id.as_str());
    assert_eq!(
        fs::read_to_string(record).expect("the record is read"),
        format!("{T2}\n")
    );
    let file = fs::read_to_string(store.snapshot_path(&ingested.id)).expect("the file is read");
    assert!(!file.contains(T2));
}

// ---------------------------------------------------------------------------------------
// Requirement: Atomic snapshot write
// ---------------------------------------------------------------------------------------

#[test]
fn interrupted_write() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);

    // An ingest of `cycle` killed while it was writing its snapshot: the file was begun
    // where the store writes, and never given its name.
    let Normalized { content, raw } = normalized(&entities("cycle"));
    let meta = Meta {
        catalog_url: "file".to_owned(),
        ingested_at: T2.to_owned(),
        tool_version: TOOL_VERSION.to_owned(),
        kinds_ingested: Vec::new(),
        drift: false,
    };
    let cycle = Snapshot::new(content, raw, meta).expect("the snapshot is built");
    let bytes = serde_json::to_vec(&cycle).expect("the snapshot is serialized");
    let partial = store
        .stage(&bytes[..bytes.len() / 2])
        .expect("the write begins");
    assert!(partial.exists());

    assert_eq!(listed_ids(&store), std::slice::from_ref(&star.id));
    let latest = store.select(&Selector::Latest).expect("latest is selected");
    assert_eq!(latest.snapshot.id, star.id);
    assert_unknown(&store, &cycle.id);
    assert!(!store.snapshot_path(&cycle.id).exists());

    // The same ingest, run again to its end, stores the snapshot whole.
    let retried = ingest(&store, "cycle", T3);
    assert_eq!(retried.id, cycle.id);
    assert!(retried.created);
    assert_eq!(listed_ids(&store), [cycle.id, star.id]);
}

/// A reader never observes a partial snapshot: a file is under its id only once it is
/// complete, so whatever else lies in the snapshot directory is not a snapshot.
#[test]
fn a_file_that_is_not_under_an_id_is_not_a_snapshot() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    let cycle = id_of("cycle");
    let snapshots = temp.data_dir().join("snapshots");
    fs::write(snapshots.join(format!("{cycle}.json.tmp")), b"{\"id\":").expect("written");
    fs::write(snapshots.join("notes.json"), b"{}").expect("written");

    assert_eq!(listed_ids(&store), [star.id]);
    assert_unknown(&store, &cycle);
}

// ---------------------------------------------------------------------------------------
// Requirement: Latest pointer
// ---------------------------------------------------------------------------------------

#[test]
fn pointer_follows_the_last_successful_ingest() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    assert_eq!(store.latest().expect("the pointer is read"), Some(star.id));
    let cycle = ingest(&store, "cycle", T2);

    let latest = store.select(&Selector::Latest).expect("latest is selected");
    assert_eq!(latest.snapshot.id, cycle.id);
    assert_eq!(latest.snapshot.id, id_of("cycle"));
}

#[test]
fn catalog_returns_to_an_earlier_state() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    ingest(&store, "cycle", T2);
    ingest(&store, "star", T3);

    let latest = store.select(&Selector::Latest).expect("latest is selected");
    assert_eq!(latest.snapshot.id, star.id);
    assert_eq!(store.list().expect("the listing succeeds").len(), 2);
}

/// An ingest that fails leaves the pointer and the snapshots as they were.
#[test]
fn a_failed_ingest_leaves_the_pointer_where_it_was() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    let before = files_under(&temp.data_dir());

    // Not a canonical model: the same node twice.
    let mut content = tiny_content(1);
    content.nodes.push(content.nodes[0].clone());
    let error = store
        .ingest(content, BTreeMap::new(), origin("file"), &at(T2))
        .expect_err("the ingest fails");
    assert!(matches!(
        error,
        StoreError::Model(ModelError::DuplicateNode(_))
    ));

    assert_eq!(store.latest().expect("the pointer is read"), Some(star.id));
    assert_eq!(files_under(&temp.data_dir()), before);
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot selection by id, latest or path
// ---------------------------------------------------------------------------------------

#[test]
fn selection_by_id() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    let cycle = ingest(&store, "cycle", T2);
    assert_eq!(store.latest().expect("the pointer is read"), Some(cycle.id));

    let selected = store
        .select(&Selector::parse(star.id.as_str()))
        .expect("the id is selected");
    assert_eq!(selected.snapshot.id, star.id);
    assert_eq!(selected.snapshot.id, id_of("star"));
}

#[test]
fn selection_by_path() {
    let temp = TempDir::new();
    let original = SnapshotStore::open(temp.path().join("original"));
    let star = ingest(&original, "star", T1);
    let copy = temp.path().join("star-copy.json");
    fs::copy(original.snapshot_path(&star.id), &copy).expect("the file is copied");

    let empty = SnapshotStore::open(temp.path().join("empty"));
    let selector = Selector::parse(copy.to_str().expect("the path is UTF-8"));
    assert_eq!(selector, Selector::Path(copy));
    let selected = empty.select(&selector).expect("the path is selected");

    assert_eq!(selected.snapshot.id, star.id);
    assert_eq!(selected.last_seen, None);
    assert!(
        !temp.path().join("empty").exists(),
        "reading creates nothing"
    );
}

#[test]
fn unknown_id() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    ingest(&store, "star", T1);
    let absent = id_of("cycle");

    let error = store
        .select(&Selector::parse(absent.as_str()))
        .expect_err("the id is not stored");
    assert!(matches!(error, StoreError::UnknownSnapshot { .. }));
    assert!(error.to_string().contains(absent.as_str()), "{error}");
}

/// "`latest` in an empty data directory SHALL fail with ... a message naming the value."
#[test]
fn latest_in_an_empty_data_directory() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());

    let error = store
        .select(&Selector::default())
        .expect_err("nothing was ingested");
    assert!(matches!(error, StoreError::NoLatest { .. }));
    assert!(error.to_string().contains("`latest`"), "{error}");
}

/// "A value that matches no snapshot ... SHALL fail with ... a message naming the value."
#[test]
fn a_value_that_matches_no_snapshot() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    ingest(&store, "star", T1);

    for value in ["abc123", "no/such/file.json", "LATEST"] {
        let error = store
            .select(&Selector::parse(value))
            .expect_err("nothing matches");
        assert!(matches!(error, StoreError::UnknownSnapshot { .. }));
        assert!(error.to_string().contains(value), "{error}");
    }
}

#[test]
fn the_selector_reads_latest_an_id_or_a_path() {
    let id = id_of("star");
    assert_eq!(Selector::default(), Selector::Latest);
    assert_eq!(Selector::parse("latest"), Selector::Latest);
    assert_eq!(Selector::parse(id.as_str()), Selector::Id(id.clone()));
    // A prefix of an id is not an id.
    assert_eq!(
        Selector::parse(&id.as_str()[..12]),
        Selector::Path(PathBuf::from(&id.as_str()[..12]))
    );
    assert_eq!(
        Selector::parse("./snapshots/star.json"),
        Selector::Path(PathBuf::from("./snapshots/star.json"))
    );
    for value in ["latest", id.as_str(), "./snapshots/star.json"] {
        assert_eq!(Selector::parse(value).to_string(), value);
    }
}

/// A snapshot file changed after it was written is refused, whichever way it is selected.
#[test]
fn a_tampered_snapshot_file_is_refused() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    let path = store.snapshot_path(&star.id);

    let bytes = fs::read(&path).expect("the snapshot file is read");
    let mut file: Value = serde_json::from_slice(&bytes).expect("the snapshot file is JSON");
    file["content"]["nodes"][0]["owner"] = json!("group:default/somebody-else");
    fs::write(&path, serde_json::to_vec(&file).expect("serialized")).expect("written");

    for selector in [
        Selector::Latest,
        Selector::Id(star.id.clone()),
        Selector::Path(path.clone()),
    ] {
        let error = store.select(&selector).expect_err("the file was changed");
        assert!(
            matches!(
                error,
                StoreError::Tampered {
                    source: ModelError::SnapshotIdMismatch { .. },
                    ..
                }
            ),
            "{error:?}"
        );
    }
    assert!(matches!(store.list(), Err(StoreError::Tampered { .. })));
}

#[test]
fn a_file_that_is_not_a_snapshot_is_refused() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let path = temp.path().join("not-a-snapshot.json");
    fs::write(&path, b"{\"id\": 1}").expect("written");

    let error = store
        .select(&Selector::Path(path))
        .expect_err("not a snapshot");
    assert!(matches!(error, StoreError::NotASnapshot { .. }));
}

/// A valid snapshot stored under the id of another is not that other snapshot.
#[test]
fn a_snapshot_under_the_wrong_id_is_refused() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    let cycle = id_of("cycle");
    fs::copy(store.snapshot_path(&star.id), store.snapshot_path(&cycle)).expect("copied");

    let error = select_id(&store, &cycle).expect_err("the file holds another snapshot");
    assert!(matches!(error, StoreError::MisplacedSnapshot { .. }));
}

// ---------------------------------------------------------------------------------------
// Requirement: Data directory
// ---------------------------------------------------------------------------------------

#[test]
fn two_data_directories_are_independent() {
    let temp = TempDir::new();
    let a = SnapshotStore::open(temp.path().join("a"));
    let b = SnapshotStore::open(temp.path().join("b"));
    ingest(&a, "star", T1);

    assert!(b.list().expect("the listing succeeds").is_empty());
    assert_eq!(b.latest().expect("the pointer is read"), None);
    assert!(!temp.path().join("b").exists(), "listing creates nothing");
}

/// The directory cannot be written whoever runs the test, root included: its place is taken
/// by a file, or it lies under one.
#[test]
fn read_only_data_directory() {
    let temp = TempDir::new();
    let file = temp.path().join("occupied");
    fs::write(&file, b"not a directory").expect("written");

    for data_dir in [file.clone(), file.join("data")] {
        let store = SnapshotStore::open(&data_dir);
        let error = store
            .ingest(tiny_content(1), BTreeMap::new(), origin("file"), &at(T1))
            .expect_err("the data directory cannot be written");
        assert!(matches!(error, StoreError::Write { .. }), "{error:?}");
        let message = error.to_string();
        assert!(
            message.contains(&format!("`{}`", data_dir.display())),
            "{message}"
        );
    }
    assert_eq!(
        fs::read(&file).expect("the file is read"),
        b"not a directory"
    );
}

/// "A data directory that does not exist SHALL be created by `ingest`", and "the tool SHALL
/// write nowhere else".
#[test]
fn ingest_creates_the_data_directory_and_writes_nowhere_else() {
    let temp = TempDir::new();
    let data_dir = temp.path().join("not/yet/there");
    let store = SnapshotStore::open(&data_dir);
    let ingested = ingest(&store, "star", T1);

    let id = ingested.id.as_str();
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

#[test]
fn the_data_directory_is_the_flag_then_the_environment_then_the_default() {
    let flag = Path::new("/from/flag");
    let environment = OsStr::new("/from/environment");
    assert_eq!(resolve_data_dir(Some(flag), Some(environment)), flag);
    assert_eq!(
        resolve_data_dir(None, Some(environment)),
        Path::new("/from/environment")
    );
    assert_eq!(resolve_data_dir(None, None), Path::new(DEFAULT_DATA_DIR));
    assert_eq!(
        resolve_data_dir(None, Some(OsStr::new(""))),
        Path::new(DEFAULT_DATA_DIR)
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot listing
// ---------------------------------------------------------------------------------------

#[test]
fn listing_two_snapshots() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    let cycle = ingest(&store, "cycle", T2);
    let star_content = normalized(&entities("star")).content;
    let cycle_content = normalized(&entities("cycle")).content;

    assert_eq!(
        store.list().expect("the listing succeeds"),
        [
            ListEntry {
                id: cycle.id,
                first_ingested: T2.to_owned(),
                last_seen: at(T2).0,
                tool_version: TOOL_VERSION.to_owned(),
                nodes: cycle_content.nodes.len(),
                edges: cycle_content.edges.len(),
                drift: false,
                latest: true,
            },
            ListEntry {
                id: star.id,
                first_ingested: T1.to_owned(),
                last_seen: at(T1).0,
                tool_version: TOOL_VERSION.to_owned(),
                nodes: star_content.nodes.len(),
                edges: star_content.edges.len(),
                drift: false,
                latest: false,
            },
        ]
    );
}

/// "Ordered by last-seen time, newest first, ties broken by id", and "whether drift was
/// recorded".
#[test]
fn the_listing_is_ordered_by_last_seen_then_id() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let mut same_time = Vec::new();
    for serial in 0..4 {
        let drifted = Origin {
            drift: serial == 2,
            ..origin("file")
        };
        let ingested = store
            .ingest(tiny_content(serial), BTreeMap::new(), drifted, &at(T2))
            .expect("the ingest succeeds");
        same_time.push((ingested.id, serial == 2));
    }
    let older = ingest(&store, "star", T1);
    let newer = ingest(&store, "cycle", T3);
    // Seen again: `star`, first ingested before all the others, is now the newest.
    ingest(&store, "star", T4);

    same_time.sort();
    let mut expected = vec![(older.id.clone(), false), (newer.id, false)];
    expected.extend(same_time);
    let listing = store.list().expect("the listing succeeds");
    let listed: Vec<(SnapshotId, bool)> = listing
        .iter()
        .map(|entry| (entry.id.clone(), entry.drift))
        .collect();
    assert_eq!(listed, expected);
    let latest: Vec<&SnapshotId> = listing
        .iter()
        .filter(|entry| entry.latest)
        .map(|entry| &entry.id)
        .collect();
    assert_eq!(latest, [&older.id]);
}

// ---------------------------------------------------------------------------------------
// Requirement: Retention of the newest snapshots
// ---------------------------------------------------------------------------------------

#[test]
fn oldest_snapshot_removed() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir()).with_retention(2);
    let star = ingest(&store, "star", T1);
    let cycle = ingest(&store, "cycle", T2);
    assert!(star.retention.expect("retention ran").is_empty());
    assert!(cycle.retention.expect("retention ran").is_empty());

    let diamond = ingest(&store, "diamond", T3);

    assert_eq!(
        diamond.retention.expect("retention ran"),
        std::slice::from_ref(&star.id)
    );
    assert_eq!(listed_ids(&store), [diamond.id, cycle.id]);
    assert_unknown(&store, &star.id);
    let last_seen = files_under(&temp.data_dir().join("last-seen"));
    assert!(
        !last_seen.contains_key(Path::new(star.id.as_str())),
        "the last-seen record goes with the snapshot"
    );
    assert_eq!(last_seen.len(), 2);
}

#[test]
fn snapshot_being_served_is_kept() {
    let temp = TempDir::new();
    // The service: it ingested `star`, serves it, and does not refresh meanwhile.
    let service = SnapshotStore::open(temp.data_dir()).with_retention(1);
    let star = ingest(&service, "star", T1);
    service
        .set_serving(Some(&star.id))
        .expect("the served snapshot is recorded");

    // Another process: its own handle on the same data directory.
    let other = SnapshotStore::open(temp.data_dir()).with_retention(1);
    let cycle = ingest(&other, "cycle", T2);
    let diamond = ingest(&other, "diamond", T3);

    let listing = other.list().expect("the listing succeeds");
    let listed: Vec<(&SnapshotId, bool)> = listing
        .iter()
        .map(|entry| (&entry.id, entry.latest))
        .collect();
    assert_eq!(listed, [(&diamond.id, true), (&star.id, false)]);
    assert_unknown(&other, &cycle.id);

    // Once the service serves it no longer, the next ingest lets it go.
    service.set_serving(None).expect("the record is removed");
    assert_eq!(service.serving().expect("the record is read"), None);
    let again = ingest(&other, "diamond", T4);
    assert_eq!(again.retention.expect("retention ran"), [star.id]);
    assert_eq!(listed_ids(&other), [diamond.id]);
}

#[test]
fn default_retention() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    assert_eq!(store.retention(), 30);
    let base = at(T1).0.unix_millis();
    let ingest_at = |serial: usize| {
        let offset = u64::try_from(serial).expect("a small number") * 1_000;
        let clock = FixedClock(Timestamp::from_unix_millis(base + offset).expect("in range"));
        store
            .ingest(
                tiny_content(serial),
                BTreeMap::new(),
                origin("file"),
                &clock,
            )
            .expect("the ingest succeeds")
    };
    let stored: Vec<SnapshotId> = (0..30).map(|serial| ingest_at(serial).id).collect();
    assert_eq!(listed_ids(&store).len(), 30);

    let new = ingest_at(30);

    assert_eq!(new.retention.expect("retention ran"), [stored[0].clone()]);
    let listed = listed_ids(&store);
    assert_eq!(listed.len(), 30);
    assert_eq!(listed[0], new.id);
    assert!(
        !listed.contains(&stored[0]),
        "the oldest is the one deleted"
    );
}

/// "A pinned snapshot MUST NOT be deleted: pinned means the target of the latest pointer".
#[test]
fn the_latest_snapshot_is_kept_whatever_the_retention() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir()).with_retention(1);
    let cycle = ingest(&store, "cycle", T2);
    // `star` is ingested with a clock that went backwards: it is the latest and not the
    // newest.
    let star = ingest(&store, "star", T1);

    assert_eq!(listed_ids(&store), [cycle.id, star.id.clone()]);
    assert_eq!(store.latest().expect("the pointer is read"), Some(star.id));

    let none = SnapshotStore::open(temp.data_dir()).with_retention(0);
    let diamond = ingest(&none, "diamond", T3);
    assert_eq!(listed_ids(&none), [diamond.id]);
}

// ---------------------------------------------------------------------------------------
// The data directory holds the whole catalog: nobody but its owner reads it
// (`docs/explanation/architecture.md` §8).
// ---------------------------------------------------------------------------------------

/// Every path under `dir`, `dir` included, with the permission bits of its mode.
#[cfg(unix)]
fn modes(dir: &Path) -> BTreeMap<PathBuf, u32> {
    use std::os::unix::fs::PermissionsExt;

    let mut found = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(path) = pending.pop() {
        let metadata = fs::symlink_metadata(&path).expect("the path is read");
        found.insert(path.clone(), metadata.permissions().mode() & 0o777);
        if metadata.is_dir() {
            for entry in fs::read_dir(&path).expect("the directory is listed") {
                pending.push(entry.expect("the entry is read").path());
            }
        }
    }
    found
}

/// A data directory the store creates, its directories and every file in it are readable
/// and writable by their owner only: `0700` and `0600`.
#[cfg(unix)]
#[test]
fn the_data_directory_and_its_files_are_private_to_their_owner() {
    let temp = TempDir::new();
    let store = SnapshotStore::open(temp.data_dir());
    let star = ingest(&store, "star", T1);
    ingest(&store, "star", T2);
    ingest(&store, "diamond", T3);
    store
        .set_serving(Some(&star.id))
        .expect("the record is written");

    let modes = modes(&temp.data_dir());
    let data_dir = temp.data_dir();
    for name in ["", "snapshots", "last-seen", "tmp"] {
        let path = if name.is_empty() {
            data_dir.clone()
        } else {
            data_dir.join(name)
        };
        assert_eq!(modes.get(&path), Some(&0o700), "{}", path.display());
    }
    let files: Vec<(&PathBuf, &u32)> = modes.iter().filter(|(path, _)| path.is_file()).collect();
    // Two snapshots, their two last-seen records, `latest` and `serving`.
    assert_eq!(files.len(), 6, "{files:?}");
    for (path, mode) in files {
        assert_eq!(*mode, 0o600, "{}", path.display());
    }
}

/// A data directory that exists is the operator's, a mount point for instance: its mode is
/// left as it is. What the store creates in it is private all the same.
#[cfg(unix)]
#[test]
fn an_existing_data_directory_keeps_its_mode_and_what_is_made_in_it_is_private() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new();
    let data_dir = temp.data_dir();
    fs::create_dir(&data_dir).expect("the directory is created");
    fs::set_permissions(&data_dir, fs::Permissions::from_mode(0o755)).expect("the mode is set");
    let store = SnapshotStore::open(&data_dir);
    ingest(&store, "star", T1);

    let modes = modes(&data_dir);
    assert_eq!(modes.get(&data_dir), Some(&0o755));
    for (path, mode) in &modes {
        if *path != data_dir {
            assert_eq!(mode & 0o077, 0, "{}: {mode:o}", path.display());
        }
    }
}
