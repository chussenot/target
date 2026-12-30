//! `target dossier`, run as a user runs it: the scenarios of spec `target-dossier`, one test
//! per scenario, named after it, and the scenario "Analysis without network or token" of
//! spec `snapshot-management`.
//!
//! Every test ingests a fixture from its files into a data directory of its own, at a fixed
//! time, then starts the binary. The JSON format is the document the two others are rendered
//! from. The properties of a dossier on generated catalogs are held in
//! `crates/target-core/src/dossier/tests.rs`.
//!
//! # Golden files
//!
//! `fixtures/backstage/<name>/golden/<ref>.json` and `.md` hold the dossier of one named target of
//! each fixture, made with the default configuration from a snapshot ingested at
//! [`INGESTED_AT`]: [`GOLDEN`] lists them. The test `golden_files` compares bytes. It never
//! writes a golden file by itself. After a change of wording or of the document that is
//! meant, write them again with
//!
//! ```text
//! TARGET_UPDATE_GOLDEN=1 cargo test -p target-cli --test dossier golden_files
//! ```
//!
//! then read the diff: it is the change a reader of a dossier will see. A golden file holds
//! the tool version, so a version bump rewrites all of them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use target_cli::catalog::FetchOptions;
use target_cli::ingest::{IngestRequest, Source, ingest};
use target_cli::store::{DEFAULT_RETENTION, FixedClock, Selector, SnapshotStore};
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::dossier::{self, DossierOptions};
use target_core::dto::dossier::{Dossier, SECTIONS};
use target_core::model::Snapshot;

mod common;

use common::fixture_entities;

const FORMATS: [&str; 3] = ["table", "json", "md"];

/// When every snapshot of these tests was ingested: a dossier holds the time of its
/// snapshot, and the golden files hold this one.
const INGESTED_AT: &str = "2026-01-01T00:00:00.000Z";

/// The variable that makes `golden_files` write the golden files instead of comparing.
const UPDATE_GOLDEN: &str = "TARGET_UPDATE_GOLDEN";

/// Every fixture, in the order of their names.
const FIXTURES: [&str; 12] = [
    "api-definitions",
    "bridge",
    "cycle",
    "diamond",
    "disconnected",
    "library-pass-through",
    "linear-chain",
    "multi-path",
    "relation-edge-cases",
    "self-consumption",
    "shared-database",
    "star",
];

/// The targets that have golden dossiers: for each shape fixture the node its shape is
/// named after, and one target of each of the two other fixtures.
const GOLDEN: [(&str, &str); 12] = [
    ("api-definitions", "api:default/orders-openapi"),
    ("bridge", "component:default/r1"),
    ("cycle", "component:default/x"),
    ("diamond", "component:default/d"),
    ("disconnected", "component:default/solo"),
    ("library-pass-through", "resource:default/db"),
    ("linear-chain", "component:default/c"),
    ("multi-path", "component:default/t"),
    ("relation-edge-cases", "component:default/ui-kit"),
    ("self-consumption", "component:default/svc"),
    ("shared-database", "resource:default/db"),
    ("star", "resource:default/h"),
];

const UPPER_BOUND: &str = "upper bound over declared dependencies";

/// The four unknowns every dossier states, in order.
const FIXED_UNKNOWNS: [&str; 4] = [
    "runtime-redundancy",
    "dependency-criticality",
    "operation-usage",
    "undeclared-dependencies",
];

/// The headings of the ten sections in the Markdown and table formats, in order.
const HEADINGS: [&str; 10] = [
    "Target",
    "Snapshot",
    "Analysis configuration",
    "Why",
    "Impact, upper bound over declared dependencies",
    "Exposure",
    "Surfaces to probe",
    "Investigation questions",
    "Unknowns",
    "Confidence",
];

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
            "target-dossier-test-{}-{serial}",
            std::process::id()
        ));
        // Left by an earlier run of the same pid, if at all.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the temporary directory is created");
        Self(path)
    }

    fn data_dir(&self) -> PathBuf {
        self.0.join("data")
    }

    /// Ingests an entity file at [`INGESTED_AT`] and gives the snapshot id.
    fn ingest_file(&self, path: &Path) -> String {
        let request = IngestRequest {
            source: Source::File(path.to_path_buf()),
            data_dir: self.data_dir(),
            retention: DEFAULT_RETENTION,
            fetch: FetchOptions::default(),
        };
        let clock = FixedClock(INGESTED_AT.parse().expect("a time in the store's format"));
        ingest(&request, None, &clock)
            .expect("the fixture is ingested")
            .id
            .to_string()
    }

    /// Ingests entities written here, one JSON document each, which is YAML.
    fn ingest_entities(&self, entities: &[Value]) -> String {
        let mut text = String::new();
        for entity in entities {
            text.push_str("---\n");
            text.push_str(&entity.to_string());
            text.push('\n');
        }
        let path = self.0.join("entities.yaml");
        fs::write(&path, text).expect("the file is written");
        self.ingest_file(&path)
    }

    /// The snapshot `latest` names, read as the binary reads it.
    fn snapshot(&self) -> Snapshot {
        SnapshotStore::open(self.data_dir())
            .select(&Selector::parse("latest"))
            .expect("the snapshot is read")
            .snapshot
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage")
        .join(name)
}

/// A data directory that holds one snapshot: the fixture `name`.
fn store_of(name: &str) -> TempDir {
    let dir = TempDir::new();
    dir.ingest_file(&fixture_dir(name).join("entities.yaml"));
    dir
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

    /// The output, after checking that the command succeeded and said nothing else.
    fn report(&self) -> &str {
        assert_eq!(self.code, Some(0), "stderr: {}", self.stderr);
        assert_eq!(self.stderr, "");
        &self.stdout
    }

    /// The one line of a refusal, after checking that nothing was printed.
    fn refusal(&self) -> &str {
        assert_eq!(self.code, Some(1), "stdout: {}", self.stdout);
        assert_eq!(self.stdout, "", "no partial document");
        assert_eq!(self.stderr.lines().count(), 1, "{}", self.stderr);
        &self.stderr
    }
}

/// The binary, with none of the variables it reads set.
fn target() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_target"));
    command
        .env_remove("TARGET_CATALOG_TOKEN")
        .env_remove("TARGET_CATALOG_URL")
        .env_remove("TARGET_APP_BASE_URL")
        .env_remove("TARGET_DATA_DIR");
    command
}

/// `target dossier <entity_ref> --data-dir <dir> <arguments>`.
fn run(dir: &TempDir, entity_ref: &str, arguments: &[&str]) -> Run {
    let output = target()
        .arg("dossier")
        .arg(entity_ref)
        .arg("--data-dir")
        .arg(dir.data_dir())
        .args(arguments)
        .output()
        .expect("the binary runs");
    Run::of(output)
}

/// The JSON dossier of `entity_ref`.
fn document(dir: &TempDir, entity_ref: &str, arguments: &[&str]) -> Value {
    let mut all = vec!["--format", "json"];
    all.extend_from_slice(arguments);
    serde_json::from_str(run(dir, entity_ref, &all).report()).expect("the output is JSON")
}

/// The JSON dossier of `entity_ref` in the fixture `name`.
fn dossier_of(name: &str, entity_ref: &str) -> Value {
    document(&store_of(name), entity_ref, &[])
}

/// The Markdown dossier of `entity_ref` in the fixture `name`.
fn markdown_of(name: &str, entity_ref: &str) -> String {
    run(&store_of(name), entity_ref, &["--format", "md"])
        .report()
        .to_owned()
}

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

fn components(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| component(name)).collect()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"))
        .iter()
        .map(|item| item.as_str().expect("a string").to_owned())
        .collect()
}

/// The ids of a `{count, ids}`, after checking the count.
fn ids(counted: &Value) -> Vec<String> {
    let ids = strings(&counted["ids"]);
    assert_eq!(counted["count"], json!(ids.len()), "{counted}");
    ids
}

/// The refs of a `{count, entities}`, after checking the count.
fn refs(counted: &Value) -> Vec<String> {
    let entities = counted["entities"].as_array().expect("entities");
    assert_eq!(counted["count"], json!(entities.len()), "{counted}");
    entities
        .iter()
        .map(|entity| entity["ref"].as_str().expect("a ref").to_owned())
        .collect()
}

fn list(value: &Value) -> &[Value] {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"))
}

/// The entry of the why section for one label.
fn why<'a>(dossier: &'a Value, label: &str) -> &'a Value {
    list(&dossier["why"])
        .iter()
        .find(|why| why["label"]["id"] == label)
        .unwrap_or_else(|| panic!("no {label} in {}", dossier["why"]))
}

fn label_ids(dossier: &Value) -> Vec<String> {
    list(&dossier["why"])
        .iter()
        .map(|why| why["label"]["id"].as_str().expect("an id").to_owned())
        .collect()
}

fn question_texts(dossier: &Value) -> Vec<String> {
    list(&dossier["questions"])
        .iter()
        .map(|question| question["text"].as_str().expect("a text").to_owned())
        .collect()
}

fn unknown<'a>(dossier: &'a Value, id: &str) -> Vec<&'a Value> {
    list(&dossier["unknowns"])
        .iter()
        .filter(|unknown| unknown["id"] == id)
        .collect()
}

/// The names of the top-level keys of a pretty-printed JSON document, in the order of the
/// text: a parsed document would give them sorted.
fn top_level_keys(json: &str) -> Vec<String> {
    json.lines()
        .filter(|line| line.starts_with("  \""))
        .filter_map(|line| line.trim_start().strip_prefix('"'))
        .filter_map(|line| line.split_once('"'))
        .map(|(key, _)| key.to_owned())
        .collect()
}

/// The level-two headings of a Markdown dossier, in order.
fn markdown_sections(markdown: &str) -> Vec<&str> {
    markdown
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .collect()
}

/// One section of a Markdown dossier: from its heading to the next of the same level.
fn markdown_section<'a>(markdown: &'a str, heading: &str) -> &'a str {
    let start = markdown
        .find(&format!("\n## {heading}\n"))
        .unwrap_or_else(|| panic!("no section {heading}"));
    let rest = &markdown[start + 1..];
    rest[3..].find("\n## ").map_or(rest, |end| &rest[..end + 3])
}

