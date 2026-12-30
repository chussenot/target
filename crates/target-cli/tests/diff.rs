//! `target diff`, run as a user runs it: the scenarios of spec `snapshot-management` on
//! "Snapshot diff as set arithmetic" and "Diff reports changed records", one test per
//! scenario, named after it.
//!
//! Every test ingests a fixture from its files and a modified copy of it, written in a
//! temporary directory, into one data directory, then starts the binary. The JSON format is
//! the document the two others are rendered from. The set arithmetic itself is held on
//! generated catalogs in `crates/target-core/src/diff/tests.rs`, and the scenario "Analysis
//! commands leave the file untouched" in `whatif.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

mod common;

use common::fixture_entities;

const FORMATS: [&str; 3] = ["table", "json", "md"];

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
            std::env::temp_dir().join(format!("target-diff-test-{}-{serial}", std::process::id()));
        // Left by an earlier run of the same pid, if at all.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the temporary directory is created");
        Self(path)
    }

    fn data_dir(&self) -> PathBuf {
        self.0.join("data")
    }

    /// Ingests entities from an entity file written here, one document each, and gives the
    /// snapshot id. Each document is JSON, which is YAML.
    fn ingest(&self, name: &str, entities: &[Value]) -> String {
        let mut text = String::new();
        for entity in entities {
            text.push_str("---\n");
            text.push_str(&entity.to_string());
            text.push('\n');
        }
        let path = self.0.join(format!("{name}.yaml"));
        fs::write(&path, text).expect("the file is written");
        let output = target()
            .arg("ingest")
            .arg("--from-file")
            .arg(&path)
            .arg("--data-dir")
            .arg(self.data_dir())
            .output()
            .expect("the binary runs");
        let run = Run::of(output);
        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        run.stdout
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("snapshot "))
            .expect("the first line names the snapshot")
            .to_owned()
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

    /// The report, after checking that the command succeeded and said nothing else.
    fn report(&self) -> &str {
        assert_eq!(self.code, Some(0), "stderr: {}", self.stderr);
        assert_eq!(self.stderr, "");
        &self.stdout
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

/// `target diff <a> <b> --data-dir <data_dir> <arguments>`.
fn diff(data_dir: &Path, a: &str, b: &str, arguments: &[&str]) -> Run {
    let output = target()
        .arg("diff")
        .arg(a)
        .arg(b)
        .arg("--data-dir")
        .arg(data_dir)
        .args(arguments)
        .output()
        .expect("the binary runs");
    Run::of(output)
}

/// The JSON document of `target diff <a> <b>`.
fn json_of(dir: &TempDir, a: &str, b: &str) -> Value {
    let run = diff(&dir.data_dir(), a, b, &["--format", "json"]);
    serde_json::from_str(run.report()).expect("the output is JSON")
}

fn at<'a>(value: &'a Value, pointer: &str) -> &'a Value {
    value
        .pointer(pointer)
        .unwrap_or_else(|| panic!("no `{pointer}` in {value}"))
}

fn strings(value: &Value, pointer: &str) -> Vec<String> {
    at(value, pointer)
        .as_array()
        .unwrap_or_else(|| panic!("`{pointer}` is not a list"))
        .iter()
        .map(|item| item.as_str().expect("a string").to_owned())
        .collect()
}

fn length(value: &Value, pointer: &str) -> usize {
    at(value, pointer)
        .as_array()
        .unwrap_or_else(|| panic!("`{pointer}` is not a list"))
        .len()
}

/// The ref of an entity: `kind:namespace/name`, lower case.
fn entity_ref(entity: &Value) -> String {
    format!(
        "{}:{}/{}",
        entity["kind"].as_str().expect("a kind"),
        entity["metadata"]["namespace"]
            .as_str()
            .unwrap_or("default"),
        entity["metadata"]["name"].as_str().expect("a name")
    )
    .to_lowercase()
}

