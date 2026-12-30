//! `target targets`, run as a user runs it: the scenarios of spec `graph-analytics` on the
//! ranked targets, the platform marking, the label identifiers, the wording and the
//! determinism of the output, one test per scenario, named after it.
//!
//! Every test ingests a fixture from its files into a data directory of its own, then
//! starts the binary. The JSON format is the document the two others are rendered from:
//! most scenarios are read there, and held to the table and the Markdown where the scenario
//! names them. The label rules themselves are held to the fixtures in
//! `crates/target-core/tests/label_fixtures.rs`.
//!
//! Scenarios that also name `target whatif` are held here for `target targets` only; their
//! other half is in `whatif.rs`. The scenario on thread counts runs here on every fixture,
//! and on `generated-large`, which it names, in `generated_large.rs`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

const FORMATS: [&str; 3] = ["table", "json", "md"];

/// The fixtures that hold a shape and the island.
const SHAPE_FIXTURES: [&str; 10] = [
    "linear-chain",
    "star",
    "diamond",
    "shared-database",
    "bridge",
    "cycle",
    "disconnected",
    "multi-path",
    "library-pass-through",
    "self-consumption",
];

/// Every fixture: the shapes, and the two that exercise the model.
fn every_fixture() -> Vec<&'static str> {
    let mut all = SHAPE_FIXTURES.to_vec();
    all.extend(["relation-edge-cases", "api-definitions"]);
    all
}

const LABELS: [(&str, &str); 8] = [
    ("potential-spof", "Potential SPOF"),
    ("transit-point", "Transit point"),
    ("fan-in-hub", "Fan-in hub"),
    ("fan-out-hub", "Fan-out hub"),
    ("cycle-member", "Cycle member"),
    ("cluster-coupling", "Cluster coupling"),
    ("shared-resource", "Shared resource"),
    ("shared-api", "Shared API"),
];

const UPPER_BOUND: &str = "upper bound over declared dependencies";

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
            "target-targets-test-{}-{serial}",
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

    /// A data directory that holds one fixture.
    fn with(fixture: &str) -> Self {
        let dir = Self::new();
        ingest(&dir.data_dir(), fixture);
        dir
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

fn fixture_dir(fixture: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage")
        .join(fixture)
}

/// Ingests a fixture from its directory.
fn ingest(data_dir: &Path, fixture: &str) {
    let output = target()
        .arg("ingest")
        .arg("--from-file")
        .arg(fixture_dir(fixture))
        .arg("--data-dir")
        .arg(data_dir)
        .output()
        .expect("the binary runs");
    let run = Run::of(output);
    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
}

/// `target targets --data-dir <data_dir> <arguments>`.
fn targets(data_dir: &Path, arguments: &[&str]) -> Run {
    let output = target()
        .arg("targets")
        .arg("--data-dir")
        .arg(data_dir)
        .args(arguments)
        .output()
        .expect("the binary runs");
    Run::of(output)
}

/// The output of one format on a data directory, with the given extra arguments.
fn rendered(dir: &TempDir, format: &str, arguments: &[&str]) -> String {
    let mut all = vec!["--format", format];
    all.extend_from_slice(arguments);
    targets(&dir.data_dir(), &all).report().to_owned()
}

/// The JSON document on a data directory, with the given extra arguments.
fn json_in(dir: &TempDir, arguments: &[&str]) -> Value {
    serde_json::from_str(&rendered(dir, "json", arguments)).expect("the output is JSON")
}

/// The JSON document of a fixture, with the given extra arguments.
fn json_with(fixture: &str, arguments: &[&str]) -> Value {
    json_in(&TempDir::with(fixture), arguments)
}

fn json(fixture: &str) -> Value {
    json_with(fixture, &[])
}

fn at<'a>(value: &'a Value, pointer: &str) -> &'a Value {
    value
        .pointer(pointer)
        .unwrap_or_else(|| panic!("the document has no `{pointer}`"))
}

fn items<'a>(value: &'a Value, pointer: &str) -> &'a [Value] {
    at(value, pointer)
        .as_array()
        .unwrap_or_else(|| panic!("`{pointer}` is not a list"))
}

fn number(value: &Value, pointer: &str) -> u64 {
    at(value, pointer)
        .as_u64()
        .unwrap_or_else(|| panic!("`{pointer}` is not a count"))
}

fn string<'a>(value: &'a Value, pointer: &str) -> &'a str {
    at(value, pointer)
        .as_str()
        .unwrap_or_else(|| panic!("`{pointer}` is not a string"))
}

/// The id of a fixture entity named as the spec names it.
fn id(name: &str) -> String {
    let kind = match name {
        "h" | "db" => "resource",
        _ if name.ends_with("-api") => "api",
        _ => "component",
    };
    format!("{kind}:default/{name}")
}

fn is_island_entity(entity_ref: &str) -> bool {
    entity_ref
        .split_once('/')
        .is_some_and(|(_, name)| name.starts_with("extra-"))
}

/// The refs of the rows of a JSON document, in order.
fn refs(document: &Value) -> Vec<&str> {
    items(document, "/data/targets")
        .iter()
        .map(|target| string(target, "/ref"))
        .collect()
}