/// A line of Markdown without its code spans: what is left is the tool's own wording.
fn outside_code(line: &str) -> String {
    line.split('`').step_by(2).collect()
}

/// Every unmasked Component, API and Resource of a fixture, by ref, with its analysis.
fn targets_of(snapshot: &Snapshot) -> (Analysis, Vec<String>) {
    let analysis =
        Analysis::compute(&snapshot.content, &AnalysisConfig::default()).expect("a projection");
    let projection = analysis.projection();
    let targets = projection
        .node_indices()
        .filter(|&ix| !projection.is_masked(ix))
        .map(|ix| projection.node(ix).id.clone())
        .collect();
    (analysis, targets)
}

/// Every id a snapshot can be cited by: its nodes, its edges, and the owners, systems and
/// domains its nodes declare, which may name an entity the catalog does not hold.
fn known_ids(snapshot: &Snapshot) -> BTreeSet<String> {
    let content = &snapshot.content;
    let mut known: BTreeSet<String> = content.nodes.iter().map(|node| node.id.clone()).collect();
    known.extend(content.edges.iter().map(|edge| edge.id.clone()));
    for node in &content.nodes {
        known.extend(node.owner.clone());
        known.extend(node.system.clone());
        known.extend(node.domain.clone());
    }
    known
}