fn entity_mut<'a>(entities: &'a mut [Value], wanted: &str) -> &'a mut Value {
    entities
        .iter_mut()
        .find(|entity| entity_ref(entity) == wanted)
        .unwrap_or_else(|| panic!("no entity `{wanted}`"))
}

fn add_relation(entity: &mut Value, relation_type: &str, target_ref: &str) {
    entity["relations"]
        .as_array_mut()
        .expect("relations")
        .push(json!({"type": relation_type, "targetRef": target_ref}));
}

fn remove_relation(entity: &mut Value, relation_type: &str, target_ref: &str) {
    let relations = entity["relations"].as_array_mut().expect("relations");
    let before = relations.len();
    relations.retain(|relation| {
        !(relation["type"] == relation_type && relation["targetRef"] == target_ref)
    });
    assert_eq!(before - relations.len(), 1, "{relation_type} {target_ref}");
}

/// `linear-chain` plus one component, `e`, that depends on the head of the chain, `a`. The
/// new component declares no owner and no system: one node and one edge more, and nothing
/// else.
fn chain_plus_one() -> Vec<Value> {
    let mut entities = fixture_entities("linear-chain");
    add_relation(
        entity_mut(&mut entities, "component:default/a"),
        "dependencyOf",
        "component:default/e",
    );
    entities.push(json!({
        "apiVersion": "backstage.io/v1alpha1",
        "kind": "Component",
        "metadata": {"name": "e", "namespace": "default"},
        "spec": {"type": "service", "lifecycle": "production",
                 "dependsOn": ["component:default/a"]},
        "relations": [{"type": "dependsOn", "targetRef": "component:default/a"}],
    }));
    entities
}

/// A data directory with A, `linear-chain`, and B, `linear-chain` plus one component.
fn chain_and_longer_chain() -> (TempDir, String, String) {
    let dir = TempDir::new();
    let a = dir.ingest("a", &fixture_entities("linear-chain"));
    let b = dir.ingest("b", &chain_plus_one());
    assert_ne!(a, b);
    (dir, a, b)
}

const ADDED_NODE: &str = "component:default/e";
const ADDED_EDGE: &str = "component:default/e technical component:default/a";