/// The refs of the rows that are shape entities, in order.
fn shape_refs(document: &Value) -> Vec<&str> {
    refs(document)
        .into_iter()
        .filter(|entity_ref| !is_island_entity(entity_ref))
        .collect()
}

fn row<'a>(document: &'a Value, name: &str) -> &'a Value {
    let entity_ref = id(name);
    items(document, "/data/targets")
        .iter()
        .find(|target| string(target, "/ref") == entity_ref)
        .unwrap_or_else(|| panic!("no row for {name}"))
}

fn label_ids(target: &Value) -> Vec<&str> {
    items(target, "/labels")
        .iter()
        .map(|label| string(label, "/id"))
        .collect()
}

/// The rows of a rendered table: every line cut into cells, the marks of Markdown removed.
fn cells(rendered: &str, format: &str) -> Vec<Vec<String>> {
    rendered
        .lines()
        .map(|line| {
            let cells: Vec<&str> = if format == "md" {
                match line.strip_prefix("| ") {
                    Some(row) => row.trim_end_matches(" |").split(" | ").collect(),
                    None => vec![line.trim_start_matches(['#', '-', ' '])],
                }
            } else {
                line.split("  ").filter(|cell| !cell.is_empty()).collect()
            };
            cells
                .into_iter()
                .map(|cell| cell.replace(['`', '*'], "").trim().to_owned())
                .collect()
        })
        .collect()
}

/// The row of the targets table that starts with this ref.
fn table_row(rendered: &str, format: &str, entity_ref: &str) -> Vec<String> {
    cells(rendered, format)
        .into_iter()
        .find(|row| row.len() > 2 && row[0] == entity_ref)
        .unwrap_or_else(|| panic!("the {format} output has no row for {entity_ref}"))
}

/// The refs of the rows of the targets table of a rendered output, in order.
fn table_refs(rendered: &str, format: &str) -> Vec<String> {
    cells(rendered, format)
        .into_iter()
        .filter(|row| row.len() == 13 && row[0].contains(":default/"))
        .map(|row| row[0].clone())
        .collect()
}

/// Every key of a JSON document, at any depth.
fn keys(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                found.push(key.clone());
                keys(value, found);
            }
        }
        Value::Array(list) => list.iter().for_each(|value| keys(value, found)),
        _ => {}
    }
}

/// The byte offsets of every occurrence of `needle` in `text`, letter case ignored.
fn occurrences(text: &str, needle: &str) -> Vec<usize> {
    let (text, needle) = (text.to_lowercase(), needle.to_lowercase());
    text.match_indices(&needle).map(|(at, _)| at).collect()
}