/// Walks a JSON dossier: every count equals the length of the list beside it, and every id
/// is one of `known`. Gives the number of counts it checked.
fn walk(value: &Value, known: &BTreeSet<String>, path: &str, counts: &mut usize) {
    let resolve = |id: &Value| {
        let id = id.as_str().unwrap_or_else(|| panic!("{path}: not an id"));
        assert!(known.contains(id), "{path}: `{id}` is not in the snapshot");
    };
    match value {
        Value::Object(fields) => {
            if let Some(count) = fields.get("count") {
                let beside = ["ids", "entities", "operations"]
                    .iter()
                    .find_map(|list| fields.get(*list))
                    .unwrap_or_else(|| panic!("{path}: a count with no list beside it"));
                assert_eq!(count, &json!(list(beside).len()), "{path}");
                *counts += 1;
            }
            // The bounded evidence of a label: a total and the first ids of it.
            if let (Some(total), Some(sample)) = (fields.get("total"), fields.get("sample")) {
                assert!(
                    list(sample).len() as u64 <= total.as_u64().expect("a total"),
                    "{path}"
                );
            }
            for (name, field) in fields {
                let path = format!("{path}.{name}");
                match (name.as_str(), field) {
                    // The wording in pieces repeats `ids`, and shows a system by its name.
                    ("parts", _) => {}
                    // A count by declared system, domain or owner: its keys are ids.
                    ("bySystem" | "byDomain" | "byOwner", Value::Object(by)) => {
                        by.keys().for_each(|id| resolve(&json!(id)));
                    }
                    (
                        "ref" | "api" | "resource" | "source" | "target" | "owner" | "system"
                        | "domain" | "declared",
                        Value::String(_),
                    ) => resolve(field),
                    ("ids" | "sample" | "edgeIds" | "platformEntities", Value::Array(items)) => {
                        items.iter().for_each(resolve);
                    }
                    _ => walk(field, known, &path, counts),
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                walk(item, known, &format!("{path}[{index}]"), counts);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The path of a golden file: `fixtures/backstage/<name>/golden/<ref with dashes>.<extension>`.
fn golden_path(name: &str, entity_ref: &str, extension: &str) -> PathBuf {
    let file: String = entity_ref
        .chars()
        .map(|c| if c == ':' || c == '/' { '-' } else { c })
        .collect();
    fixture_dir(name)
        .join("golden")
        .join(format!("{file}.{extension}"))
}

/// Every golden file on disk, with its text.
fn golden_files_on_disk() -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    for name in FIXTURES {
        let Ok(entries) = fs::read_dir(fixture_dir(name).join("golden")) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("a directory entry").path();
            let text = fs::read_to_string(&path).expect("a golden file is UTF-8");
            files.push((path, text));
        }
    }
    files.sort();
    files
}

/// The wording rules on one rendered dossier, in any format.
fn assert_wording(text: &str, context: &str) {
    let lower = text.to_lowercase();
    for forbidden in ["redundant", "alternative", "fallback", "fall back"] {
        assert!(!lower.contains(forbidden), "{context}: holds `{forbidden}`");
    }
    // "redundancy" only in the unknown on runtime redundancy: its id and its sentence.
    for line in lower.lines().filter(|line| line.contains("redundancy")) {
        assert!(
            line.contains("runtime-redundancy")
                || line.contains("runtime redundancy of the target"),
            "{context}: {line}"
        );
    }
    // Never a bare "SPOF".
    for (position, _) in text.match_indices("SPOF") {
        assert!(
            text[..position].ends_with("Potential "),
            "{context}: a bare SPOF at byte {position}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// One dossier document per target
// ---------------------------------------------------------------------------------------

#[test]
fn all_sections_on_a_labelled_target() {
    let dir = store_of("shared-database");
    let output = run(&dir, "resource:default/db", &["--format", "json"]);
    assert_eq!(top_level_keys(output.report()), SECTIONS);
    let dossier: Value = serde_json::from_str(output.report()).expect("JSON");
    assert_eq!(dossier.as_object().expect("an object").len(), 10);
    assert!(!list(&dossier["why"]).is_empty());
}

#[test]
fn unlabelled_target_still_has_a_dossier() {
    let dir = store_of("disconnected");
    let output = run(&dir, "component:default/solo", &["--format", "json"]);
    assert_eq!(top_level_keys(output.report()), SECTIONS);
    let dossier: Value = serde_json::from_str(output.report()).expect("JSON");

    assert_eq!(dossier["why"], json!([]));
    assert_eq!(dossier["questions"], json!([]));
    // Present and empty: every list of the three sections holds nothing.
    let impact = &dossier["impact"];
    for counted in ["direct", "viaExcludedType", "systems", "domains", "owners"] {
        assert_eq!(ids(&impact[counted]), Vec::<String>::new(), "{counted}");
    }
    assert_eq!(refs(&impact["transitive"]), Vec::<String>::new());
    assert_eq!(impact["byKind"], json!({}));
    assert_eq!(impact["throughMultiProviderApi"], json!([]));
    let exposure = &dossier["exposure"];
    for counted in ["direct", "viaExcludedType", "sharedResources"] {
        assert_eq!(ids(&exposure[counted]), Vec::<String>::new(), "{counted}");
    }
    assert_eq!(refs(&exposure["transitive"]), Vec::<String>::new());
    assert_eq!(
        dossier["surfaces"],
        json!({"apis": [], "resources": [], "edges": {"total": 0, "limit": 10, "listed": []}})
    );
    // The two sections that are never empty.
    assert!(list(&dossier["unknowns"]).len() >= 4);
    assert_eq!(dossier["confidence"]["level"], "medium");
}

// ---------------------------------------------------------------------------------------
// Target and snapshot identification
// ---------------------------------------------------------------------------------------

#[test]
fn identification_of_the_shared_database() {
    // Ingested by the binary: the id is the one it prints.
    let dir = TempDir::new();
    let ingested = Run::of(
        target()
            .arg("ingest")
            .arg("--from-file")
            .arg(fixture_dir("shared-database").join("entities.yaml"))
            .arg("--data-dir")
            .arg(dir.data_dir())
            .output()
            .expect("the binary runs"),
    );
    let printed = ingested
        .report()
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("snapshot "))
        .expect("the first line names the snapshot")
        .to_owned();

    let base = ["--app-base-url", "https://backstage.example.com"];
    let dossier = document(&dir, "resource:default/db", &base);
    let target_section = &dossier["target"];
    assert_eq!(target_section["ref"], "resource:default/db");
    assert_eq!(target_section["kind"], "resource");
    assert_eq!(target_section["type"], "database");
    assert_eq!(target_section["owner"], "group:default/team-data");
    assert_eq!(target_section["system"], "system:default/data");
    assert_eq!(target_section["domain"], "domain:default/retail");
    // The fixture declares no lifecycle on `db`: stated, not left out.
    assert_eq!(target_section["lifecycle"], Value::Null);
    assert_eq!(target_section["notDeclared"], json!(["lifecycle"]));
    assert_eq!(
        target_section["entityPage"]["url"],
        "https://backstage.example.com/catalog/default/resource/db"
    );

    let snapshot = &dossier["snapshot"];
    assert_eq!(snapshot["id"], json!(printed));
    assert_eq!(snapshot["toolVersion"], env!("CARGO_PKG_VERSION"));
    assert!(snapshot["firstIngestedAt"].is_string());

    let analysis = &dossier["analysis"];
    assert_eq!(analysis["toolVersion"], env!("CARGO_PKG_VERSION"));
    assert_eq!(analysis["excludedTypes"], json!(["library"]));
    assert_eq!(analysis["excludedCounts"], json!({"library": 1}));
    assert_eq!(
        analysis["thresholds"],
        json!({
            "topPercent": 5, "fanInFloor": 5, "fanOutFloor": 5, "transitFloor": 5,
            "potentialSpofFloor": 5, "separatedFloor": 5
        })
    );
    assert_eq!(analysis["edgeLimit"], 10);
    assert_eq!(analysis["neighborShareThreshold"], 0.5);

    let markdown = run(
        &dir,
        "resource:default/db",
        &[&base[..], &["--format", "md"]].concat(),
    );
    let section = markdown_section(markdown.report(), "Target");
    for line in [
        "- **Entity:** `resource:default/db`",
        "- **Kind:** Resource",
        "- **Declared type:** `database`",
        "- **Declared owner:** `group:default/team-data`",
        "- **Declared system:** `system:default/data`",
        "- **Domain declared by the system:** `domain:default/retail`",
        "- **Declared lifecycle:** not declared",
        "- **Entity page:** `https://backstage.example.com/catalog/default/resource/db`",
    ] {
        assert!(section.contains(line), "{line}\n{section}");
    }

    // The variable does what the flag does, and the flag wins.
    let from_environment = Run::of(
        target()
            .env("TARGET_APP_BASE_URL", "https://backstage.example.com/")
            .args(["dossier", "resource:default/db", "--format", "json"])
            .arg("--data-dir")
            .arg(dir.data_dir())
            .output()
            .expect("the binary runs"),
    );
    let read: Value = serde_json::from_str(from_environment.report()).expect("JSON");
    assert_eq!(read, dossier);
}

#[test]
fn no_base_url_configured() {
    let dir = store_of("star");
    let dossier = document(&dir, "resource:default/h", &[]);
    let page = &dossier["target"]["entityPage"];
    assert_eq!(page["url"], Value::Null);
    assert_eq!(
        page["note"],
        "No app base URL is configured: no link to the entity page."
    );
    let markdown = run(&dir, "resource:default/h", &["--format", "md"]);
    let section = markdown_section(markdown.report(), "Target");
    assert!(
        section.contains(
            "- **Entity page:** No app base URL is configured: no link to the entity page."
        ),
        "{section}"
    );
    assert!(!section.contains("/catalog/"), "{section}");
}

#[test]
fn entity_without_owner() {
    let dir = store_of("star");
    let dossier = document(&dir, "component:default/extra-p1", &[]);
    let target_section = &dossier["target"];
    assert_eq!(target_section["owner"], Value::Null);
    assert_eq!(target_section["system"], Value::Null);
    let not_declared = strings(&target_section["notDeclared"]);
    assert!(
        not_declared.contains(&"owner".to_owned()),
        "{not_declared:?}"
    );
    assert!(
        not_declared.contains(&"system".to_owned()),
        "{not_declared:?}"
    );
    // Its neighbours declare both: none is taken from them.
    let neighbours = refs(&dossier["exposure"]["transitive"]);
    assert!(!neighbours.is_empty() || !refs(&dossier["impact"]["transitive"]).is_empty());
    assert_eq!(dossier["confidence"]["ownerDeclared"]["passed"], false);
    assert_eq!(dossier["confidence"]["systemDeclared"]["passed"], false);

    let markdown = run(&dir, "component:default/extra-p1", &["--format", "md"]);
    let section = markdown_section(markdown.report(), "Target");
    assert!(
        section.contains("- **Declared owner:** not declared"),
        "{section}"
    );
    assert!(
        section.contains("- **Declared system:** not declared"),
        "{section}"
    );
}

// ---------------------------------------------------------------------------------------
// Why section
// ---------------------------------------------------------------------------------------

#[test]
fn why_shared_database() {
    let dossier = dossier_of("shared-database", "resource:default/db");
    assert_eq!(label_ids(&dossier), ["potential-spof", "shared-resource"]);

    let shared = why(&dossier, "shared-resource");
    assert_eq!(
        ids(&shared["supporting"]["nodes"]),
        components(&["o1", "o2", "p1", "s1"])
    );
    assert_eq!(ids(&shared["supporting"]["systems"]).len(), 3);
    assert_eq!(ids(&shared["supporting"]["owners"]).len(), 3);
    let evidence = &shared["label"]["evidence"];
    assert_eq!(evidence["systems"]["total"], 3);
    assert_eq!(evidence["owners"]["total"], 3);
    assert!(shared["label"]["rule"].is_string());
    assert_eq!(shared["label"]["displayText"], "Shared resource");

    let spof = why(&dossier, "potential-spof");
    assert_eq!(spof["label"]["displayText"], "Potential SPOF");
    assert_eq!(spof["label"]["evidence"]["value"], 5);
    assert_eq!(spof["label"]["evidence"]["floor"], 5);
    assert_eq!(spof["label"]["evidence"]["qualifier"], UPPER_BOUND);
    assert_eq!(
        ids(&spof["supporting"]["nodes"]),
        components(&["o1", "o2", "p1", "s1", "w"])
    );

    // Fan-in 4 is under the floor of 5: no `fan-in-hub`, and no score of any kind.
    assert!(!label_ids(&dossier).contains(&"fan-in-hub".to_owned()));
    let text = dossier["why"].to_string().to_lowercase();
    assert!(!text.contains("score"), "{text}");
}

#[test]
fn why_cycle_member() {
    let dossier = dossier_of("cycle", "component:default/x");
    let cycle = why(&dossier, "cycle-member");
    assert_eq!(
        ids(&cycle["supporting"]["nodes"]),
        components(&["x", "y", "z"])
    );
    assert_eq!(cycle["label"]["evidence"]["size"], 3);
    let markdown = markdown_of("cycle", "component:default/x");
    assert!(
        markdown.contains(
            "- **Members:** 3: `component:default/x`, `component:default/y`, \
             `component:default/z`"
        ),
        "{markdown}"
    );
}

// ---------------------------------------------------------------------------------------
// Impact section
// ---------------------------------------------------------------------------------------

#[test]
fn impact_shared_database() {
    let dossier = dossier_of("shared-database", "resource:default/db");
    let impact = &dossier["impact"];
    assert_eq!(
        ids(&impact["direct"]),
        components(&["o1", "o2", "p1", "s1"])
    );
    assert_eq!(
        refs(&impact["transitive"]),
        components(&["o1", "o2", "p1", "s1", "w"])
    );
    assert_eq!(
        ids(&impact["systems"]),
        [
            "system:default/orders",
            "system:default/payments",
            "system:default/shipping",
            "system:default/storefront"
        ]
    );
    assert_eq!(ids(&impact["domains"]), ["domain:default/retail"]);
    assert_eq!(ids(&impact["owners"]).len(), 4);
    assert_eq!(impact["byKind"], json!({"component": 5}));
    assert_eq!(impact["qualifier"], UPPER_BOUND);

    let markdown = markdown_of("shared-database", "resource:default/db");
    assert!(markdown.contains(&format!("\n## Impact, {UPPER_BOUND}\n")));
    let section = markdown_section(&markdown, &format!("Impact, {UPPER_BOUND}"));
    assert!(
        section.contains(&format!(
            "| Impact | Count ({UPPER_BOUND}) | Declared entities |"
        )),
        "{section}"
    );
    assert!(
        section.contains(
            "| Transitive dependents (blast radius) | 5 | `component:default/o1`, \
             `component:default/o2`, `component:default/p1`, `component:default/s1`, \
             `component:default/w` |"
        ),
        "{section}"
    );
}

#[test]
fn impact_through_a_library() {
    let dossier = dossier_of("library-pass-through", "resource:default/db");
    let impact = &dossier["impact"];
    assert_eq!(ids(&impact["direct"]), Vec::<String>::new());
    let through = ["api:default/mixed-api", "component:default/svc"];
    assert_eq!(ids(&impact["viaExcludedType"]), through);
    assert_eq!(refs(&impact["transitive"]), through);
    // The library is crossed, named, and in no count.
    assert_eq!(
        ids(&impact["throughExcludedType"]),
        ["component:default/lib"]
    );
    assert_eq!(
        impact["throughMultiProviderApi"],
        json!([{
            "api": "api:default/mixed-api",
            "providers": {"count": 2, "ids": ["component:default/lib", "component:default/svc"]}
        }])
    );

    let markdown = markdown_of("library-pass-through", "resource:default/db");
    let section = markdown_section(&markdown, &format!("Impact, {UPPER_BOUND}"));
    assert!(
        section.contains("Excluded types crossed") && section.contains("`component:default/lib`."),
        "{section}"
    );
    assert!(
        section
            .contains("The result passes through the multi-provider API `api:default/mixed-api`"),
        "{section}"
    );
}

#[test]
fn multi_provider_api_in_the_blast_radius() {
    let dossier = dossier_of("self-consumption", "component:default/p2");
    let impact = &dossier["impact"];
    assert_eq!(
        refs(&impact["transitive"]),
        ["api:default/pair-api", "component:default/p1"]
    );
    assert_eq!(
        impact["throughMultiProviderApi"][0]["api"],
        "api:default/pair-api"
    );
    assert_eq!(
        ids(&impact["throughMultiProviderApi"][0]["providers"]),
        components(&["p1", "p2"])
    );
    let markdown = markdown_of("self-consumption", "component:default/p2");
    let section = markdown_section(&markdown, &format!("Impact, {UPPER_BOUND}"));
    assert!(
        section.contains(
            "The result passes through the multi-provider API `api:default/pair-api`, whose \
             declared providers are `component:default/p1`, `component:default/p2`."
        ),
        "{section}"
    );
    assert!(
        section.contains("the meaning of this part of the result is ambiguous"),
        "{section}"
    );
}

// ---------------------------------------------------------------------------------------
// Exposure section
// ---------------------------------------------------------------------------------------

#[test]
fn consumer_of_the_shared_database() {
    let dossier = dossier_of("shared-database", "component:default/w");
    let exposure = &dossier["exposure"];
    assert_eq!(
        ids(&exposure["direct"]),
        components(&["o1", "o2", "p1", "s1"])
    );
    let mut transitive = components(&["o1", "o2", "p1", "s1"]);
    transitive.push("resource:default/db".to_owned());
    assert_eq!(refs(&exposure["transitive"]), transitive);
    assert_eq!(ids(&exposure["sharedResources"]), ["resource:default/db"]);

    let markdown = markdown_of("shared-database", "component:default/w");
    let section = markdown_section(&markdown, "Exposure");
    assert!(
        section.contains("| Shared resources among them | 1 | `resource:default/db` |"),
        "{section}"
    );
}

#[test]
fn end_of_a_chain() {
    let dossier = dossier_of("linear-chain", "component:default/d");
    let exposure = &dossier["exposure"];
    assert_eq!(ids(&exposure["direct"]), Vec::<String>::new());
    assert_eq!(refs(&exposure["transitive"]), Vec::<String>::new());
    // The other way, the whole chain requires it.
    assert_eq!(
        refs(&dossier["impact"]["transitive"]),
        components(&["a", "b", "c"])
    );
}

// ---------------------------------------------------------------------------------------
// Provided API surfaces
// ---------------------------------------------------------------------------------------

#[test]
fn provider_with_outside_consumers() {
    let dossier = dossier_of("self-consumption", "component:default/svc");
    let apis = list(&dossier["surfaces"]["apis"]);
    assert_eq!(apis.len(), 1);
    let api = &apis[0];
    assert_eq!(api["api"], "api:default/own-api");
    assert_eq!(api["isTarget"], false);
    assert_eq!(api["type"], "openapi");
    assert_eq!(refs(&api["consumers"]), components(&["c1", "c2"]));
    assert_eq!(ids(&api["providers"]), components(&["svc"]));
    assert_eq!(api["definition"]["status"], "parsed");
    assert!(api["definition"]["reason"].is_string());
    let operations = list(&api["operations"]["operations"]);
    assert_eq!(api["operations"]["count"], json!(operations.len()));
    assert!(!operations.is_empty());
    // The sole provider also declares that it consumes its API: it is not a consumer.
    assert!(!refs(&api["consumers"]).contains(&component("svc")));
}

/// What `fixtures/backstage/api-definitions` holds: each API, the status of its definition and the
/// two fields of an operation of its format.
const DEFINITIONS: [(&str, &str, [&str; 2]); 15] = [
    ("orders-openapi", "parsed", ["method", "path"]),
    ("billing-swagger", "parsed", ["method", "path"]),
    ("events-asyncapi2", "parsed", ["action", "channel"]),
    ("events-asyncapi3", "parsed", ["action", "channel"]),
    ("inventory-grpc", "parsed", ["service", "method"]),
    ("catalog-graphql", "parsed", ["root", "field"]),
    ("partial-ref", "partial", ["method", "path"]),
    ("no-operations", "no-operations", ["method", "path"]),
    (
        "unresolved-text",
        "unresolved-placeholder",
        ["method", "path"],
    ),
    (
        "unsupported-editions",
        "unsupported-format",
        ["service", "method"],
    ),
    ("invalid-duplicate-key", "invalid", ["method", "path"]),
    ("limit-alias-bomb", "limit-exceeded", ["method", "path"]),
    ("missing-empty", "missing", ["method", "path"]),
    ("merge-keys", "parsed", ["method", "path"]),
    ("limit-deep-nesting", "limit-exceeded", ["method", "path"]),
];

/// The fixture declares no provider: the surfaces are read on the APIs themselves, which is
/// where a provider's dossier takes them from.
#[test]
fn one_definition_per_format_and_status() {
    let dir = store_of("api-definitions");
    let snapshot = dir.snapshot();
    for (name, status, fields) in DEFINITIONS {
        let api_ref = format!("api:default/{name}");
        let dossier = document(&dir, &api_ref, &[]);
        let apis = list(&dossier["surfaces"]["apis"]);
        assert_eq!(apis.len(), 1, "{name}");
        let api = &apis[0];
        assert_eq!(api["api"], json!(api_ref));
        assert_eq!(api["isTarget"], true);
        assert_eq!(api["definition"]["status"], status, "{name}");

        // The operations are those of the snapshot, in its order.
        let stored = &snapshot.content.definitions[&api_ref];
        assert_eq!(
            api["operations"]["operations"],
            serde_json::to_value(&stored.operations).expect("serializable"),
            "{name}"
        );
        assert_eq!(api["definition"]["reason"], json!(stored.reason), "{name}");
        let operations = list(&api["operations"]["operations"]);
        for operation in operations {
            let keys: Vec<&str> = operation
                .as_object()
                .expect("an operation")
                .keys()
                .map(String::as_str)
                .collect();
            let mut expected = fields.to_vec();
            expected.sort_unstable();
            assert_eq!(keys, expected, "{name}");
        }
        match status {
            "parsed" => assert!(!operations.is_empty(), "{name}"),
            "partial" => {}
            _ => {
                // Missing, too large, unparseable: the status, its reason and no operation.
                assert!(operations.is_empty(), "{name}");
                if status != "no-operations" {
                    let reason = api["definition"]["reason"].as_str().expect("a reason");
                    assert!(!reason.is_empty(), "{name}");
                }
            }
        }

        let markdown = run(&dir, &api_ref, &["--format", "md"]);
        let section = markdown_section(markdown.report(), "Surfaces to probe");
        assert!(
            section.contains(&format!("parse status {status}")),
            "{name}: {section}"
        );
        if !operations.is_empty() {
            let header = match fields {
                ["method", "path"] => "| Method | Path |",
                ["action", "channel"] => "| Action | Channel |",
                ["service", "method"] => "| Service | Method |",
                _ => "| Root | Field |",
            };
            assert!(section.contains(header), "{name}: {section}");
        }
    }
    assert_eq!(
        DEFINITIONS.len(),
        snapshot.content.definitions.len(),
        "every definition of the fixture is checked"
    );
}

#[test]
fn operations_inherit_the_position_of_their_api() {
    let mut with_operations = 0;
    for (name, entity_ref) in [
        ("self-consumption", "component:default/svc"),
        ("self-consumption", "api:default/own-api"),
        ("api-definitions", "api:default/orders-openapi"),
        ("api-definitions", "api:default/catalog-graphql"),
        ("relation-edge-cases", "api:default/payments-api"),
    ] {
        let dir = store_of(name);
        let dossier = document(&dir, entity_ref, &[]);
        for api in list(&dossier["surfaces"]["apis"]) {
            // An operation is its two fields and nothing else: no rank, no score, no
            // metric, no consumer. The consumers are those of the API, once.
            for operation in list(&api["operations"]["operations"]) {
                with_operations += 1;
                let operation = operation.as_object().expect("an operation");
                assert_eq!(operation.len(), 2, "{entity_ref}: {operation:?}");
                assert!(operation.values().all(Value::is_string));
            }
            let keys: BTreeSet<&str> = api["operations"]
                .as_object()
                .expect("operations")
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(keys, BTreeSet::from(["count", "operations"]));
            assert!(api["consumers"]["entities"].is_array());
        }
        let markdown = run(&dir, entity_ref, &["--format", "md"]);
        if !list(&dossier["surfaces"]["apis"]).is_empty() {
            assert!(
                markdown.report().contains(
                    "Operations are listed in the order of the snapshot and are not ranked. \
                     Each has the position of its API: the consumers above are those of the \
                     API, and the catalog does not say which operation a consumer uses."
                ),
                "{entity_ref}"
            );
        }
    }
    assert!(
        with_operations >= 8,
        "{with_operations} operations were read"
    );
}

// ---------------------------------------------------------------------------------------
// Resource surfaces
// ---------------------------------------------------------------------------------------

#[test]
fn resource_seen_from_one_of_its_users() {
    let dossier = dossier_of("shared-database", "component:default/o1");
    let resources = list(&dossier["surfaces"]["resources"]);
    assert_eq!(resources.len(), 1);
    let db = &resources[0];
    assert_eq!(db["resource"], "resource:default/db");
    assert_eq!(db["isTarget"], false);
    assert_eq!(db["type"], "database");
    assert_eq!(db["shared"], true);
    assert_eq!(refs(&db["requiredBy"]), components(&["o2", "p1", "s1"]));
    let p1 = &db["requiredBy"]["entities"][1];
    assert_eq!(p1["system"], "system:default/payments");
    assert_eq!(p1["owner"], "group:default/team-payments");
}

#[test]
fn resource_as_the_target() {
    let dossier = dossier_of("shared-database", "resource:default/db");
    let resources = list(&dossier["surfaces"]["resources"]);
    assert_eq!(resources.len(), 1);
    let db = &resources[0];
    assert_eq!(db["resource"], "resource:default/db");
    assert_eq!(db["isTarget"], true);
    assert_eq!(db["type"], "database");
    assert_eq!(
        refs(&db["requiredBy"]),
        components(&["o1", "o2", "p1", "s1"])
    );
    assert_eq!(dossier["surfaces"]["apis"], json!([]));
}

// ---------------------------------------------------------------------------------------
// Dependency edge surfaces
// ---------------------------------------------------------------------------------------

/// `(source, target, before normalization)` of the listed edges, in order.
fn listed_edges(dossier: &Value) -> Vec<(String, String, f64)> {
    list(&dossier["surfaces"]["edges"]["listed"])
        .iter()
        .map(|edge| {
            (
                edge["source"].as_str().expect("a source").to_owned(),
                edge["target"].as_str().expect("a target").to_owned(),
                edge["betweenness"]["beforeNormalization"]
                    .as_f64()
                    .expect("a value"),
            )
        })
        .collect()
}

fn edge_labels(edge: &Value) -> Vec<&str> {
    list(&edge["labels"])
        .iter()
        .map(|label| label["id"].as_str().expect("an id"))
        .collect()
}

#[test]
fn bridge_end_on_the_target_side() {
    let dossier = dossier_of("bridge", "component:default/r1");
    let edges = &dossier["surfaces"]["edges"];
    assert_eq!(edges["total"], 3);
    assert_eq!(edges["limit"], 10);
    assert_eq!(
        listed_edges(&dossier),
        [
            (component("l1"), component("r1"), 36.0),
            (component("r1"), component("r2"), 28.0),
            (component("r1"), component("r6"), 7.0),
        ]
    );
    let listed = list(&edges["listed"]);
    assert_eq!(listed[0]["direction"], "incoming");
    assert_eq!(listed[1]["direction"], "outgoing");
    for (edge, id) in listed.iter().zip([
        "component:default/l1 technical component:default/r1",
        "component:default/r1 technical component:default/r2",
        "component:default/r1 technical component:default/r6",
    ]) {
        assert_eq!(edge["edgeIds"], json!([id]));
        assert_eq!(edge["classes"], json!(["technical"]));
    }
    let mut labels = edge_labels(&listed[0]);
    labels.sort_unstable();
    assert_eq!(labels, ["cluster-coupling", "transit-point"]);
    assert!(edge_labels(&listed[1]).is_empty());

    // Worded as a declared edge that carries dependency chains, never as impact.
    let markdown = markdown_of("bridge", "component:default/r1");
    let section = markdown_section(&markdown, "Surfaces to probe");
    assert!(
        section.contains("Each is a declared edge that carries dependency chains"),
        "{section}"
    );
    assert!(!section.to_lowercase().contains("impact"), "{section}");
    assert!(
        !section.to_lowercase().contains("blast radius"),
        "{section}"
    );
}

#[test]
fn bridge_end_on_the_source_side() {
    let dossier = dossier_of("bridge", "component:default/l1");
    assert_eq!(dossier["surfaces"]["edges"]["total"], 3);
    let listed = listed_edges(&dossier);
    assert_eq!(
        listed
            .iter()
            .map(|(source, target, _)| (source.clone(), target.clone()))
            .collect::<Vec<_>>(),
        [
            (component("l1"), component("r1")),
            (component("l2"), component("l1")),
            (component("l6"), component("l1")),
        ]
    );
    assert_eq!(listed[1].2, 28.0);
    assert_eq!(listed[2].2, 7.0);
    let first = &dossier["surfaces"]["edges"]["listed"][0];
    assert_eq!(first["direction"], "outgoing");
    let mut labels = edge_labels(first);
    labels.sort_unstable();
    assert_eq!(labels, ["cluster-coupling", "transit-point"]);
}

#[test]
fn equal_edges_in_id_order() {
    let dossier = dossier_of("shared-database", "resource:default/db");
    let listed = listed_edges(&dossier);
    assert_eq!(
        listed
            .iter()
            .map(|(source, _, _)| source.clone())
            .collect::<Vec<_>>(),
        components(&["o1", "o2", "p1", "s1"])
    );
    assert!(
        listed
            .iter()
            .all(|(_, target, _)| target == "resource:default/db")
    );
    assert!(listed.iter().all(|(_, _, value)| *value == listed[0].2));
    for edge in list(&dossier["surfaces"]["edges"]["listed"]) {
        assert_eq!(edge["classes"], json!(["infrastructure"]));
        assert_eq!(edge["direction"], "incoming");
    }
    assert_eq!(dossier["surfaces"]["edges"]["total"], 4);

    // The limit is configurable, and the total is stated all the same.
    let dir = store_of("shared-database");
    let cut = document(&dir, "resource:default/db", &["--edge-limit", "2"]);
    assert_eq!(cut["surfaces"]["edges"]["total"], 4);
    assert_eq!(cut["surfaces"]["edges"]["limit"], 2);
    assert_eq!(listed_edges(&cut), listed[..2]);
}

// ---------------------------------------------------------------------------------------
// Investigation question templates
// ---------------------------------------------------------------------------------------

#[test]
fn api_consumers_question() {
    let dossier = dossier_of("self-consumption", "component:default/svc");
    let expected = "If `api:default/own-api` is unavailable, do its 2 consumers fail, degrade or \
                    serve stale data? Start with consumers outside `alpha`: \
                    `component:default/c2`.";
    assert!(
        question_texts(&dossier).contains(&expected.to_owned()),
        "{:?}",
        question_texts(&dossier)
    );
    let question = list(&dossier["questions"])
        .iter()
        .find(|question| question["template"] == "api-consumers")
        .expect("the question");
    assert_eq!(
        question["ids"],
        json!([
            "api:default/own-api",
            "component:default/c1",
            "component:default/c2",
            "system:default/alpha"
        ])
    );
    // The same sentence in Markdown.
    let markdown = markdown_of("self-consumption", "component:default/svc");
    assert!(
        markdown.contains(&format!("\n- {expected}\n")),
        "{markdown}"
    );
}

#[test]
fn shared_resource_question() {
    let dossier = dossier_of("shared-database", "resource:default/db");
    let texts = question_texts(&dossier);
    assert_eq!(
        texts,
        [
            "`resource:default/db` is required by components of 3 teams across 3 systems. What \
             happens to each when it is slow rather than down?",
            "`resource:default/db` has 4 declared direct dependents: `component:default/o1`, \
             `component:default/o2`, `component:default/p1` and `component:default/s1`. Which \
             of them fail open, serve cached data or treat `resource:default/db` as optional?",
        ]
    );
    let questions = list(&dossier["questions"]);
    assert_eq!(questions[0]["template"], "shared-resource");
    assert_eq!(questions[1]["template"], "mitigation");
    let mut mitigation = components(&["o1", "o2", "p1", "s1"]);
    mitigation.push("resource:default/db".to_owned());
    assert_eq!(strings(&questions[1]["ids"]), mitigation);
    // The teams and the systems the first question counts are among its ids.
    let used = strings(&questions[0]["ids"]);
    assert_eq!(used.iter().filter(|id| id.starts_with("group:")).count(), 3);
    assert_eq!(
        used.iter().filter(|id| id.starts_with("system:")).count(),
        3
    );
}

#[test]
fn cycle_question() {
    let dossier = dossier_of("cycle", "component:default/x");
    let expected = "`component:default/x`, `component:default/y` and `component:default/z` \
                    require each other. Can any of them start alone?";
    assert!(
        question_texts(&dossier).contains(&expected.to_owned()),
        "{:?}",
        question_texts(&dossier)
    );
    let question = list(&dossier["questions"])
        .iter()
        .find(|question| question["template"] == "cycle")
        .expect("the question");
    assert_eq!(strings(&question["ids"]), components(&["x", "y", "z"]));
}

#[test]
fn no_evidence_no_question() {
    let dossier = dossier_of("linear-chain", "component:default/a");
    assert_eq!(dossier["questions"], json!([]));
    let markdown = markdown_of("linear-chain", "component:default/a");
    assert!(
        markdown_section(&markdown, "Investigation questions")
            .contains("No question: none of the templates has its evidence on this target."),
        "{markdown}"
    );

    // No question of any fixture names a tool or an experiment, and each is a question.
    for name in FIXTURES {
        let dir = store_of(name);
        let snapshot = dir.snapshot();
        let (analysis, targets) = targets_of(&snapshot);
        for entity_ref in targets {
            let made = dossier::dossier(
                &snapshot,
                &analysis,
                &entity_ref,
                &DossierOptions::default(),
            )
            .expect("a target");
            for question in &made.questions {
                assert!(question.text.ends_with('?') || question.text.ends_with('.'));
                assert!(question.text.contains('?'), "{}", question.text);
                let lower = question.text.to_lowercase();
                for word in [
                    "chaos",
                    "experiment",
                    "inject",
                    "litmus",
                    "gremlin",
                    "kubectl",
                    "tool",
                    "run ",
                    "kill",
                ] {
                    assert!(!lower.contains(word), "{name}: {}", question.text);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Unknowns section
// ---------------------------------------------------------------------------------------

#[test]
fn fixed_unknowns_on_every_dossier() {
    for name in FIXTURES {
        let dir = store_of(name);
        let snapshot = dir.snapshot();
        let (analysis, targets) = targets_of(&snapshot);
        assert!(!targets.is_empty(), "{name}");
        for entity_ref in targets {
            let made = dossier::dossier(
                &snapshot,
                &analysis,
                &entity_ref,
                &DossierOptions::default(),
            )
            .expect("a target");
            let first: Vec<&str> = made
                .unknowns
                .iter()
                .take(4)
                .map(|unknown| unknown.id.as_str())
                .collect();
            assert_eq!(first, FIXED_UNKNOWNS, "{name}: {entity_ref}");
            assert_eq!(
                made.unknowns[0].text,
                "Runtime redundancy of the target: the catalog cannot show whether it is \
                 replicated in production."
            );
        }
    }
    // And as the binary prints them.
    let dossier = dossier_of("star", "resource:default/h");
    let texts: Vec<String> = list(&dossier["unknowns"])
        .iter()
        .map(|unknown| unknown["text"].as_str().expect("a text").to_lowercase())
        .collect();
    assert!(texts[0].contains("replicated in production"));
    assert!(texts[1].contains("hard or soft"));
    assert!(texts[2].contains("which operations each consumer uses"));
    assert!(texts[3].contains("undeclared and implicit infrastructure dependencies"));
}

/// The fixture declares no provider: the unknown is read on the API itself, where the
/// dossier of a provider takes it from.
#[test]
fn unparseable_definition() {
    let dir = store_of("api-definitions");
    for (name, status, _) in DEFINITIONS {
        let api_ref = format!("api:default/{name}");
        let dossier = document(&dir, &api_ref, &[]);
        let unknowns = unknown(&dossier, "api-definition");
        if status == "parsed" || status == "no-operations" {
            assert!(unknowns.is_empty(), "{name}");
            assert_eq!(dossier["confidence"]["definitionsParsed"]["passed"], true);
            continue;
        }
        assert_eq!(unknowns.len(), 1, "{name}");
        assert_eq!(unknowns[0]["ids"], json!([api_ref]));
        assert_eq!(
            unknowns[0]["text"],
            json!(format!(
                "The definition of `{api_ref}` has the parse status {status}: its operations \
                 are missing from the snapshot, or incomplete."
            ))
        );
        assert_eq!(dossier["confidence"]["definitionsParsed"]["passed"], false);
        assert_eq!(
            ids(&dossier["confidence"]["definitionsParsed"]["notParsed"]),
            [api_ref]
        );
    }
}

#[test]
fn sparse_relations() {
    let dossier = dossier_of("disconnected", "component:default/solo");
    let unknowns = unknown(&dossier, "sparse-relations");
    assert_eq!(unknowns.len(), 1);
    assert_eq!(
        unknowns[0]["text"],
        "No dependency relation is declared around the target, so an empty impact may reflect \
         an incomplete descriptor."
    );
    // A target with a dependency edge does not carry it.
    let connected = dossier_of("disconnected", "component:default/a1");
    assert!(unknown(&connected, "sparse-relations").is_empty());
}

#[test]
fn multi_provider_api() {
    let dossier = dossier_of("self-consumption", "api:default/pair-api");
    let unknowns = unknown(&dossier, "multi-provider-api");
    assert_eq!(unknowns.len(), 1);
    assert_eq!(
        unknowns[0]["text"],
        "`api:default/pair-api` declares the providers `component:default/p1` and \
         `component:default/p2`. The catalog does not say whether either one suffices: each \
         declared provider is read as required, and the impact that passes through this API \
         is ambiguous."
    );
    assert_eq!(
        unknowns[0]["ids"],
        json!([
            "api:default/pair-api",
            "component:default/p1",
            "component:default/p2"
        ])
    );
    // In the blast radius of a provider, the same entry.
    let provider = dossier_of("self-consumption", "component:default/p2");
    assert_eq!(unknown(&provider, "multi-provider-api"), unknowns);
    // An API with one provider does not carry it.
    let single = dossier_of("self-consumption", "api:default/own-api");
    assert!(unknown(&single, "multi-provider-api").is_empty());
}

// ---------------------------------------------------------------------------------------
// Rule-based confidence
// ---------------------------------------------------------------------------------------

#[test]
fn complete_descriptor() {
    let dossier = dossier_of("shared-database", "resource:default/db");
    let confidence = &dossier["confidence"];
    assert_eq!(confidence["level"], "high");
    assert_eq!(confidence["failedChecks"], 0);
    assert_eq!(
        confidence["ownerDeclared"],
        json!({"passed": true, "declared": "group:default/team-data"})
    );
    assert_eq!(
        confidence["systemDeclared"],
        json!({"passed": true, "declared": "system:default/data"})
    );
    assert_eq!(confidence["definitionsParsed"]["passed"], true);
    assert_eq!(
        ids(&confidence["definitionsParsed"]["apis"]),
        Vec::<String>::new()
    );
    let neighbors = &confidence["neighborsDeclaring"];
    assert_eq!(neighbors["passed"], true);
    assert_eq!(neighbors["threshold"], 0.5);
    assert_eq!(
        ids(&neighbors["neighbors"]),
        components(&["o1", "o2", "p1", "s1"])
    );
    assert_eq!(
        ids(&neighbors["declaring"]),
        components(&["o1", "o2", "p1", "s1"])
    );

    let markdown = markdown_of("shared-database", "resource:default/db");
    let section = markdown_section(&markdown, "Confidence");
    for line in [
        "- **Catalog completeness:** high (0 of 4 checks failed)",
        "| Owner declared | passed | `group:default/team-data` |",
        "| System declared | passed | `system:default/data` |",
        "| Every definition of its own or provided APIs parsed | passed | no API definition to parse |",
        "| Direct neighbours that declare a dependency edge themselves | passed | 4 of 4 (at least a share of 0.5): ",
    ] {
        assert!(section.contains(line), "{line}\n{section}");
    }

    // The threshold is configurable: a share nobody reaches fails the check.
    let dir = store_of("bridge");
    let strict = document(&dir, "component:default/r1", &["--neighbor-share", "1"]);
    assert_eq!(strict["confidence"]["neighborsDeclaring"]["passed"], false);
    assert_eq!(strict["confidence"]["level"], "medium");
    assert_eq!(strict["analysis"]["neighborShareThreshold"], 1.0);
    let default = document(&dir, "component:default/r1", &[]);
    assert_eq!(default["confidence"]["neighborsDeclaring"]["passed"], true);
    assert_eq!(default["confidence"]["level"], "high");
    let refused = run(&dir, "component:default/r1", &["--neighbor-share", "1.5"]);
    assert_eq!(refused.code, Some(2));
}

#[test]
fn isolated_entity() {
    let dossier = dossier_of("disconnected", "component:default/solo");
    let confidence = &dossier["confidence"];
    assert_eq!(confidence["level"], "medium");
    assert_eq!(confidence["failedChecks"], 1);
    assert_eq!(confidence["ownerDeclared"]["passed"], true);
    assert_eq!(confidence["systemDeclared"]["passed"], true);
    assert_eq!(confidence["definitionsParsed"]["passed"], true);
    let neighbors = &confidence["neighborsDeclaring"];
    assert_eq!(neighbors["passed"], false);
    assert_eq!(ids(&neighbors["neighbors"]), Vec::<String>::new());
    assert_eq!(ids(&neighbors["declaring"]), Vec::<String>::new());

    let markdown = markdown_of("disconnected", "component:default/solo");
    let section = markdown_section(&markdown, "Confidence");
    assert!(
        section.contains(
            "| Direct neighbours that declare a dependency edge themselves | failed | 0 of 0 \
             (at least a share of 0.5) |"
        ),
        "{section}"
    );
    assert!(
        section.contains("medium (1 of 4 checks failed)"),
        "{section}"
    );
}

/// The scenario "Wording" of the requirement "Rule-based confidence".
#[test]
fn confidence_wording() {
    for (name, entity_ref) in GOLDEN {
        let dir = store_of(name);
        let dossier = document(&dir, entity_ref, &[]);
        let confidence = &dossier["confidence"];
        let meaning = confidence["meaning"].as_str().expect("a meaning");
        assert!(
            meaning.starts_with("Completeness of the catalog around the target"),
            "{meaning}"
        );
        // A level and four checks: no number is attached to the level but the count of
        // failed checks.
        let level = confidence["level"].as_str().expect("a level");
        assert!(["high", "medium", "low"].contains(&level));
        let text = confidence.to_string().to_lowercase();
        for word in ["percent", "probab", "likelihood", "%"] {
            assert!(!text.contains(word), "{name}: `{word}` in {text}");
        }

        let markdown = run(&dir, entity_ref, &["--format", "md"]);
        let section = markdown_section(markdown.report(), "Confidence");
        assert!(
            section.contains(&format!("- **Catalog completeness:** {level} (")),
            "{section}"
        );
        let lower = section.to_lowercase();
        for word in ["percent", "probab", "likelihood", "%"] {
            assert!(!lower.contains(word), "{name}: `{word}` in {section}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// A provided API is looked through
// ---------------------------------------------------------------------------------------

/// The mitigation question of a dossier, if it holds one.
fn mitigation(dossier: &Value) -> Option<&Value> {
    list(&dossier["questions"])
        .iter()
        .find(|question| question["template"] == "mitigation")
}

#[test]
fn provider_of_a_consumed_api() {
    let dossier = dossier_of("self-consumption", "component:default/svc");
    let confidence = &dossier["confidence"];
    let neighbors = &confidence["neighborsDeclaring"];
    assert_eq!(neighbors["passed"], true);
    assert_eq!(ids(&neighbors["neighbors"]), components(&["c1", "c2"]));
    assert_eq!(ids(&neighbors["declaring"]), components(&["c1", "c2"]));
    assert_eq!(confidence["level"], "high");
    assert_eq!(confidence["failedChecks"], 0);

    let question = mitigation(&dossier).expect("the mitigation question");
    let expected = "`component:default/svc` has 2 declared dependents, directly or as consumers \
                    of an API it provides: `component:default/c1` and `component:default/c2`. \
                    Which of them fail open, serve cached data or treat `component:default/svc` \
                    as optional?";
    assert_eq!(question["text"], expected);
    // The target, the dependents and the API they were read through, in id order.
    assert_eq!(
        strings(&question["ids"]),
        [
            "api:default/own-api",
            "component:default/c1",
            "component:default/c2",
            "component:default/svc"
        ]
    );

    // The impact is what D holds: the API requires its provider.
    assert_eq!(ids(&dossier["impact"]["direct"]), ["api:default/own-api"]);

    let markdown = markdown_of("self-consumption", "component:default/svc");
    assert!(
        markdown.contains(&format!("\n- {expected}\n")),
        "{markdown}"
    );
    let section = markdown_section(&markdown, "Confidence");
    assert!(
        section.contains("- **Catalog completeness:** high (0 of 4 checks failed)"),
        "{section}"
    );
    assert!(
        section.contains(
            "| Direct neighbours that declare a dependency edge themselves | passed | 2 of 2 \
             (at least a share of 0.5): `component:default/c1`, `component:default/c2` |"
        ),
        "{section}"
    );
}

#[test]
fn provider_that_alone_consumes_its_api() {
    let dir = store_of("self-consumption");

    // `p1` provides `pair-api` and is its only consumer: nothing stands for the API.
    let p1 = document(&dir, "component:default/p1", &[]);
    let neighbors = &p1["confidence"]["neighborsDeclaring"];
    assert_eq!(neighbors["passed"], false);
    assert_eq!(ids(&neighbors["neighbors"]), Vec::<String>::new());
    assert_eq!(ids(&neighbors["declaring"]), Vec::<String>::new());
    assert!(mitigation(&p1).is_none(), "{:?}", question_texts(&p1));

    // `p2` provides it too: the consumer `p1` stands for the API.
    let p2 = document(&dir, "component:default/p2", &[]);
    let neighbors = &p2["confidence"]["neighborsDeclaring"];
    assert_eq!(neighbors["passed"], true);
    assert_eq!(ids(&neighbors["neighbors"]), components(&["p1"]));
    assert_eq!(ids(&neighbors["declaring"]), components(&["p1"]));
    let question = mitigation(&p2).expect("the mitigation question");
    assert_eq!(
        question["text"],
        "`component:default/p2` has 1 declared dependent, directly or as a consumer of an API it \
         provides: `component:default/p1`. Does it fail open, serve cached data or treat \
         `component:default/p2` as optional?"
    );
    assert_eq!(
        strings(&question["ids"]),
        [
            "api:default/pair-api",
            "component:default/p1",
            "component:default/p2"
        ]
    );

    // A sole provider that requires its own API by `dependsOn`, with no consumer: the same.
    let dep_svc = document(&dir, "component:default/dep-svc", &[]);
    assert_eq!(
        ids(&dep_svc["confidence"]["neighborsDeclaring"]["neighbors"]),
        Vec::<String>::new()
    );
    assert!(mitigation(&dep_svc).is_none());
}

#[test]
fn an_api_target_keeps_its_neighbors() {
    let dossier = dossier_of("self-consumption", "api:default/own-api");
    let neighbors = &dossier["confidence"]["neighborsDeclaring"];
    assert_eq!(
        ids(&neighbors["neighbors"]),
        components(&["c1", "c2", "svc"])
    );
    assert_eq!(neighbors["passed"], true);
    let question = mitigation(&dossier).expect("the mitigation question");
    assert_eq!(
        question["text"],
        "`api:default/own-api` has 2 declared direct dependents: `component:default/c1` and \
         `component:default/c2`. Which of them fail open, serve cached data or treat \
         `api:default/own-api` as optional?"
    );
    assert_eq!(
        strings(&question["ids"]),
        [
            "api:default/own-api",
            "component:default/c1",
            "component:default/c2"
        ]
    );
}

// ---------------------------------------------------------------------------------------
// Traceability of every number
// ---------------------------------------------------------------------------------------

#[test]
fn counts_match_their_lists() {
    let dir = store_of("shared-database");
    let dossier = document(&dir, "resource:default/db", &[]);
    let known = known_ids(&dir.snapshot());

    let transitive = refs(&dossier["impact"]["transitive"]);
    assert_eq!(dossier["impact"]["transitive"]["count"], 5);
    assert_eq!(transitive.len(), 5);
    let systems = ids(&dossier["impact"]["systems"]);
    assert_eq!(dossier["impact"]["systems"]["count"], 4);
    assert_eq!(systems.len(), 4);
    for id in transitive.iter().chain(&systems) {
        assert!(known.contains(id), "{id}");
    }
    let mut counts = 0;
    walk(&dossier, &known, "dossier", &mut counts);
    assert!(counts >= 20, "{counts} counts were checked");
}

/// One target per fixture through the binary, held to the sets recomputed from the
/// analysis; then every target of every fixture, each count beside its whole list.
#[test]
fn every_fixture() {
    let mut dossiers = 0;
    for name in FIXTURES {
        let dir = store_of(name);
        let snapshot = dir.snapshot();
        let known = known_ids(&snapshot);
        let (analysis, targets) = targets_of(&snapshot);

        for entity_ref in &targets {
            let made =
                dossier::dossier(&snapshot, &analysis, entity_ref, &DossierOptions::default())
                    .unwrap_or_else(|error| panic!("{name}: {error}"));
            let value = serde_json::to_value(&made).expect("serializable");
            let mut counts = 0;
            walk(
                &value,
                &known,
                &format!("{name}: {entity_ref}"),
                &mut counts,
            );
            assert!(counts >= 15, "{name}: {entity_ref}: {counts} counts");
            dossiers += 1;
        }

        // Every other entity of the snapshot is refused, and none is skipped.
        for node in &snapshot.content.nodes {
            if !targets.contains(&node.id) {
                dossier::dossier(&snapshot, &analysis, &node.id, &DossierOptions::default())
                    .expect_err("not a target");
            }
        }

        let (_, entity_ref) = GOLDEN
            .iter()
            .find(|(fixture, _)| *fixture == name)
            .expect("a golden target per fixture");
        let dossier = document(&dir, entity_ref, &[]);
        let mut counts = 0;
        walk(
            &dossier,
            &known,
            &format!("{name}: {entity_ref}"),
            &mut counts,
        );

        // The full sets, recomputed from the analysis.
        let projection = analysis.projection();
        let ix = projection.index_of(entity_ref).expect("a node");
        let node = analysis.node(ix).expect("unmasked");
        let id_of = |nodes: &[target_core::projection::NodeIx]| -> Vec<String> {
            nodes
                .iter()
                .map(|&ix| projection.node(ix).id.clone())
                .collect()
        };
        let mut reach = analysis.reach();
        let blast = reach.blast_radius(ix).expect("unmasked");
        let exposed = reach.exposure(ix).expect("unmasked");
        let spread = reach.spread(&blast.nodes);
        assert_eq!(
            refs(&dossier["impact"]["transitive"]),
            id_of(&blast.nodes),
            "{name}"
        );
        assert_eq!(
            ids(&dossier["impact"]["direct"]),
            id_of(&node.fan_in.direct),
            "{name}"
        );
        assert_eq!(
            ids(&dossier["impact"]["viaExcludedType"]),
            id_of(&node.fan_in.via_excluded),
            "{name}"
        );
        assert_eq!(
            ids(&dossier["impact"]["systems"]),
            spread.systems.ids,
            "{name}"
        );
        assert_eq!(
            ids(&dossier["impact"]["domains"]),
            spread.domains.ids,
            "{name}"
        );
        assert_eq!(
            ids(&dossier["impact"]["owners"]),
            spread.owners.ids,
            "{name}"
        );
        assert_eq!(
            refs(&dossier["exposure"]["transitive"]),
            id_of(&exposed.nodes),
            "{name}"
        );
        assert_eq!(
            ids(&dossier["exposure"]["direct"]),
            id_of(&node.fan_out.direct),
            "{name}"
        );
        assert_eq!(
            dossier["surfaces"]["edges"]["total"],
            json!(projection.incoming(ix).len() + projection.outgoing(ix).len()),
            "{name}"
        );
        assert_eq!(label_ids(&dossier).len(), node.labels.len(), "{name}");
        for (why, label) in list(&dossier["why"]).iter().zip(&node.labels) {
            assert_eq!(
                why["label"],
                serde_json::to_value(label).expect("serializable"),
                "{name}"
            );
            // A sampled list of the evidence is the head of the whole list beside it.
            let evidence = &why["label"]["evidence"];
            for (sampled, whole) in [
                ("ids", "nodes"),
                ("systems", "systems"),
                ("owners", "owners"),
            ] {
                if evidence[sampled].is_object() {
                    let whole = ids(&why["supporting"][whole]);
                    assert_eq!(evidence[sampled]["total"], json!(whole.len()), "{name}");
                    let sample = strings(&evidence[sampled]["sample"]);
                    assert_eq!(sample, whole[..sample.len()], "{name}");
                }
            }
        }
    }
    assert!(dossiers > 100, "{dossiers} dossiers were walked");
}

// ---------------------------------------------------------------------------------------
// Markdown rendered from the JSON only
// ---------------------------------------------------------------------------------------

#[test]
fn same_content_in_both_formats() {
    for (name, entity_ref) in GOLDEN {
        let dir = store_of(name);
        let json = run(&dir, entity_ref, &["--format", "json"]);
        let markdown = run(&dir, entity_ref, &["--format", "md"]);
        let table = run(&dir, entity_ref, &["--format", "table"]);
        // The stored JSON and nothing else: no snapshot, no analysis.
        let stored: Dossier = serde_json::from_str(json.report()).expect("the document is read");
        let rendered = dossier::document(&stored, dossier::DEFAULT_LIST_LIMIT);
        assert_eq!(rendered.to_markdown(), markdown.report(), "{name}");
        assert_eq!(
            target_cli::render::to_text(&rendered),
            table.report(),
            "{name}"
        );
        assert_eq!(markdown_sections(markdown.report()), HEADINGS, "{name}");
    }

    // Every count of the JSON document is in the Markdown, beside its ids.
    let markdown = markdown_of("shared-database", "resource:default/db");
    for line in [
        "| Direct dependents | 4 | `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1` |",
        "| Declared systems of the transitive dependents | 4 | `system:default/orders`, `system:default/payments`, `system:default/shipping`, `system:default/storefront` |",
        "| Declared domains of the transitive dependents | 1 | `domain:default/retail` |",
        "| declared system | `system:default/orders` | 2 |",
        "- **Entities that require it directly:** 4",
        "- **Declared systems among them:** 3: `system:default/orders`, `system:default/payments`, `system:default/shipping`",
    ] {
        assert!(markdown.contains(line), "{line}\n{markdown}");
    }
}

#[test]
fn hostile_entity_text() {
    // The component of the fixture: a Markdown link and a pipe in its title.
    let title = "UI kit [docs](https://example.invalid/ui-kit) | v2";
    let markdown = markdown_of("relation-edge-cases", "component:default/ui-kit");
    assert!(
        markdown.contains(&format!("- **Declared title:** `{title}`\n")),
        "{markdown}"
    );
    for line in markdown.lines() {
        let outside = outside_code(line);
        assert!(!outside.contains("]("), "{line}");
        assert!(!outside.contains('<'), "{line}");
    }

    // The same, with what the fixture does not hold: an HTML element in a title, and an
    // operation path, an operation name, a type and a lifecycle that are all markup.
    let script = "<script>alert(1)</script> [x](https://example.invalid) | `tick` **b**";
    let path = "/items|<img src=x onerror=alert(1)>/[a](https://example.invalid)";
    let mut entities = fixture_entities("self-consumption");
    for entity in &mut entities {
        match entity["metadata"]["name"].as_str() {
            Some("svc") => {
                entity["metadata"]["title"] = json!(script);
                entity["spec"]["lifecycle"] = json!("<b>prod</b>");
            }
            Some("own-api") => {
                entity["spec"]["type"] = json!("open|api <i>");
                entity["spec"]["definition"] = json!(
                    json!({
                        "openapi": "3.0.0",
                        "info": {"title": "t", "version": "1"},
                        "paths": {path: {"get": {"responses": {"200": {"description": "ok"}}}}}
                    })
                    .to_string()
                );
            }
            _ => {}
        }
    }
    let dir = TempDir::new();
    dir.ingest_entities(&entities);
    let dossier = document(&dir, "component:default/svc", &[]);
    assert_eq!(dossier["target"]["title"], script);
    assert_eq!(
        dossier["surfaces"]["apis"][0]["operations"]["operations"],
        json!([{"method": "GET", "path": path}])
    );

    let markdown = run(&dir, "component:default/svc", &["--format", "md"]);
    let markdown = markdown.report();
    assert_eq!(markdown_sections(markdown), HEADINGS);
    for line in markdown.lines() {
        // Outside a code span there is no HTML, no link and no emphasis from the catalog.
        // The title holds a backtick, so its span is fenced with two: split on the fence.
        let outside: String = if line.contains("``") {
            line.split("``").step_by(2).collect()
        } else {
            outside_code(line)
        };
        assert!(!outside.contains('<'), "{line}");
        assert!(!outside.contains("]("), "{line}");
        assert!(!outside.contains("alert"), "{line}");
        // A table row keeps its columns: every pipe of catalog text is escaped.
        if line.starts_with("| ") && line.contains("/items") {
            assert_eq!(line.matches(" | ").count(), 1, "{line}");
            assert!(line.contains("\\|"), "{line}");
        }
    }
    assert!(
        markdown.contains("<script>alert(1)</script>"),
        "kept as literal text"
    );
    assert!(markdown.contains("- **Declared lifecycle:** `<b>prod</b>`"));
}

// ---------------------------------------------------------------------------------------
// Dossier wording rules
// ---------------------------------------------------------------------------------------

#[test]
fn several_paths() {
    let dir = store_of("multi-path");
    let dossier = document(&dir, "component:default/t", &[]);
    assert_eq!(
        refs(&dossier["impact"]["transitive"]),
        components(&["m", "p", "q", "s"])
    );
    assert_eq!(dossier["impact"]["transitive"]["count"], 4);
    for format in FORMATS {
        let output = run(&dir, "component:default/t", &["--format", format]);
        assert_wording(output.report(), &format!("multi-path, {format}"));
    }
    // Each of the four, once, in the row of the blast radius.
    let markdown = run(&dir, "component:default/t", &["--format", "md"]);
    assert!(
        markdown.report().contains(
            "| Transitive dependents (blast radius) | 4 | `component:default/m`, \
             `component:default/p`, `component:default/q`, `component:default/s` |"
        ),
        "{}",
        markdown.report()
    );
}

#[test]
fn forbidden_words_on_every_golden_file() {
    let files = golden_files_on_disk();
    assert_eq!(files.len(), GOLDEN.len() * 2, "two golden files per target");
    for (path, text) in &files {
        let context = path.display().to_string();
        assert_wording(text, &context);
        if path.extension().is_some_and(|extension| extension == "md") {
            // "upper bound over declared dependencies" beside every impact number: on the
            // line itself, or in the header of the table the line is a row of.
            let mut header = "";
            for line in text.lines() {
                if !line.starts_with('|') {
                    header = "";
                } else if header.is_empty() {
                    header = line;
                }
                let lower = line.to_lowercase();
                if lower.contains("blast radius") || lower.contains("transitive dependents") {
                    assert!(
                        line.contains(UPPER_BOUND) || header.contains(UPPER_BOUND),
                        "{context}: {line}"
                    );
                }
            }
            let impact = markdown_section(text, &format!("Impact, {UPPER_BOUND}"));
            assert!(impact.contains(&format!("| Impact | Count ({UPPER_BOUND}) |")));
            // "declared" for what is read from the catalog.
            let target_section = markdown_section(text, "Target");
            for fact in [
                "Declared type",
                "Declared owner",
                "Declared system",
                "Declared lifecycle",
            ] {
                assert!(target_section.contains(fact), "{context}: {fact}");
            }
            // A connectivity finding is worded as connectivity, never as impact.
            for line in text.lines().filter(|line| line.contains("largest piece")) {
                assert!(
                    line.contains("connectivity of the declared graph"),
                    "{line}"
                );
                assert!(!line.to_lowercase().contains("impact"), "{line}");
            }
        } else {
            let dossier: Value = serde_json::from_str(text).expect("a golden JSON file");
            assert_eq!(dossier["impact"]["qualifier"], UPPER_BOUND, "{context}");
            for why in list(&dossier["why"]) {
                if why["label"]["id"] == "potential-spof" {
                    assert_eq!(why["label"]["evidence"]["qualifier"], UPPER_BOUND);
                    assert_eq!(why["label"]["displayText"], "Potential SPOF");
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Deterministic dossiers and golden files
// ---------------------------------------------------------------------------------------

#[test]
fn two_runs() {
    let dir = store_of("shared-database");
    for format in FORMATS {
        let first = run(&dir, "resource:default/db", &["--format", format]);
        let second = run(&dir, "resource:default/db", &["--format", format]);
        assert_eq!(first.report(), second.report(), "{format}");
        // Whatever the number of threads.
        let threads = run(
            &dir,
            "resource:default/db",
            &["--format", format, "--threads", "3"],
        );
        assert_eq!(first.report(), threads.report(), "{format}");
        // No time but those of the snapshot.
        assert_eq!(
            first.report().matches("2026-").count(),
            1,
            "{format}: one time, the ingestion of the snapshot"
        );
        assert!(first.report().contains(INGESTED_AT), "{format}");
    }
    // The same content ingested again, in another directory, gives the same dossier.
    let again = store_of("shared-database");
    assert_eq!(
        run(&dir, "resource:default/db", &["--format", "json"]).report(),
        run(&again, "resource:default/db", &["--format", "json"]).report()
    );
}

#[test]
fn golden_files() {
    let update = std::env::var_os(UPDATE_GOLDEN).is_some_and(|value| value == "1");
    let mut differing = Vec::new();
    for (name, entity_ref) in GOLDEN {
        let dir = store_of(name);
        for (format, extension) in [("json", "json"), ("md", "md")] {
            let produced = run(&dir, entity_ref, &["--format", format]);
            let path = golden_path(name, entity_ref, extension);
            if update {
                fs::create_dir_all(path.parent().expect("a directory")).expect("created");
                fs::write(&path, produced.report()).expect("the golden file is written");
                continue;
            }
            let golden = fs::read_to_string(&path).unwrap_or_else(|error| {
                panic!(
                    "{}: {error}; write it with {UPDATE_GOLDEN}=1 (see the top of this file)",
                    path.display()
                )
            });
            if golden != produced.report() {
                differing.push(path.display().to_string());
            }
        }
    }
    assert!(
        differing.is_empty(),
        "these dossiers differ from their golden files: {differing:#?}\nIf the change is \
         meant, write them again with {UPDATE_GOLDEN}=1 and read the diff."
    );
}

// ---------------------------------------------------------------------------------------
// Dossier command inputs and errors
// ---------------------------------------------------------------------------------------

#[test]
fn unknown_ref() {
    let dir = TempDir::new();
    let id = dir.ingest_file(&fixture_dir("linear-chain").join("entities.yaml"));
    for format in FORMATS {
        let refused = run(&dir, "component:default/nope", &["--format", format]);
        let line = refused.refusal();
        assert!(line.contains("not found"), "{line}");
        assert!(line.contains("`component:default/nope`"), "{line}");
        assert!(line.contains(&id), "{line}");
    }
}

#[test]
fn excluded_type() {
    let dir = store_of("library-pass-through");
    let refused = run(&dir, "component:default/lib", &[]);
    let line = refused.refusal();
    assert!(line.contains("invalid"), "{line}");
    assert!(line.contains("`library` is an excluded type"), "{line}");
    assert!(line.contains("`component:default/lib`"), "{line}");

    // A Group and a System are in the snapshot and are not targets either.
    for (entity_ref, kind) in [
        ("group:default/team-library-pass-through", "Group"),
        ("system:default/library-pass-through", "System"),
    ] {
        let refused = run(&dir, entity_ref, &[]);
        let line = refused.refusal();
        assert!(line.contains("invalid"), "{line}");
        assert!(line.contains(&format!("is a {kind}")), "{line}");
    }

    // With no type excluded, the library is a target like another.
    let included = document(&dir, "component:default/lib", &["--exclude-type", ""]);
    assert_eq!(included["target"]["type"], "library");
    assert_eq!(included["analysis"]["excludedTypes"], json!([]));
}

#[test]
fn table_format() {
    let dir = store_of("shared-database");
    let table = run(&dir, "resource:default/db", &["--format", "table"]);
    let table = table.report();
    // The default format.
    assert_eq!(run(&dir, "resource:default/db", &[]).report(), table);

    let mut position = 0;
    for heading in HEADINGS {
        let underlined = format!("\n{heading}\n{}\n", "-".repeat(heading.len()));
        let found = table[position..]
            .find(&underlined)
            .unwrap_or_else(|| panic!("no section {heading} after byte {position}"));
        position += found + underlined.len();
    }
    assert!(table.contains("\nPotential SPOF\n"), "{table}");
    assert!(table.contains("Shared resource"), "{table}");

    // The same counts as the JSON document.
    let dossier = document(&dir, "resource:default/db", &[]);
    let row = |name: &str, counted: &Value| {
        let count = counted["count"].as_u64().expect("a count");
        let line = table
            .lines()
            .find(|line| line.starts_with(name))
            .unwrap_or_else(|| panic!("no row {name}"));
        let cells: Vec<&str> = line[name.len()..].split_whitespace().collect();
        assert_eq!(cells[0], count.to_string(), "{line}");
    };
    row("Direct dependents ", &dossier["impact"]["direct"]);
    row(
        "Transitive dependents (blast radius)",
        &dossier["impact"]["transitive"],
    );
    row(
        "Declared systems of the transitive dependents",
        &dossier["impact"]["systems"],
    );
    row(
        "Declared owners of the transitive dependents",
        &dossier["impact"]["owners"],
    );
    row("Direct dependencies", &dossier["exposure"]["direct"]);
    assert_wording(table, "table");
}

#[test]
fn ref_in_another_case() {
    let dir = store_of("shared-database");
    let expected = run(&dir, "resource:default/db", &["--format", "json"]);
    for written in ["Resource:default/DB", "RESOURCE:DEFAULT/DB", "resource:db"] {
        let output = run(&dir, written, &["--format", "json"]);
        assert_eq!(output.report(), expected.report(), "{written}");
    }
    let dossier: Value = serde_json::from_str(expected.report()).expect("JSON");
    assert_eq!(dossier["target"]["ref"], "resource:default/db");
}

// ---------------------------------------------------------------------------------------
// Spec `snapshot-management`: a snapshot is all an analysis needs
// ---------------------------------------------------------------------------------------

#[test]
fn analysis_without_network_or_token() {
    let dir = store_of("shared-database");
    let id = dir.snapshot().id.to_string();
    let commands: [&[&str]; 4] = [
        &["targets", "--format", "json"],
        &["targets", "--format", "md"],
        &["dossier", "resource:default/db", "--format", "json"],
        &["dossier", "resource:default/db", "--format", "md"],
    ];
    // Right after the ingest, from the store.
    let after_ingest: Vec<String> = commands
        .iter()
        .map(|arguments| {
            let output = target()
                .args(*arguments)
                .arg("--data-dir")
                .arg(dir.data_dir())
                .output()
                .expect("the binary runs");
            Run::of(output).report().to_owned()
        })
        .collect();

    // The snapshot file alone, in an empty directory: no store, no catalog, no token, and
    // a catalog URL that answers nothing.
    let elsewhere = TempDir::new();
    let file = elsewhere.0.join("copied.json");
    let stored = fs::read_dir(dir.data_dir().join("snapshots"))
        .expect("the snapshots directory")
        .map(|entry| entry.expect("an entry").path())
        .find(|path| {
            path.file_name()
                .is_some_and(|file| file.to_string_lossy().contains(&id))
        })
        .expect("the snapshot file");
    fs::copy(&stored, &file).expect("the snapshot is copied");
    drop(dir);

    for (arguments, expected) in commands.iter().zip(&after_ingest) {
        let output = target()
            .args(*arguments)
            .arg("--snapshot")
            .arg(&file)
            .arg("--data-dir")
            .arg(elsewhere.0.join("no-data-directory"))
            .env("TARGET_CATALOG_URL", "http://127.0.0.1:9")
            .current_dir(&elsewhere.0)
            .output()
            .expect("the binary runs");
        let run = Run::of(output);
        assert_eq!(run.report(), expected, "{arguments:?}");
    }
    // Nothing was created beside the copy.
    let left: BTreeMap<String, u64> = fs::read_dir(&elsewhere.0)
        .expect("the directory")
        .map(|entry| {
            let entry = entry.expect("an entry");
            (
                entry.file_name().to_string_lossy().into_owned(),
                entry.metadata().expect("metadata").len(),
            )
        })
        .collect();
    assert_eq!(left.keys().collect::<Vec<_>>(), ["copied.json"]);
}