/// Every list of a diff document is empty.
fn assert_empty(document: &Value) {
    for records in ["nodes", "edges", "definitions"] {
        for list in ["added", "removed", "changed"] {
            assert_eq!(
                length(document, &format!("/data/{records}/{list}")),
                0,
                "{records} {list}"
            );
        }
    }
    assert_eq!(length(document, "/data/findings/added"), 0);
    assert_eq!(length(document, "/data/findings/removed"), 0);
    assert_eq!(length(document, "/data/kindCounts"), 0);
    assert_eq!(at(document, "/data/schemaVersion"), &Value::Null);
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot diff as set arithmetic
// ---------------------------------------------------------------------------------------

/// Scenario: One dependency added.
#[test]
fn one_dependency_added() {
    let (dir, a, b) = chain_and_longer_chain();
    let document = json_of(&dir, &a, &b);

    assert_eq!(strings(&document, "/data/nodes/added"), [ADDED_NODE]);
    assert_eq!(strings(&document, "/data/edges/added"), [ADDED_EDGE]);
    assert_eq!(length(&document, "/data/nodes/removed"), 0);
    assert_eq!(length(&document, "/data/edges/removed"), 0);
    // Nothing else of the two differs but the count of components seen.
    assert_eq!(length(&document, "/data/nodes/changed"), 0);
    assert_eq!(length(&document, "/data/edges/changed"), 0);
    assert_eq!(
        at(&document, "/data/kindCounts"),
        &json!([{"kind": "component", "from": 8, "to": 9}])
    );
    // Both snapshot ids are stated.
    assert_eq!(at(&document, "/from/id"), &json!(a));
    assert_eq!(at(&document, "/to/id"), &json!(b));
    assert_eq!(at(&document, "/data/sameSnapshot"), &json!(false));

    // The table and the Markdown are rendered from the JSON document: same ids, same counts.
    for format in ["table", "md"] {
        let run = diff(&dir.data_dir(), &a, &b, &["--format", format]);
        let output = run.report();
        for stated in [a.as_str(), b.as_str(), ADDED_NODE, ADDED_EDGE, "Added (1)"] {
            assert!(output.contains(stated), "{format}: `{stated}` in {output}");
        }
        assert!(!output.contains("Removed ("), "{format}: {output}");
        assert!(!output.contains("Changed ("), "{format}: {output}");
    }
    let markdown = diff(&dir.data_dir(), &a, &b, &["--format", "md"]);
    assert!(markdown.report().contains("| Nodes | 1 | 0 | 0 |"));
    assert!(markdown.report().contains("| Edges | 1 | 0 | 0 |"));
}

/// Scenario: Arguments swapped.
#[test]
fn arguments_swapped() {
    let (dir, a, b) = chain_and_longer_chain();
    let forward = json_of(&dir, &a, &b);
    let backward = json_of(&dir, &b, &a);

    for records in ["nodes", "edges", "definitions", "findings"] {
        assert_eq!(
            at(&backward, &format!("/data/{records}/added")),
            at(&forward, &format!("/data/{records}/removed")),
            "{records}"
        );
        assert_eq!(
            at(&backward, &format!("/data/{records}/removed")),
            at(&forward, &format!("/data/{records}/added")),
            "{records}"
        );
    }
    assert_eq!(strings(&backward, "/data/nodes/removed"), [ADDED_NODE]);
    assert_eq!(strings(&backward, "/data/edges/removed"), [ADDED_EDGE]);
    assert_eq!(length(&backward, "/data/nodes/added"), 0);
    assert_eq!(at(&backward, "/from/id"), at(&forward, "/to/id"));
    assert_eq!(at(&backward, "/to/id"), at(&forward, "/from/id"));
}

/// Scenario: Snapshot compared with itself. By id, by `latest` and by path.
#[test]
fn snapshot_compared_with_itself() {
    let (dir, a, b) = chain_and_longer_chain();
    let file = dir
        .data_dir()
        .join("snapshots")
        .join(format!("{b}.json"))
        .display()
        .to_string();
    for (first, second) in [
        (a.as_str(), a.as_str()),
        ("latest", "latest"),
        // B is the latest: the three selectors name one snapshot.
        (b.as_str(), "latest"),
        (file.as_str(), b.as_str()),
    ] {
        for format in FORMATS {
            let run = diff(&dir.data_dir(), first, second, &["--format", format]);
            assert_eq!(run.code, Some(0), "{first} {second} {format}");
            assert!(!run.report().is_empty());
        }
        let document = json_of(&dir, first, second);
        assert_empty(&document);
        assert_eq!(at(&document, "/data/sameSnapshot"), &json!(true));
        assert_eq!(at(&document, "/from/id"), at(&document, "/to/id"));
    }
    let markdown = diff(&dir.data_dir(), &a, &a, &["--format", "md"]);
    assert!(
        markdown
            .report()
            .contains("A and B are the same snapshot: every list is empty.")
    );
}

/// The requirement beside its scenarios: each argument accepts an id, `latest` or a path;
/// the same pair gives byte-identical output on every run; lists are sorted by id; a value
/// that matches no snapshot fails and names the value.
#[test]
fn selectors_formats_and_repeatability() {
    let (dir, a, b) = chain_and_longer_chain();
    let path_of = |id: &str| {
        let stored = dir.data_dir().join("snapshots").join(format!("{id}.json"));
        // A copy outside the data directory is the same snapshot.
        let copy = dir.0.join(format!("copy-{id}.json"));
        fs::copy(stored, &copy).expect("the snapshot is copied");
        copy.display().to_string()
    };
    let (path_a, path_b) = (path_of(&a), path_of(&b));
    for format in FORMATS {
        let by_id = diff(&dir.data_dir(), &a, &b, &["--format", format]);
        let first = by_id.report().to_owned();
        assert_eq!(
            diff(&dir.data_dir(), &a, &b, &["--format", format]).report(),
            first,
            "{format}: two runs"
        );
        assert_eq!(
            diff(&dir.data_dir(), &a, "latest", &["--format", format]).report(),
            first,
            "{format}: latest"
        );
        assert_eq!(
            diff(&dir.data_dir(), &path_a, &path_b, &["--format", format]).report(),
            first,
            "{format}: paths"
        );
        // Paths need no data directory.
        let elsewhere = dir.0.join("empty");
        assert_eq!(
            diff(&elsewhere, &path_a, &path_b, &["--format", format]).report(),
            first,
            "{format}: paths, empty data directory"
        );
        assert!(!elsewhere.exists(), "a diff creates nothing");
    }
    // The table is the default format.
    assert_eq!(
        diff(&dir.data_dir(), &a, &b, &[]).report(),
        diff(&dir.data_dir(), &a, &b, &["--format", "table"]).report()
    );

    let unknown = "ab".repeat(32);
    for (first, second, named) in [
        (unknown.as_str(), a.as_str(), unknown.as_str()),
        (a.as_str(), "./no-such-file.json", "./no-such-file.json"),
    ] {
        let run = diff(&dir.data_dir(), first, second, &[]);
        assert_eq!(run.code, Some(1));
        assert_eq!(run.stdout, "", "no partial report");
        assert!(run.stderr.contains(named), "{}", run.stderr);
    }
    let empty = TempDir::new();
    let run = diff(&empty.data_dir(), "latest", "latest", &[]);
    assert_eq!(run.code, Some(1));
    assert!(run.stderr.contains("latest"), "{}", run.stderr);
}

/// Lists are sorted by id, whatever the order of the entities.
#[test]
fn lists_are_sorted_by_id() {
    let dir = TempDir::new();
    let a = dir.ingest("a", &fixture_entities("star"));
    let b = dir.ingest("b", &fixture_entities("cycle"));
    let document = json_of(&dir, &a, &b);
    for pointer in [
        "/data/nodes/added",
        "/data/nodes/removed",
        "/data/edges/added",
        "/data/edges/removed",
    ] {
        let ids = strings(&document, pointer);
        assert!(ids.len() > 3, "{pointer}");
        assert!(ids.is_sorted(), "{pointer}: {ids:?}");
    }
    // The island is in both fixtures, unchanged: none of it is listed.
    let all = document.to_string();
    assert!(!all.contains("extra-"), "{all}");
}

// ---------------------------------------------------------------------------------------
// Requirement: Diff reports changed records
// ---------------------------------------------------------------------------------------

/// Scenario: Owner changed. The hub of `star` is owned by another group of the fixture.
#[test]
fn owner_changed() {
    const HUB: &str = "resource:default/h";
    let dir = TempDir::new();
    let a = dir.ingest("a", &fixture_entities("star"));

    let mut entities = fixture_entities("star");
    let hub = entity_mut(&mut entities, HUB);
    hub["spec"]["owner"] = json!("group:default/team-extra");
    remove_relation(hub, "ownedBy", "group:default/team-star");
    add_relation(hub, "ownedBy", "group:default/team-extra");
    remove_relation(
        entity_mut(&mut entities, "group:default/team-star"),
        "ownerOf",
        HUB,
    );
    add_relation(
        entity_mut(&mut entities, "group:default/team-extra"),
        "ownerOf",
        HUB,
    );
    let b = dir.ingest("b", &entities);
    assert_ne!(a, b);

    let document = json_of(&dir, &a, &b);
    assert_eq!(
        at(&document, "/data/nodes/changed"),
        &json!([{"id": HUB, "fields": ["owner"]}])
    );
    assert_eq!(length(&document, "/data/nodes/added"), 0);
    assert_eq!(length(&document, "/data/nodes/removed"), 0);
    // The ownership edge is another edge: its id holds the owner.
    assert_eq!(
        strings(&document, "/data/edges/added"),
        [format!("{HUB} ownership group:default/team-extra")]
    );
    assert_eq!(
        strings(&document, "/data/edges/removed"),
        [format!("{HUB} ownership group:default/team-star")]
    );

    for format in ["table", "md"] {
        let run = diff(&dir.data_dir(), &a, &b, &["--format", format]);
        let output = run.report();
        assert!(output.contains("Changed (1)"), "{format}: {output}");
        let line = output
            .lines()
            .find(|line| line.contains(HUB) && line.contains(": owner"))
            .unwrap_or_else(|| panic!("{format}: the hub is listed as changed in {output}"));
        assert!(!line.contains("ownership"), "{format}: {line}");
    }
}

/// A definition record that differs is listed as changed with its fields, and a finding
/// that only B holds as added: two snapshots with different ids never give an empty diff.
#[test]
fn definitions_and_findings_are_compared() {
    const API: &str = "api:default/orders-openapi";
    let dir = TempDir::new();
    let a = dir.ingest("a", &fixture_entities("api-definitions"));

    let mut entities = fixture_entities("api-definitions");
    let api = entity_mut(&mut entities, API);
    api["spec"]["definition"] = json!(
        "openapi: 3.1.0\ninfo: {title: orders, version: '2'}\npaths:\n  /orders:\n    get: {}\n"
    );
    // A relation to an entity that does not exist: a finding.
    api["spec"]["dependsOn"] = json!(["component:default/nowhere"]);
    add_relation(api, "dependsOn", "component:default/nowhere");
    let b = dir.ingest("b", &entities);
    assert_ne!(a, b);

    let document = json_of(&dir, &a, &b);
    let changed = at(&document, "/data/definitions/changed");
    assert_eq!(changed.as_array().map(Vec::len), Some(1), "{changed}");
    assert_eq!(at(changed, "/0/id"), &json!(API));
    let fields = strings(changed, "/0/fields");
    for field in ["sha256", "bytes", "operations"] {
        assert!(fields.iter().any(|found| found == field), "{fields:?}");
    }
    assert!(!fields.iter().any(|found| found == "status"), "{fields:?}");
    assert_eq!(length(&document, "/data/definitions/added"), 0);
    assert_eq!(length(&document, "/data/definitions/removed"), 0);
    assert_eq!(length(&document, "/data/nodes/added"), 0);

    let added = at(&document, "/data/findings/added");
    assert_eq!(added.as_array().map(Vec::len), Some(1), "{added}");
    assert_eq!(at(added, "/0/subject"), &json!(API));
    assert!(
        at(added, "/0/detail")
            .as_str()
            .is_some_and(|detail| detail.contains("component:default/nowhere")),
        "{added}"
    );
    assert_eq!(length(&document, "/data/findings/removed"), 0);

    let markdown = diff(&dir.data_dir(), &a, &b, &["--format", "md"]);
    let output = markdown.report();
    assert!(output.contains("| API definition records | 0 | 0 | 1 |"));
    assert!(output.contains("| Findings | 1 | 0 | - |"));
    // No definition text reaches a diff: it is stored nowhere.
    assert!(!output.contains("openapi: 3.1.0"));
}

/// Catalog text in a diff stays text: the ids of `relation-edge-cases`, whose entities
/// carry markup, against another fixture.
#[test]
fn catalog_text_is_not_markup() {
    let dir = TempDir::new();
    let a = dir.ingest("a", &fixture_entities("linear-chain"));
    let b = dir.ingest("b", &fixture_entities("relation-edge-cases"));
    let markdown = diff(
        &dir.data_dir(),
        &a,
        &b,
        &["--format", "md", "--list-limit", "0"],
    );
    let output = markdown.report();
    for line in output.lines().filter(|line| line.starts_with("- ")) {
        let outside_code: String = line.split('`').step_by(2).collect();
        assert!(
            !outside_code.contains('<') && !outside_code.contains("]("),
            "{line}"
        );
    }
    assert!(!output.contains("not shown"));
    let capped = diff(
        &dir.data_dir(),
        &a,
        &b,
        &["--format", "md", "--list-limit", "2"],
    );
    assert!(capped.report().contains("more not shown"));
}