/// Checks the naming rules on one output: no forbidden word, and no "SPOF" that is not a
/// "Potential SPOF" (or the identifier, or a field named after the floor).
fn assert_wording(output: &str, context: &str) {
    for forbidden in ["redundant", "redundancy", "alternative path", "fallback"] {
        assert!(
            occurrences(output, forbidden).is_empty(),
            "{context}: the output says `{forbidden}`"
        );
    }
    for at in occurrences(output, "spof") {
        let before = &output[..at];
        let written = &output[at..at + 4];
        let allowed = match written {
            "SPOF" => before.ends_with("Potential "),
            "spof" => before.ends_with("potential-"),
            "Spof" => before.ends_with("potential"),
            _ => false,
        };
        assert!(
            allowed,
            "{context}: `{written}` after `{}`",
            &before[before.len().saturating_sub(20)..]
        );
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Target ranking and sorting
// ---------------------------------------------------------------------------------------

/// Scenario: Default order.
#[test]
fn default_order() {
    let dir = TempDir::with("linear-chain");
    let document = json_in(&dir, &[]);
    assert_eq!(shape_refs(&document), [id("d"), id("c"), id("b"), id("a")]);
    for (name, blast_radius) in [("d", 3), ("c", 2), ("b", 1), ("a", 0)] {
        assert_eq!(
            number(row(&document, name), "/blastRadius/count"),
            blast_radius
        );
    }
    assert_eq!(string(&document, "/data/query/sort"), "blast-radius");
    assert_eq!(at(&document, "/data/query/descending"), true);
    // Every unmasked node of D is a row, and the two other formats list the same rows in
    // the same order.
    assert_eq!(number(&document, "/data/total"), 8);
    assert_eq!(refs(&document).len(), 8);
    for format in ["table", "md"] {
        assert_eq!(
            table_refs(&rendered(&dir, format, &[]), format),
            refs(&document),
            "{format}"
        );
    }
}

/// Scenario: Ties by entity ref.
#[test]
fn ties_by_entity_ref() {
    let document = json("star");
    assert_eq!(
        shape_refs(&document),
        [id("h"), id("s1"), id("s2"), id("s3"), id("s4"), id("s5")]
    );
    for leaf in ["s1", "s2", "s3", "s4", "s5"] {
        assert_eq!(number(row(&document, leaf), "/blastRadius/count"), 0);
    }
    // Over the whole list too: equal values are in the order of the entity refs.
    let rows = items(&document, "/data/targets");
    for pair in rows.windows(2) {
        let (a, b) = (
            number(&pair[0], "/blastRadius/count"),
            number(&pair[1], "/blastRadius/count"),
        );
        assert!(a > b || (a == b && string(&pair[0], "/ref") < string(&pair[1], "/ref")));
    }
    // Ties stay in the order of the entity refs when the smallest value comes first.
    let ascending = json_with("star", &["--ascending"]);
    let rows = items(&ascending, "/data/targets");
    for pair in rows.windows(2) {
        let (a, b) = (
            number(&pair[0], "/blastRadius/count"),
            number(&pair[1], "/blastRadius/count"),
        );
        assert!(a < b || (a == b && string(&pair[0], "/ref") < string(&pair[1], "/ref")));
    }
}

/// Scenario: Sort by another dimension.
#[test]
fn sort_by_another_dimension() {
    let dir = TempDir::with("shared-database");
    let document = json_in(&dir, &["--sort", "fan-out"]);
    let shape = shape_refs(&document);
    assert_eq!(shape.first(), Some(&id("w").as_str()));
    assert_eq!(shape.last(), Some(&id("db").as_str()));
    assert_eq!(number(row(&document, "w"), "/fanOut/direct"), 4);
    assert_eq!(number(row(&document, "db"), "/fanOut/direct"), 0);
    assert_eq!(string(&document, "/data/query/sort"), "fan-out");
    // The order changes and no value does.
    let by_default = json_in(&dir, &[]);
    for target in items(&document, "/data/targets") {
        let same = items(&by_default, "/data/targets")
            .iter()
            .find(|other| other["ref"] == target["ref"])
            .expect("the same rows");
        assert_eq!(target, same);
    }
    // Every dimension sorts, and an unknown one is refused before anything is read.
    for dimension in [
        "blast-radius",
        "exposure",
        "fan-in",
        "fan-out",
        "depth-above",
        "depth-below",
        "betweenness",
        "dependent-systems",
        "dependent-owners",
    ] {
        let sorted = json_in(&dir, &["--sort", dimension]);
        assert_eq!(refs(&sorted).len(), 10, "{dimension}");
    }
    let unknown = targets(&dir.data_dir(), &["--sort", "score"]);
    assert_eq!(unknown.code, Some(2));
    assert_eq!(unknown.stdout, "");
}

/// Scenario: No composite score and operations unranked.
#[test]
fn no_composite_score_and_operations_unranked() {
    for fixture in every_fixture() {
        let document = json(fixture);
        let mut found = Vec::new();
        keys(&document, &mut found);
        for key in &found {
            let key = key.to_lowercase();
            for combined in [
                "score",
                "risk",
                "priority",
                "composite",
                "weight",
                "severity",
            ] {
                assert!(!key.contains(combined), "{fixture}: field `{key}`");
            }
        }
        // A row is a Component, an API or a Resource of the catalog, once each: an API
        // operation is not an entity, and is no row.
        let expected: Value = serde_json::from_str(
            &fs::read_to_string(fixture_dir(fixture).join("expected.json")).expect("a file"),
        )
        .expect("JSON");
        let entities: Vec<String> = items(&expected, "/catalog/entityRefs")
            .iter()
            .map(|entity| entity.as_str().expect("a ref").to_lowercase())
            .collect();
        let rows = refs(&document);
        for entity_ref in &rows {
            assert!(
                entities.iter().any(|entity| entity == entity_ref),
                "{fixture}: {entity_ref}"
            );
        }
        for target in items(&document, "/data/targets") {
            assert!(
                ["component", "api", "resource"].contains(&string(target, "/kind")),
                "{fixture}"
            );
            assert!(target.get("operations").is_none());
        }
        let mut once = rows.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), rows.len(), "{fixture}");
    }
    // The fixture whose APIs have operations: fifteen APIs, fifteen rows.
    let document = json("api-definitions");
    assert_eq!(refs(&document).len(), 15);
    assert!(refs(&document).iter().all(|row| row.starts_with("api:")));
}

/// Scenario: Label counts.
#[test]
fn label_counts() {
    let dir = TempDir::with("cycle");
    let document = json_in(&dir, &[]);
    let counts = items(&document, "/data/labelCounts");
    let mut listed: Vec<&str> = counts.iter().map(|count| string(count, "/id")).collect();
    let mut every: Vec<&str> = LABELS.iter().map(|(id, _)| *id).collect();
    listed.sort_unstable();
    every.sort_unstable();
    assert_eq!(listed, every);
    for count in counts {
        let carried = items(&document, "/data/targets")
            .iter()
            .filter(|target| label_ids(target).contains(&string(count, "/id")))
            .count() as u64;
        assert_eq!(number(count, "/targets"), carried, "{count}");
        if string(count, "/id") == "cycle-member" {
            assert!(number(count, "/targets") >= 3);
        }
    }
    // The same counts in the two other formats, zero included.
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &[]);
        let rows = cells(&output, format);
        for count in counts {
            let expected = vec![
                string(count, "/displayText").to_owned(),
                string(count, "/id").to_owned(),
                number(count, "/targets").to_string(),
                number(count, "/edges").to_string(),
            ];
            assert!(rows.contains(&expected), "{format}: {expected:?}");
        }
    }
}

/// A filter selects rows and changes no value (spec `http-api`, "Target facet filters",
/// which the command shares).
#[test]
fn a_filter_selects_rows_and_changes_no_value() {
    let dir = TempDir::with("shared-database");
    let all = json_in(&dir, &[]);
    let resources = json_in(&dir, &["--kind", "resource"]);
    assert_eq!(refs(&resources), [id("db")]);
    assert_eq!(row(&resources, "db"), row(&all, "db"));
    assert_eq!(
        at(&resources, "/data/labelCounts"),
        at(&all, "/data/labelCounts")
    );
    assert_eq!(number(&resources, "/data/matched"), 1);
    assert_eq!(number(&resources, "/data/total"), 10);

    for (flag, value, expected) in [
        ("--system", "system:default/orders", vec!["o1", "o2"]),
        ("--owner", "group:default/team-web", vec!["w"]),
        (
            "--domain",
            "domain:default/retail",
            vec!["db", "o1", "o2", "p1", "s1", "w"],
        ),
        ("--kind", "api", vec!["extra-api"]),
    ] {
        let filtered = json_in(&dir, &[flag, value]);
        let mut found = refs(&filtered);
        found.sort_unstable();
        let mut expected: Vec<String> = expected.into_iter().map(id).collect();
        expected.sort_unstable();
        assert_eq!(found, expected, "{flag} {value}");
    }
    // Filters combine, and one that matches nothing gives an empty list, not a failure.
    let none = json_in(
        &dir,
        &["--kind", "resource", "--owner", "group:default/team-web"],
    );
    assert!(refs(&none).is_empty());
    let table = rendered(&dir, "table", &["--owner", "group:default/nobody"]);
    assert!(table.contains("Targets listed:            0 of 10"));
}

// ---------------------------------------------------------------------------------------
// Requirement: Platform marking
// ---------------------------------------------------------------------------------------

const MARK_DB: [&str; 2] = ["--platform-entity", "resource:default/db"];

/// A document without what the marking is allowed to change: the stated configuration and
/// the badge.
fn without_marking(mut document: Value) -> Value {
    document["analysis"]["platformEntities"] = Value::Null;
    document["data"]["platform"] = Value::Null;
    for target in document["data"]["targets"]
        .as_array_mut()
        .expect("the targets")
    {
        target["platform"] = Value::Null;
    }
    document
}

/// Scenario: Marked database stays and keeps its numbers.
#[test]
fn marked_database_stays_and_keeps_its_numbers() {
    let dir = TempDir::with("shared-database");
    let marked = json_in(&dir, &MARK_DB);
    let unmarked = json_in(&dir, &[]);

    assert_eq!(shape_refs(&marked).first(), Some(&id("db").as_str()));
    let db = row(&marked, "db");
    assert_eq!(at(db, "/platform"), true);
    assert_eq!(number(db, "/blastRadius/count"), 5);
    assert_eq!(label_ids(db), ["potential-spof", "shared-resource"]);
    for target in items(&marked, "/data/targets") {
        assert_eq!(
            at(target, "/platform"),
            &Value::Bool(string(target, "/ref") == id("db"))
        );
    }
    // Identical to the run without marking: every metric, rank, label and the order.
    assert_eq!(without_marking(marked.clone()), without_marking(unmarked));

    // The output states the configured marking, and shows the badge.
    assert_eq!(
        at(&marked, "/analysis/platformEntities"),
        &serde_json::json!(["resource:default/db"])
    );
    assert_eq!(number(&marked, "/data/platform/marked"), 1);
    assert_eq!(number(&marked, "/data/platform/filteredOut"), 0);
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &MARK_DB);
        let stated = output
            .lines()
            .find(|line| line.contains("Platform entities:"))
            .expect("the marking is stated");
        assert!(stated.contains("resource:default/db"), "{format}: {stated}");
        let db = table_row(&output, format, &id("db"));
        assert_eq!(db[2], "platform", "{format}");
        assert_eq!(db[3], "5", "{format}");
        assert_eq!(db[12], "Potential SPOF, Shared resource", "{format}");
        assert_eq!(table_row(&output, format, &id("w"))[2], "-", "{format}");
        assert_eq!(
            table_refs(&output, format).first(),
            Some(&id("db")),
            "{format}"
        );
    }
}

/// Scenario: Filtering out is explicit.
#[test]
fn filtering_out_is_explicit() {
    let dir = TempDir::with("shared-database");
    let marked = json_in(&dir, &MARK_DB);
    let hidden = json_in(&dir, &[MARK_DB[0], MARK_DB[1], "--platform", "hide"]);

    assert!(!refs(&hidden).contains(&id("db").as_str()));
    assert_eq!(string(&hidden, "/data/query/platform"), "hide");
    assert_eq!(number(&hidden, "/data/platform/filteredOut"), 1);
    assert_eq!(number(&hidden, "/data/matched"), 9);
    assert_eq!(number(&hidden, "/data/total"), 10);
    // Every other row is unchanged, in the same order.
    let others: Vec<&Value> = items(&marked, "/data/targets")
        .iter()
        .filter(|target| string(target, "/ref") != id("db"))
        .collect();
    assert_eq!(
        others,
        items(&hidden, "/data/targets").iter().collect::<Vec<_>>()
    );
    for format in ["table", "md"] {
        let output = rendered(
            &dir,
            format,
            &[MARK_DB[0], MARK_DB[1], "--platform", "hide"],
        );
        assert!(
            output.contains("platform entities filtered out (1 filtered out)"),
            "{format}"
        );
        assert!(!table_refs(&output, format).contains(&id("db")), "{format}");
    }

    // Not dropped by default; and on request, the marked ones alone.
    assert!(refs(&marked).contains(&id("db").as_str()));
    let only = json_in(&dir, &[MARK_DB[0], MARK_DB[1], "--platform", "only"]);
    assert_eq!(refs(&only), [id("db")]);
    // Hiding with nothing marked hides nothing and says so.
    let nothing = json_in(&dir, &["--platform", "hide"]);
    assert_eq!(number(&nothing, "/data/platform/filteredOut"), 0);
    assert_eq!(refs(&nothing).len(), 10);
}

// ---------------------------------------------------------------------------------------
// Requirement: Deterministic analysis output
// ---------------------------------------------------------------------------------------

/// Scenario: Two runs, different thread counts. On every fixture, in every format.
#[test]
fn two_runs_different_thread_counts() {
    for fixture in every_fixture() {
        let dir = TempDir::with(fixture);
        for format in FORMATS {
            let one = rendered(&dir, format, &["--threads", "1"]);
            let several = rendered(&dir, format, &["--threads", "4"]);
            let default = rendered(&dir, format, &[]);
            assert!(!one.is_empty());
            assert_eq!(one, several, "{fixture}, {format}");
            assert_eq!(one, default, "{fixture}, {format}");
            assert_eq!(
                one,
                rendered(&dir, format, &["--threads", "1"]),
                "{fixture}, {format}"
            );
        }
    }
    // The same catalog ingested elsewhere, later: the same bytes but for the time the
    // snapshot file itself records.
    let (first, second) = (TempDir::with("bridge"), TempDir::with("bridge"));
    let strip = |report: String| -> String {
        report
            .lines()
            .filter(|line| !line.contains("firstIngestedAt"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(
        strip(rendered(&first, "json", &[])),
        strip(rendered(&second, "json", &[]))
    );
    let refused = targets(&first.data_dir(), &["--threads", "0"]);
    assert_eq!(refused.code, Some(2));
}

/// Scenario: Symmetric nodes tie.
#[test]
fn symmetric_nodes_tie() {
    let dir = TempDir::with("diamond");
    let document = json_in(&dir, &["--sort", "betweenness"]);
    let (b, c) = (row(&document, "b"), row(&document, "c"));
    assert_eq!(at(b, "/betweenness"), at(c, "/betweenness"));
    assert!(at(b, "/betweenness/value").as_f64().expect("a value") > 0.0);
    let order = refs(&document);
    assert_eq!(&order[..2], [id("b"), id("c")]);
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--sort", "betweenness"]);
        let (b, c) = (
            table_row(&output, format, &id("b")),
            table_row(&output, format, &id("c")),
        );
        assert_eq!(b[9], c[9], "{format}");
        assert_ne!(b[9], "0", "{format}");
        let order = table_refs(&output, format);
        assert_eq!(&order[..2], [id("b"), id("c")], "{format}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Label identifiers and display text
// ---------------------------------------------------------------------------------------

/// Scenario: Identifier in JSON, display text in the table.
#[test]
fn identifier_in_json_display_text_in_the_table() {
    let dir = TempDir::with("shared-database");
    let document = json_in(&dir, &[]);
    let db = row(&document, "db");
    assert_eq!(label_ids(db), ["potential-spof", "shared-resource"]);
    assert_eq!(string(db, "/labels/0/displayText"), "Potential SPOF");
    assert_eq!(string(db, "/labels/1/displayText"), "Shared resource");
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &[]);
        assert_eq!(
            table_row(&output, format, &id("db"))[12],
            "Potential SPOF, Shared resource",
            "{format}"
        );
    }
    // No other casing of either form, in any format, on any fixture.
    for fixture in every_fixture() {
        let dir = TempDir::with(fixture);
        for format in FORMATS {
            let output = rendered(&dir, format, &[]);
            for (identifier, display_text) in LABELS {
                for written in [identifier, display_text] {
                    for at in occurrences(&output, written) {
                        assert_eq!(
                            &output[at..at + written.len()],
                            written,
                            "{fixture}, {format}"
                        );
                    }
                }
            }
        }
    }
}

/// Scenario: Filter by identifier.
#[test]
fn filter_by_identifier() {
    let dir = TempDir::with("cycle");
    let document = json_in(&dir, &["--label", "cycle-member"]);
    assert_eq!(refs(&document), [id("x"), id("y"), id("z")]);
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--label", "cycle-member"]);
        assert_eq!(
            table_refs(&output, format),
            [id("x"), id("y"), id("z")],
            "{format}"
        );
        assert!(output.contains("label cycle-member"), "{format}");
    }
    // Each member names the cycle, and the cycle lists its members once: the supporting
    // node ids of the label are those of the group.
    for target in items(&document, "/data/targets") {
        assert_eq!(
            at(target, "/labels/0/evidence"),
            &serde_json::json!({
                "kind": "cycle",
                "group": "cycle:component:default/x",
                "size": 3,
                "excludedTypeMembers": 0,
                "throughMultiProviderApi": false,
            })
        );
    }
    assert_eq!(
        at(&document, "/data/groups"),
        &serde_json::json!([{
            "id": "cycle:component:default/x",
            "kind": "cycle",
            "size": 3,
            "members": (["x", "y", "z"].map(id)),
            "excludedTypeMembers": [],
            "throughMultiProviderApi": false,
        }])
    );
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--label", "cycle-member"]);
        assert!(output.contains("cycle of 3 nodes"), "{format}");
        assert!(output.contains("cycle:component:default/x"), "{format}");
    }
    // The label filter selects the dependency edges too.
    assert!(items(&document, "/data/edges").is_empty());
    let transit = json_in(&dir, &["--label", "transit-point"]);
    assert!(refs(&transit).is_empty());
    let edges: Vec<(&str, &str)> = items(&transit, "/data/edges")
        .iter()
        .map(|edge| (string(edge, "/source"), string(edge, "/target")))
        .collect();
    assert_eq!(
        edges,
        [
            ("component:default/x", "component:default/y"),
            ("component:default/y", "component:default/z"),
        ]
    );
    // Only an identifier is a filter value: the display text is not, nor another casing.
    for wrong in ["Cycle member", "CYCLE-MEMBER", "cycle"] {
        let run = targets(&dir.data_dir(), &["--label", wrong]);
        assert_eq!(run.code, Some(2), "{wrong}");
        assert_eq!(run.stdout, "");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Naming rules for analysis output
// ---------------------------------------------------------------------------------------

/// Scenario: Blast radius wording.
#[test]
fn blast_radius_wording() {
    let dir = TempDir::with("shared-database");
    let document = json_in(&dir, &[]);
    for target in items(&document, "/data/targets") {
        assert_eq!(string(target, "/blastRadius/qualifier"), UPPER_BOUND);
    }
    let db = row(&document, "db");
    assert_eq!(string(db, "/labels/0/displayText"), "Potential SPOF");
    assert_eq!(string(db, "/labels/0/evidence/qualifier"), UPPER_BOUND);
    assert_eq!(number(db, "/labels/0/evidence/value"), 5);

    for format in ["table", "md"] {
        let output = rendered(&dir, format, &[]);
        // The header of the column, and every other line that says "blast radius".
        let header = cells(&output, format)
            .into_iter()
            .find(|row| row.first().is_some_and(|cell| cell == "Target"))
            .expect("the targets table");
        assert_eq!(
            header[3],
            format!("Blast radius, {UPPER_BOUND}"),
            "{format}"
        );
        let unwrapped = output.replace('\n', " ");
        for at in occurrences(&unwrapped, "blast radius") {
            let around = &unwrapped[at..(at + 120).min(unwrapped.len())];
            assert!(
                around.to_lowercase().contains(UPPER_BOUND),
                "{format}: `{around}`"
            );
        }
        assert!(
            table_row(&output, format, &id("db"))[12].starts_with("Potential SPOF"),
            "{format}"
        );
    }
}

/// Scenario: Several paths are not redundancy. The half on `target targets`.
#[test]
fn several_paths_are_not_redundancy() {
    let dir = TempDir::with("multi-path");
    for format in FORMATS {
        let output = rendered(&dir, format, &[]);
        assert_wording(&output, &format!("multi-path, {format}"));
    }
    // `s` requires `t` three ways and counts once in its blast radius.
    let document = json_in(&dir, &[]);
    assert_eq!(number(row(&document, "t"), "/blastRadius/count"), 4);
    assert_eq!(number(row(&document, "s"), "/exposure/count"), 4);
}

/// Scenario: Forbidden words on every fixture. The half on `target targets`, under the
/// default thresholds and under thresholds low enough for every label to be written.
#[test]
fn forbidden_words_on_every_fixture() {
    let low = [
        "--top-percent",
        "100",
        "--fan-in-floor",
        "1",
        "--fan-out-floor",
        "1",
        "--transit-floor",
        "1",
        "--potential-spof-floor",
        "1",
        "--separated-floor",
        "1",
    ];
    for fixture in every_fixture() {
        let dir = TempDir::with(fixture);
        for format in FORMATS {
            for arguments in [&[][..], &low[..]] {
                let output = rendered(&dir, format, arguments);
                assert_wording(&output, &format!("{fixture}, {format}"));
                // "Declared" for what is read from the catalog.
                if format != "json" {
                    assert!(output.contains("declared"), "{fixture}, {format}");
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Label evidence and thresholds
// ---------------------------------------------------------------------------------------

/// Scenario: Evidence on a labelled target.
#[test]
fn evidence_on_a_labelled_target() {
    let dir = TempDir::with("star");
    let document = json_in(&dir, &[]);
    let h = row(&document, "h");
    assert_eq!(label_ids(h), ["fan-in-hub"]);
    assert!(string(h, "/labels/0/rule").contains("top p percent"));
    assert_eq!(
        at(h, "/labels/0/evidence"),
        &serde_json::json!({
            "kind": "rank",
            "metric": "direct fan-in",
            "value": 5,
            "floor": 5,
            "topPercent": 5,
            "topRank": 1,
            "rank": 1,
            "population": 10,
            // The whole list: the total is the length of the sample.
            "ids": {"total": 5, "sample": (["s1", "s2", "s3", "s4", "s5"].map(id))},
        })
    );
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &[]).replace('`', "");
        let evidence = output
            .lines()
            .find(|line| line.contains("resource:default/h, Fan-in hub: "))
            .unwrap_or_else(|| panic!("{format}: the evidence of h is listed"));
        for part in [
            "direct fan-in 5",
            "at least the floor of 5",
            "rank 1 of 10",
            "top 5 percent: rank 1 or better",
            "component:default/s1, component:default/s2, component:default/s3, \
             component:default/s4, component:default/s5",
        ] {
            assert!(
                evidence.contains(part),
                "{format}: `{part}` in `{evidence}`"
            );
        }
        // The rule, in words.
        assert!(
            output.contains("Fan-in hub: The direct fan-in ranks in the top p percent"),
            "{format}"
        );
    }
}

/// Scenario: Thresholds are configuration.
#[test]
fn thresholds_are_configuration() {
    let dir = TempDir::with("star");
    let document = json_in(&dir, &["--fan-in-floor", "6"]);
    assert!(label_ids(row(&document, "h")).is_empty());
    assert_eq!(number(&document, "/analysis/thresholds/fanInFloor"), 6);
    assert_eq!(
        at(&document, "/analysis/thresholds"),
        &serde_json::json!({
            "topPercent": 5, "fanInFloor": 6, "fanOutFloor": 5, "transitFloor": 5,
            "potentialSpofFloor": 5, "separatedFloor": 5,
        })
    );
    assert_eq!(
        cells(&rendered(&dir, "table", &["--fan-in-floor", "6"]), "table")
            .iter()
            .filter(|row| row
                .first()
                .is_some_and(|cell| cell.starts_with("Fan-in floor:")))
            .map(|row| row.join(" "))
            .collect::<Vec<_>>(),
        ["Fan-in floor: 6"]
    );
    assert!(rendered(&dir, "md", &["--fan-in-floor", "6"]).contains("- **Fan-in floor:** 6\n"));

    // Every threshold is a flag, and every one is stated in every format.
    let all = [
        ("--top-percent", "Top percent (p)", "topPercent", "40"),
        ("--fan-in-floor", "Fan-in floor", "fanInFloor", "2"),
        ("--fan-out-floor", "Fan-out floor", "fanOutFloor", "3"),
        ("--transit-floor", "Transit floor", "transitFloor", "4"),
        (
            "--potential-spof-floor",
            "Potential SPOF floor",
            "potentialSpofFloor",
            "6",
        ),
        (
            "--separated-floor",
            "Separated floor (s)",
            "separatedFloor",
            "7",
        ),
    ];
    let arguments: Vec<&str> = all
        .iter()
        .flat_map(|(flag, _, _, value)| [*flag, *value])
        .collect();
    let document = json_in(&dir, &arguments);
    let markdown = rendered(&dir, "md", &arguments);
    for (_, name, field, value) in all {
        assert_eq!(
            number(&document, &format!("/analysis/thresholds/{field}")).to_string(),
            value
        );
        assert!(
            markdown.contains(&format!("- **{name}:** {value}\n")),
            "{name}"
        );
    }
    let refused = targets(&dir.data_dir(), &["--top-percent", "101"]);
    assert_eq!(refused.code, Some(2));
}

// ---------------------------------------------------------------------------------------
// Requirements: Excluded-type mask, Coupling projection U (what `target targets` states)
// ---------------------------------------------------------------------------------------

/// Scenario: Chain through a library is kept. What the output states: the excluded types,
/// the excluded count, and no row for a library.
#[test]
fn chain_through_a_library_is_kept() {
    let dir = TempDir::with("library-pass-through");
    let document = json_in(&dir, &[]);
    assert_eq!(
        at(&document, "/analysis/excludedTypes"),
        &serde_json::json!(["library"])
    );
    assert_eq!(number(&document, "/analysis/excludedCounts/library"), 3);
    assert_eq!(number(&document, "/data/excludedNodes"), 3);
    for masked in ["lib", "lib2", "extra-lib"] {
        assert!(!refs(&document).contains(&id(masked).as_str()), "{masked}");
    }
    assert_eq!(number(row(&document, "db"), "/blastRadius/count"), 2);
    assert_eq!(number(row(&document, "db"), "/fanIn/direct"), 0);
    assert_eq!(number(row(&document, "db"), "/fanIn/viaExcluded"), 2);
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &[]).replace(['`', '*'], "");
        assert!(output.contains("library (3 excluded)"), "{format}");
        assert!(
            !table_refs(&output, format).contains(&id("lib")),
            "{format}"
        );
    }
}

/// Scenario: Excluded list is configurable. What the output states.
#[test]
fn excluded_list_is_configurable() {
    let dir = TempDir::with("library-pass-through");
    let document = json_in(&dir, &["--exclude-type", ""]);
    assert_eq!(
        at(&document, "/analysis/excludedTypes"),
        &serde_json::json!([])
    );
    assert_eq!(number(&document, "/data/excludedNodes"), 0);
    assert!(refs(&document).contains(&id("lib").as_str()));
    assert_eq!(number(row(&document, "db"), "/blastRadius/count"), 3);
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--exclude-type", ""]);
        assert!(output.contains("no type was excluded"), "{format}");
    }
}

/// Scenario: Shared database is not an articulation point. What the output says: the blast
/// radius as an upper bound, and nothing about connectivity in the words of impact.
#[test]
fn shared_database_is_not_an_articulation_point() {
    let dir = TempDir::with("shared-database");
    let document = json_in(&dir, &["--separated-floor", "1"]);
    let db = row(&document, "db");
    assert_eq!(number(db, "/blastRadius/count"), 5);
    assert_eq!(string(db, "/blastRadius/qualifier"), UPPER_BOUND);
    assert!(!label_ids(db).contains(&"cluster-coupling"));
    for format in FORMATS {
        let output = rendered(&dir, format, &["--separated-floor", "1"]);
        for line in output.lines() {
            let line = line.to_lowercase();
            if line.contains("articulation")
                || line.contains("bridge")
                || line.contains("cluster coupling:")
            {
                for word in ["impact", "blast radius", "spof"] {
                    assert!(!line.contains(word), "{format}: `{line}`");
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// The command itself
// ---------------------------------------------------------------------------------------

/// The dependency edges that carry a label are listed apart, one row per pair, with their
/// class edge ids, in every format.
#[test]
fn labelled_dependency_edges_are_listed_apart() {
    let dir = TempDir::with("bridge");
    let document = json_in(&dir, &[]);
    let edges = items(&document, "/data/edges");
    assert_eq!(edges.len(), 1);
    assert_eq!(string(&edges[0], "/source"), id("l1"));
    assert_eq!(string(&edges[0], "/target"), id("r1"));
    assert_eq!(
        at(&edges[0], "/edgeIds"),
        &serde_json::json!(["component:default/l1 technical component:default/r1"])
    );
    assert_eq!(label_ids(&edges[0]), ["cluster-coupling", "transit-point"]);
    assert_eq!(number(&edges[0], "/betweenness/rank"), 1);
    assert_eq!(number(&document, "/data/populations/edges/size"), 15);
    assert_eq!(number(&document, "/data/populations/nodes/size"), 16);
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &[]);
        let rows = cells(&output, format);
        let edge = rows
            .iter()
            .find(|row| row.len() == 6 && row[0] == id("l1") && row[1] == id("r1"))
            .unwrap_or_else(|| panic!("{format}: the edge is listed"));
        assert_eq!(
            edge[2],
            "component:default/l1 technical component:default/r1"
        );
        assert_eq!(edge[4], "1");
        assert_eq!(edge[5], "Cluster coupling, Transit point");
        let plain = output.replace('`', "");
        assert!(
            plain.contains(
                "component:default/l1 requires component:default/r1, Cluster coupling: \
                 connectivity of the declared graph, direction dropped: separated 6, at \
                 least s = 5, pieces of 6 and 6"
            ),
            "{format}"
        );
        assert!(
            plain.contains("Transit point: transit of declared dependency chains"),
            "{format}"
        );
    }
}

/// The table and the Markdown show the first rows and say how many they leave out; the
/// JSON always holds every row.
#[test]
fn the_list_limit_cuts_rows_and_no_count() {
    let dir = TempDir::with("star");
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--list-limit", "3"]);
        assert_eq!(table_refs(&output, format).len(), 3, "{format}");
        assert!(
            output.contains("7 more targets not shown (10 in total)"),
            "{format}"
        );
        assert_eq!(
            table_refs(&rendered(&dir, format, &["--list-limit", "0"]), format).len(),
            10
        );
    }
    let document = json_in(&dir, &["--list-limit", "3"]);
    assert_eq!(refs(&document).len(), 10);
}

/// In Markdown, what is read from the catalog is a code span.
#[test]
fn catalog_text_is_a_code_span_in_markdown() {
    let dir = TempDir::with("relation-edge-cases");
    let output = rendered(&dir, "md", &[]);
    let rows: Vec<&str> = output
        .lines()
        .filter(|line| line.starts_with("| `component:default/"))
        .collect();
    assert!(!rows.is_empty());
    for row in rows {
        let cells: Vec<&str> = row.split(" | ").collect();
        assert!(
            cells[0].starts_with("| `") && cells[0].ends_with('`'),
            "{row}"
        );
        assert!(
            cells[1].starts_with('`') && cells[1].ends_with('`'),
            "{row}"
        );
    }
    // The title with Markdown syntax of this fixture is in the JSON as text, and in no
    // table.
    let document = json_in(&dir, &[]);
    let title = string(row(&document, "ui-kit"), "/title");
    assert!(title.contains('['));
    assert!(!output.contains(title));
}

/// A snapshot that cannot be read: one line on standard error, no output, status 1.
#[test]
fn an_unknown_snapshot_fails_without_a_report() {
    let dir = TempDir::with("star");
    let unknown = "ab".repeat(32);
    let run = targets(&dir.data_dir(), &["--snapshot", &unknown]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.stdout, "");
    assert_eq!(run.stderr.lines().count(), 1, "{}", run.stderr);
    assert!(
        run.stderr
            .starts_with("error: targets failed, no report was made: "),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("panicked"));
}
