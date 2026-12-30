//! `target coverage`, run as a user runs it: every scenario of spec `catalog-coverage`, one
//! test per scenario, named after it, and the selection scenarios of spec
//! `snapshot-management`, which need a command that reads a snapshot.
//!
//! Every test ingests a fixture from its files into a data directory of its own, then
//! starts the binary. The JSON format is the document the two others are rendered from:
//! most scenarios are read there, and the first test holds the table and the Markdown to
//! the same counts.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use target_cli::store::SnapshotStore;
use target_core::model::SnapshotId;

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
        let path = std::env::temp_dir().join(format!(
            "target-coverage-test-{}-{serial}",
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

    /// Checks a failure: status 1, no report, and one line on standard error that is a
    /// message, not a panic.
    fn failure(&self) -> &str {
        assert_eq!(self.code, Some(1), "stdout: {}", self.stdout);
        assert_eq!(self.stdout, "");
        assert_eq!(self.stderr.lines().count(), 1, "{}", self.stderr);
        assert!(self.stderr.starts_with("error: "), "{}", self.stderr);
        assert!(!self.stderr.contains("panicked"), "{}", self.stderr);
        &self.stderr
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

/// Ingests a fixture from its directory and gives the id of its snapshot.
fn ingest(data_dir: &Path, fixture: &str) -> SnapshotId {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage")
        .join(fixture);
    let output = target()
        .arg("ingest")
        .arg("--from-file")
        .arg(path)
        .arg("--data-dir")
        .arg(data_dir)
        .output()
        .expect("the binary runs");
    let run = Run::of(output);
    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    run.stdout
        .lines()
        .next()
        .and_then(|first| first.strip_prefix("snapshot "))
        .expect("the first line is `snapshot <id>`")
        .parse()
        .expect("a snapshot id")
}

/// `target coverage --data-dir <data_dir> <arguments>`.
fn coverage(data_dir: &Path, arguments: &[&str]) -> Run {
    let output = target()
        .arg("coverage")
        .arg("--data-dir")
        .arg(data_dir)
        .args(arguments)
        .output()
        .expect("the binary runs");
    Run::of(output)
}

/// The report of a fixture in one format, with the default configuration.
fn rendered(fixture: &str, format: &str) -> String {
    let dir = TempDir::with(fixture);
    coverage(&dir.data_dir(), &["--format", format])
        .report()
        .to_owned()
}

/// The JSON report of a fixture, with the given extra arguments.
fn json_with(fixture: &str, arguments: &[&str]) -> Value {
    let dir = TempDir::with(fixture);
    let mut all = vec!["--format", "json"];
    all.extend_from_slice(arguments);
    let run = coverage(&dir.data_dir(), &all);
    serde_json::from_str(run.report()).expect("the report is JSON")
}

/// The JSON report of a fixture, with the default configuration.
fn json(fixture: &str) -> Value {
    json_with(fixture, &[])
}

fn at<'a>(value: &'a Value, pointer: &str) -> &'a Value {
    value
        .pointer(pointer)
        .unwrap_or_else(|| panic!("the report has no `{pointer}`"))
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

/// The refs of a list of entities, after checking that its count is its length and that it
/// is ordered by ref.
fn refs<'a>(report: &'a Value, pointer: &str) -> Vec<&'a str> {
    let list = at(report, pointer);
    let refs: Vec<&str> = items(list, "/entities")
        .iter()
        .map(|entity| string(entity, "/ref"))
        .collect();
    assert_eq!(number(list, "/count"), refs.len() as u64, "{pointer}");
    assert!(refs.windows(2).all(|pair| pair[0] < pair[1]), "{pointer}");
    refs
}

fn component(name: &str) -> String {
    format!("component:default/{name}")
}

/// The findings of one kind: its count, and subject and detail of each.
fn findings<'a>(report: &'a Value, kind: &str) -> (u64, Vec<(&'a str, &'a str)>) {
    let found = items(report, "/data/findings")
        .iter()
        .find(|item| string(item, "/kind") == kind)
        .unwrap_or_else(|| panic!("the report has no finding kind `{kind}`"));
    let entries: Vec<(&str, &str)> = items(found, "/findings")
        .iter()
        .map(|entry| (string(entry, "/subject"), string(entry, "/detail")))
        .collect();
    assert_eq!(number(found, "/count"), entries.len() as u64);
    (number(found, "/count"), entries)
}

/// The rows of a rendered report: every line cut into cells, the marks of Markdown removed.
/// A table row gives its cells; any other line gives one cell.
fn rows(rendered: &str, format: &str) -> Vec<Vec<String>> {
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

/// Whether a rendered report holds a row that starts with these cells.
fn has_row(rows: &[Vec<String>], expected: &[String]) -> bool {
    rows.iter().any(|row| row.starts_with(expected))
}

/// The words of an output, in lower case.
fn words(output: &str) -> BTreeSet<String> {
    output
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

// ---------------------------------------------------------------------------------------
// Requirement: Coverage command renders one report in three formats
// ---------------------------------------------------------------------------------------

/// Scenario: Same counts in every format.
#[test]
fn same_counts_in_every_format() {
    let dir = TempDir::with("shared-database");
    let report: Value =
        serde_json::from_str(coverage(&dir.data_dir(), &["--format", "json"]).report())
            .expect("the report is JSON");
    let data = at(&report, "/data");

    // What the JSON document says, as the rows the two other formats must show.
    let mut expected: Vec<Vec<String>> = Vec::new();
    let mut row = |cells: &[&dyn ToString]| {
        expected.push(cells.iter().map(|cell| cell.to_string()).collect());
    };
    for kind in items(data, "/entities/kinds") {
        row(&[
            &string(kind, "/kind"),
            &number(kind, "/declared"),
            &number(kind, "/inSnapshot"),
        ]);
    }
    for family in ["componentTypes", "apiTypes", "resourceTypes"] {
        for row_of_type in items(data, &format!("/entities/{family}")) {
            row(&[
                &string(row_of_type, "/type"),
                &number(row_of_type, "/count"),
            ]);
        }
    }
    let edges = at(data, "/dependencyEdges");
    row(&[
        &"Components in scope (type not excluded)",
        &number(edges, "/componentsInScope"),
    ]);
    for (label, share) in [
        (
            "Components with at least one outgoing dependency edge",
            "withOutgoing",
        ),
        (
            "Components with at least one incoming dependency edge",
            "withIncoming",
        ),
    ] {
        let share = at(edges, &format!("/{share}"));
        assert_eq!(number(share, "/of"), number(edges, "/componentsInScope"));
        row(&[
            &label,
            &format!(
                "{} of {} ({}.{}%)",
                number(share, "/count"),
                number(share, "/of"),
                number(share, "/count") * 1000 / number(share, "/of") / 10,
                number(share, "/count") * 1000 / number(share, "/of") % 10,
            ),
        ]);
    }
    for (label, list) in [
        (
            "Components with no dependency edge",
            "componentsWithoutEdge",
        ),
        ("Resources with no dependency edge", "resourcesWithoutEdge"),
        ("Resources nobody depends on", "resourcesWithoutDependent"),
    ] {
        let total = number(edges, &format!("/{list}/count"));
        row(&[&label, &total]);
        row(&[&format!("{label} ({total})")]);
    }
    for (label, pointer) in [
        ("APIs declared with no provider", "/apis/withoutProvider"),
        ("APIs declared with no consumer", "/apis/withoutConsumer"),
        (
            "APIs declared with several providers",
            "/apis/withSeveralProviders",
        ),
        (
            "APIs whose definition is neither parsed nor partial",
            "/apis/definitions/notUsable",
        ),
        ("Entities that declare no owner", "/attributes/withoutOwner"),
        (
            "Components, APIs and resources that declare no system",
            "/attributes/withoutSystem",
        ),
    ] {
        row(&[&format!(
            "{label} ({})",
            number(data, &format!("{pointer}/count"))
        )]);
    }
    for table in ["byStatus", "byFormat"] {
        for named in items(data, &format!("/apis/definitions/{table}")) {
            row(&[&string(named, "/name"), &number(named, "/count")]);
        }
    }
    for relation in items(data, "/relations/stored") {
        row(&[
            &string(relation, "/type"),
            &string(relation, "/class"),
            &number(relation, "/count"),
        ]);
    }
    for kind in items(data, "/findings") {
        row(&[&string(kind, "/kind"), &number(kind, "/count")]);
        if number(kind, "/count") > 0 {
            row(&[&format!(
                "Findings of kind {} ({})",
                string(kind, "/kind"),
                number(kind, "/count")
            )]);
        }
    }
    for excluded in items(data, "/typeFilter") {
        row(&[&string(excluded, "/type"), &number(excluded, "/count")]);
        row(&[&format!(
            "Components excluded by type {} ({})",
            string(excluded, "/type"),
            number(excluded, "/count")
        )]);
    }
    // Every count of every group, per owner and per system.
    let measures = items(data, "/breakdown/measures");
    let mut group_rows = 0;
    for (dimension, none) in [
        ("byOwner", "(no owner declared)"),
        ("bySystem", "(no system declared)"),
    ] {
        for group in items(data, &format!("/breakdown/{dimension}")) {
            let name = group["ref"].as_str().unwrap_or(none);
            for measure in measures {
                let id = string(measure, "/id");
                let value = group["counts"][id].as_u64().unwrap_or(0);
                let label = match measure["qualifier"].as_str() {
                    Some(qualifier) => format!("{} {qualifier}", string(measure, "/label")),
                    None => string(measure, "/label").to_owned(),
                };
                let cell = match measure["shareOf"].as_str() {
                    Some(denominator) => {
                        let of = group["counts"][denominator].as_u64().unwrap_or(0);
                        if of == 0 {
                            continue;
                        }
                        format!("{value} of {of}")
                    }
                    None if value == 0 => continue,
                    None => value.to_string(),
                };
                row(&[&name, &label, &cell]);
                group_rows += 1;
            }
        }
    }
    assert!(expected.len() > 150, "{}", expected.len());
    assert!(group_rows > 100, "{group_rows}");

    for format in ["table", "md"] {
        let rendered = coverage(&dir.data_dir(), &["--format", format])
            .report()
            .to_owned();
        let rows = rows(&rendered, format);
        for expected in &expected {
            assert!(
                has_row(&rows, expected),
                "{format}: no row {expected:?} in\n{rendered}"
            );
        }
        // And no group row the JSON document does not hold.
        let shown = rows
            .iter()
            .filter(|row| {
                row.len() == 3
                    && (row[0].starts_with("group:")
                        || row[0].starts_with("system:")
                        || row[0].starts_with("(no "))
            })
            .count();
        assert_eq!(shown, group_rows, "{format}");
    }
}

/// The acceptance of the task: on `shared-database` the report lists the dangling relation,
/// the two-provider API and the excluded library, in every format.
#[test]
fn shared_database_lists_the_dangling_relation_the_two_provider_api_and_the_excluded_library() {
    let dir = TempDir::with("shared-database");
    let report: Value =
        serde_json::from_str(coverage(&dir.data_dir(), &["--format", "json"]).report())
            .expect("the report is JSON");
    let (count, dangling) = findings(&report, "dangling");
    assert_eq!(count, 1);
    assert_eq!(dangling[0].0, component("extra-svc"));
    assert!(dangling[0].1.contains("component:default/extra-missing"));
    let several = items(&report, "/data/apis/withSeveralProviders/apis");
    assert_eq!(several.len(), 1);
    assert_eq!(string(&several[0], "/ref"), "api:default/extra-api");
    assert_eq!(
        several[0]["providers"],
        serde_json::json!([component("extra-p1"), component("extra-p2")])
    );
    assert_eq!(
        refs(&report, "/data/typeFilter/0"),
        [component("extra-lib")]
    );
    assert_eq!(string(&report, "/data/typeFilter/0/type"), "library");

    for format in ["table", "md"] {
        let rendered = coverage(&dir.data_dir(), &["--format", format])
            .report()
            .replace('`', "");
        for expected in [
            "component:default/extra-svc: dependsOn component:default/extra-missing: no such entity in the catalog; the target may have failed catalog processing",
            "api:default/extra-api, declared providers: component:default/extra-p1, component:default/extra-p2",
            "Components excluded by type library (1)",
            "- component:default/extra-lib",
        ] {
            assert!(
                rendered.contains(expected),
                "{format}: {expected}\n{rendered}"
            );
        }
    }
}

/// Scenario: Unknown format.
#[test]
fn unknown_format() {
    let dir = TempDir::with("star");
    let run = coverage(&dir.data_dir(), &["--format", "xml"]);
    assert_eq!(run.code, Some(2), "{}", run.stderr);
    assert_eq!(run.stdout, "", "no report is printed");
    assert!(run.stderr.contains("xml"), "{}", run.stderr);
}

// ---------------------------------------------------------------------------------------
// Requirement: Coverage states its snapshot and analysis configuration
// ---------------------------------------------------------------------------------------

/// Scenario: Two runs are identical.
#[test]
fn two_runs_are_identical() {
    let dir = TempDir::with("bridge");
    for format in FORMATS {
        let first = coverage(&dir.data_dir(), &["--format", format]);
        let second = coverage(&dir.data_dir(), &["--format", format]);
        assert!(!first.report().is_empty());
        assert_eq!(first.report(), second.report(), "{format}");
    }
    // The same snapshot ingested again, later and elsewhere: the same bytes but for the
    // time the snapshot file itself records.
    let other = TempDir::with("bridge");
    let strip = |report: &str| -> String {
        report
            .lines()
            .filter(|line| !line.contains("firstIngestedAt"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(
        strip(coverage(&dir.data_dir(), &["--format", "json"]).report()),
        strip(coverage(&other.data_dir(), &["--format", "json"]).report())
    );
    // An ingest of the unchanged catalog moves the last-seen time and not the report.
    let before = coverage(&dir.data_dir(), &["--format", "json"]);
    ingest(&dir.data_dir(), "bridge");
    let after = coverage(&dir.data_dir(), &["--format", "json"]);
    assert_eq!(before.report(), after.report());
}

/// Scenario: Header names the filter.
#[test]
fn header_names_the_filter() {
    let dir = TempDir::new();
    let id = ingest(&dir.data_dir(), "star");
    let run = coverage(&dir.data_dir(), &["--format", "md"]);
    let rendered = run.report();
    let header: Vec<&str> = rendered.lines().take(12).collect();
    assert!(
        header.contains(&format!("- **Snapshot:** `{id}`").as_str()),
        "{rendered}"
    );
    assert!(
        header.contains(&format!("- **Tool version:** {}", target_core::TOOL_VERSION).as_str()),
        "{rendered}"
    );
    assert!(
        header.contains(&"- **Excluded component types:** `library` (1 excluded)"),
        "{rendered}"
    );

    // The two other formats state the same.
    let table = coverage(&dir.data_dir(), &[]);
    let table = table.report();
    assert!(
        table.contains(&format!("Snapshot:                         {id}")),
        "{table}"
    );
    assert!(table.contains("Excluded component types:         library (1 excluded)"));
    let report: Value =
        serde_json::from_str(coverage(&dir.data_dir(), &["--format", "json"]).report())
            .expect("the report is JSON");
    assert_eq!(string(&report, "/snapshot/id"), id.as_str());
    assert_eq!(string(&report, "/toolVersion"), target_core::TOOL_VERSION);
    // The whole `analysis` member: the type filter, and the thresholds and the platform
    // entities, which coverage does not read and states all the same, so that the member is
    // the same object in every report of one snapshot (spec `http-api`, "Response
    // envelope").
    assert_eq!(
        report["analysis"],
        serde_json::json!({
            "excludedTypes": ["library"],
            "excludedCounts": {"library": 1},
            "thresholds": {
                "topPercent": 5,
                "fanInFloor": 5,
                "fanOutFloor": 5,
                "transitFloor": 5,
                "potentialSpofFloor": 5,
                "separatedFloor": 5
            },
            "platformEntities": []
        })
    );
    let targets: Value = serde_json::from_str(
        &String::from_utf8(
            target()
                .args(["targets", "--format", "json", "--data-dir"])
                .arg(dir.data_dir())
                .output()
                .expect("the binary runs")
                .stdout,
        )
        .expect("UTF-8"),
    )
    .expect("the targets are JSON");
    assert_eq!(report["analysis"], targets["analysis"]);
    assert_eq!(report["snapshot"], targets["snapshot"]);
}

// ---------------------------------------------------------------------------------------
// Requirement: Entity counts by kind and component type
// ---------------------------------------------------------------------------------------

/// Scenario: Every component type is listed.
/// A snapshot is written once: it keeps the source of the first ingest that produced its
/// content. A later ingest of the same content from another source leaves the file
/// untouched, so the report says "first read from", never where the latest ingest read.
#[test]
fn the_source_is_the_one_of_the_first_ingest() {
    let dir = TempDir::new();
    let id = ingest(&dir.data_dir(), "star");
    // The same content again, over HTTP this time.
    let catalog = common::MockCatalog::start(common::MockConfig::serving(
        common::fixture_entities("star"),
    ));
    let output = target()
        .arg("ingest")
        .args(["--catalog-url", &catalog.url()])
        .arg("--data-dir")
        .arg(dir.data_dir())
        .env("TARGET_CATALOG_TOKEN", "a-token-of-the-test")
        .output()
        .expect("the binary runs");
    let again = Run::of(output);
    assert_eq!(again.code, Some(0), "stderr: {}", again.stderr);
    assert!(again.stdout.starts_with(&format!("snapshot {id}\n")));
    assert!(again.stdout.contains("status: already stored"));

    let markdown = coverage(&dir.data_dir(), &["--format", "md"]);
    let markdown = markdown.report();
    assert!(
        markdown.contains("- **Snapshot first read from:** `file`"),
        "{markdown}"
    );
    assert!(!markdown.contains(&catalog.url()), "{markdown}");
    let table = coverage(&dir.data_dir(), &[]);
    let table = table.report();
    let line = table
        .lines()
        .find(|line| line.starts_with("Snapshot first read from:"))
        .unwrap_or_else(|| panic!("{table}"));
    assert!(line.ends_with(" file"), "{line}");
    assert_eq!(
        string(&json_of(&dir), "/snapshot/catalogUrl"),
        "file",
        "the JSON holds the same source"
    );
}

/// The JSON report of a data directory.
fn json_of(dir: &TempDir) -> Value {
    serde_json::from_str(coverage(&dir.data_dir(), &["--format", "json"]).report())
        .expect("the output is JSON")
}

#[test]
fn every_component_type_is_listed() {
    let report = json("library-pass-through");
    let types: Vec<(&str, u64)> = items(&report, "/data/entities/componentTypes")
        .iter()
        .map(|row| (string(row, "/type"), number(row, "/count")))
        .collect();
    assert_eq!(types.len(), 2, "{types:?}");
    assert_eq!(types[0].0, "library");
    assert_eq!(types[1].0, "service");
    let components = items(&report, "/data/entities/kinds")
        .iter()
        .find(|kind| string(kind, "/kind") == "component")
        .expect("a row for components");
    assert_eq!(
        types.iter().map(|(_, count)| count).sum::<u64>(),
        number(components, "/declared")
    );
    assert_eq!(
        number(components, "/declared"),
        number(components, "/inSnapshot")
    );
    // APIs and resources are counted the same way.
    let resources: u64 = items(&report, "/data/entities/resourceTypes")
        .iter()
        .map(|row| number(row, "/count"))
        .sum();
    assert_eq!(resources, 1);
    assert_eq!(string(&report, "/data/entities/apiTypes/0/type"), "openapi");
}

/// Scenario: Ignored kind is counted.
#[test]
fn ignored_kind_is_counted() {
    let dir = TempDir::with("relation-edge-cases");
    let report: Value =
        serde_json::from_str(coverage(&dir.data_dir(), &["--format", "json"]).report())
            .expect("the report is JSON");
    let location = items(&report, "/data/entities/kinds")
        .iter()
        .find(|kind| string(kind, "/kind") == "location")
        .expect("a row for the kind that is not ingested");
    assert_eq!(
        location,
        &serde_json::json!({"kind": "location", "declared": 1, "inSnapshot": 0, "ingested": false})
    );
    assert_eq!(number(&report, "/data/entities/declared"), 17);
    assert_eq!(number(&report, "/data/entities/inSnapshot"), 16);
    for format in ["table", "md"] {
        let rendered = coverage(&dir.data_dir(), &["--format", format])
            .report()
            .to_owned();
        let expected: Vec<String> = ["location", "1", "0", "not ingested, counted only"]
            .map(str::to_owned)
            .to_vec();
        assert!(has_row(&rows(&rendered, format), &expected), "{rendered}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Share of components with declared dependency edges
// ---------------------------------------------------------------------------------------

/// Scenario: Chain ends.
#[test]
fn chain_ends() {
    let report = json("linear-chain");
    let edges = at(&report, "/data/dependencyEdges");
    let outgoing = refs(edges, "/withOutgoing");
    let incoming = refs(edges, "/withIncoming");
    assert!(outgoing.contains(&component("a").as_str()));
    assert!(!incoming.contains(&component("a").as_str()));
    assert!(incoming.contains(&component("d").as_str()));
    assert!(!outgoing.contains(&component("d").as_str()));

    assert_eq!(outgoing, [component("a"), component("b"), component("c")]);
    assert_eq!(
        (
            number(edges, "/withOutgoing/count"),
            number(edges, "/withOutgoing/of")
        ),
        (3, 7)
    );
    assert_eq!(
        incoming,
        [
            component("b"),
            component("c"),
            component("d"),
            component("extra-p1"),
            component("extra-p2")
        ]
    );
    assert_eq!(
        (
            number(edges, "/withIncoming/count"),
            number(edges, "/withIncoming/of")
        ),
        (5, 7)
    );
    // `extra-lib` is left out of both and counted under the type filter.
    assert_eq!(number(edges, "/componentsInScope"), 7);
    assert_eq!(
        refs(&report, "/data/typeFilter/0"),
        [component("extra-lib")]
    );
    assert!(!refs(edges, "/componentsWithoutEdge").contains(&component("extra-lib").as_str()));
}

/// Scenario: Stored edges count, self-relations do not.
#[test]
fn stored_edges_count_self_relations_do_not() {
    let report = json("self-consumption");
    let edges = at(&report, "/data/dependencyEdges");
    assert!(refs(edges, "/withOutgoing").contains(&component("svc").as_str()));
    assert!(refs(edges, "/withIncoming").contains(&component("svc").as_str()));

    let report = json("relation-edge-cases");
    let edges = at(&report, "/data/dependencyEdges");
    assert!(!refs(edges, "/withOutgoing").contains(&component("loop").as_str()));
    assert!(!refs(edges, "/withIncoming").contains(&component("loop").as_str()));
    assert!(refs(edges, "/componentsWithoutEdge").contains(&component("loop").as_str()));
}

/// Scenario: No component in scope.
#[test]
fn no_component_in_scope() {
    let dir = TempDir::with("star");
    let filter = ["--exclude-type", "library", "--exclude-type", "service"];
    let mut arguments = vec!["--format", "json"];
    arguments.extend_from_slice(&filter);
    let report: Value = serde_json::from_str(coverage(&dir.data_dir(), &arguments).report())
        .expect("the report is JSON");
    let edges = at(&report, "/data/dependencyEdges");
    assert_eq!(number(edges, "/componentsInScope"), 0);
    for share in ["/withOutgoing", "/withIncoming"] {
        let share = at(edges, share);
        assert_eq!(share["applicable"], Value::Bool(false));
        assert_eq!((number(share, "/count"), number(share, "/of")), (0, 0));
    }
    assert_eq!(
        report["analysis"]["excludedTypes"],
        serde_json::json!(["library", "service"])
    );

    for format in ["table", "md"] {
        let mut arguments = vec!["--format", format];
        arguments.extend_from_slice(&filter);
        let rendered = coverage(&dir.data_dir(), &arguments).report().to_owned();
        let rows = rows(&rendered, format);
        for label in [
            "Components with at least one outgoing dependency edge",
            "Components with at least one incoming dependency edge",
        ] {
            let expected = vec![
                label.to_owned(),
                "not applicable (no component in scope)".to_owned(),
            ];
            assert!(has_row(&rows, &expected), "{format}: {rendered}");
        }
        assert!(!rendered.contains('%'), "{format}: {rendered}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Entities without any dependency edge are listed
// ---------------------------------------------------------------------------------------

/// Scenario: Owned but isolated component.
#[test]
fn owned_but_isolated_component() {
    let report = json("disconnected");
    let isolated = refs(&report, "/data/dependencyEdges/componentsWithoutEdge");
    assert_eq!(isolated, [component("extra-svc"), component("solo")]);
    // `solo` has an owner and a system: neither is a dependency edge.
    for list in [
        "/data/attributes/withoutOwner",
        "/data/attributes/withoutSystem",
    ] {
        assert!(!refs(&report, list).contains(&component("solo").as_str()));
    }
}

/// Scenario: Shared database is depended on.
#[test]
fn shared_database_is_depended_on() {
    let report = json("shared-database");
    let nobody = refs(&report, "/data/dependencyEdges/resourcesWithoutDependent");
    assert!(!nobody.contains(&"resource:default/db"), "{nobody:?}");
    assert!(refs(&report, "/data/dependencyEdges/resourcesWithoutEdge").is_empty());
}

// ---------------------------------------------------------------------------------------
// Requirement: API gaps are reported by kind of gap
// ---------------------------------------------------------------------------------------

/// Scenario: Multi-provider API is found.
#[test]
fn multi_provider_api_is_found() {
    let dir = TempDir::with("multi-path");
    let run = coverage(&dir.data_dir(), &["--format", "json"]);
    let report: Value = serde_json::from_str(run.report()).expect("the report is JSON");
    let several = at(&report, "/data/apis/withSeveralProviders");
    assert_eq!(number(several, "/count"), 1);
    assert_eq!(string(several, "/apis/0/ref"), "api:default/extra-api");
    assert_eq!(
        several["apis"][0]["providers"],
        serde_json::json!([component("extra-p1"), component("extra-p2")])
    );
    assert!(refs(&report, "/data/apis/withoutConsumer").contains(&"api:default/extra-api"));

    for format in FORMATS {
        let rendered = coverage(&dir.data_dir(), &["--format", format])
            .report()
            .to_lowercase();
        for word in ["redundant", "redundancy", "alternative", "fallback"] {
            assert!(!rendered.contains(word), "{format}: {word}");
        }
        if format != "json" {
            assert!(rendered.contains("apis declared with several providers (1)"));
            assert!(rendered.contains("ambiguous"), "{format}: {rendered}");
        }
    }
}

/// Scenario: API nobody provides.
#[test]
fn api_nobody_provides() {
    let report = json("relation-edge-cases");
    let api = "api:default/payments-api";
    assert!(refs(&report, "/data/apis/withoutProvider").contains(&api));
    assert!(!refs(&report, "/data/apis/withoutConsumer").contains(&api));
}

// ---------------------------------------------------------------------------------------
// Requirement: API definitions are broken down by parse status
// ---------------------------------------------------------------------------------------

/// Scenario: One row per status.
#[test]
fn one_row_per_status() {
    let report = json("api-definitions");
    let statuses: Vec<(&str, u64)> = items(&report, "/data/apis/definitions/byStatus")
        .iter()
        .map(|row| (string(row, "/name"), number(row, "/count")))
        .collect();
    assert_eq!(statuses.len(), 8, "{statuses:?}");
    assert!(
        statuses.iter().all(|(_, count)| *count >= 1),
        "{statuses:?}"
    );
    assert_eq!(
        statuses.iter().map(|(_, count)| count).sum::<u64>(),
        number(&report, "/data/apis/count")
    );
    assert_eq!(number(&report, "/data/apis/count"), 15);

    let not_usable = items(&report, "/data/apis/definitions/notUsable/apis");
    let bomb = not_usable
        .iter()
        .find(|api| string(api, "/ref") == "api:default/limit-alias-bomb")
        .expect("the alias bomb is listed");
    assert_eq!(string(bomb, "/status"), "limit-exceeded");
    assert!(!string(bomb, "/reason").is_empty());
    // Listed: every status but `parsed` and `partial`, each with its recorded reason.
    let unusable: u64 = statuses
        .iter()
        .filter(|(name, _)| !["parsed", "partial"].contains(name))
        .map(|(_, count)| count)
        .sum();
    assert_eq!(not_usable.len() as u64, unusable);
    assert!(
        not_usable
            .iter()
            .all(|api| !string(api, "/reason").is_empty())
    );
    // And per detected format.
    let formats: u64 = items(&report, "/data/apis/definitions/byFormat")
        .iter()
        .map(|row| number(row, "/count"))
        .sum();
    assert_eq!(formats, 15);
}

// ---------------------------------------------------------------------------------------
// Requirement: Relation table counts every declared relation type by class
// ---------------------------------------------------------------------------------------

/// Scenario: Custom relation type.
#[test]
fn custom_relation_type() {
    let dir = TempDir::with("relation-edge-cases");
    let report: Value =
        serde_json::from_str(coverage(&dir.data_dir(), &["--format", "json"]).report())
            .expect("the report is JSON");
    let stored = items(&report, "/data/relations/stored");
    let unknown: Vec<(&str, u64)> = stored
        .iter()
        .filter(|row| string(row, "/class") == "unknown")
        .map(|row| (string(row, "/type"), number(row, "/count")))
        .collect();
    assert_eq!(unknown, [("observes", 1)]);
    assert!(stored.iter().all(|row| string(row, "/type") != "memberOf"));
    assert!(items(&report, "/data/relations/organisation").contains(&Value::from("memberOf")));
    // Every declared relation type has its class and its count.
    assert!(stored.iter().any(|row| {
        string(row, "/type") == "dependsOn"
            && string(row, "/class") == "infrastructure"
            && number(row, "/count") == 2
    }));

    for format in ["table", "md"] {
        let rendered = coverage(&dir.data_dir(), &["--format", format])
            .report()
            .to_owned();
        let rows = rows(&rendered, format);
        let row = |cells: [&str; 3]| cells.map(str::to_owned).to_vec();
        assert!(
            has_row(&rows, &row(["observes", "unknown", "1"])),
            "{rendered}"
        );
        assert!(
            has_row(
                &rows,
                &row(["memberOf", "organisation", "recognized, not stored"])
            ),
            "{rendered}"
        );
        assert!(rendered.contains("Relation types of class unknown (1)"));
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Findings are reported by kind with their subjects
// ---------------------------------------------------------------------------------------

/// Scenario: Dangling relation is found.
#[test]
fn dangling_relation_is_found() {
    let dir = TempDir::with("cycle");
    let report: Value =
        serde_json::from_str(coverage(&dir.data_dir(), &["--format", "json"]).report())
            .expect("the report is JSON");
    let (count, dangling) = findings(&report, "dangling");
    assert_eq!(count, 1);
    let (subject, detail) = dangling[0];
    assert_eq!(subject, component("extra-svc"));
    assert!(
        detail.starts_with("dependsOn component:default/extra-missing"),
        "{detail}"
    );
    assert!(
        detail.contains("the target may have failed catalog processing"),
        "{detail}"
    );

    // Every kind the spec names is shown, with zero when the snapshot records none.
    let kinds: Vec<(&str, u64)> = items(&report, "/data/findings")
        .iter()
        .map(|kind| (string(kind, "/kind"), number(kind, "/count")))
        .collect();
    for kind in [
        "dangling",
        "unknown-relation",
        "undecodable-entity",
        "self-relation",
        "self-consumption",
        "multi-provider-api",
        "dependsOn-api",
        "dependsOn-non-dependency-target",
        "relation-target-kind-mismatch",
    ] {
        let expected = u64::from(["dangling", "multi-provider-api"].contains(&kind));
        assert!(kinds.contains(&(kind, expected)), "{kind}: {kinds:?}");
    }

    for format in ["table", "md"] {
        let rendered = coverage(&dir.data_dir(), &["--format", format])
            .report()
            .replace('`', "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            rendered.contains("Findings of kind dangling (1)"),
            "{rendered}"
        );
        assert!(
            rendered
                .contains("component:default/extra-svc: dependsOn component:default/extra-missing"),
            "{rendered}"
        );
        assert!(rendered.contains("The target may have failed catalog processing."));
    }
}

/// Scenario: Self-consumption is reported.
#[test]
fn self_consumption_is_reported() {
    let report = json("self-consumption");
    let (_, entries) = findings(&report, "self-consumption");
    let of = |subject: &str| -> Vec<&str> {
        entries
            .iter()
            .filter(|(found, _)| *found == component(subject))
            .map(|(_, detail)| *detail)
            .collect()
    };
    for sole in ["svc", "dep-svc"] {
        let details = of(sole);
        assert_eq!(details.len(), 1, "{sole}: {entries:?}");
        assert!(details[0].contains("sole provider"), "{details:?}");
    }
    let several = of("p1");
    assert_eq!(several.len(), 1, "{entries:?}");
    assert!(
        several[0].contains("one of several providers"),
        "{several:?}"
    );
    assert!(several[0].contains("api:default/pair-api"), "{several:?}");
}

/// Scenario: Relation toward the wrong kind is reported.
#[test]
fn relation_toward_the_wrong_kind_is_reported() {
    let report = json("relation-edge-cases");
    let (count, entries) = findings(&report, "relation-target-kind-mismatch");
    assert!(count >= 1);
    assert!(
        entries.iter().any(|(subject, detail)| {
            *subject == component("wrong-consumer")
                && detail.contains("consumesApi")
                && detail.contains("kind component")
        }),
        "{entries:?}"
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Entities without owner or system are listed
// ---------------------------------------------------------------------------------------

/// Scenario: Component outside any system.
#[test]
fn component_outside_any_system() {
    let report = json("relation-edge-cases");
    let solo = component("solo-owned");
    assert!(refs(&report, "/data/attributes/withoutSystem").contains(&solo.as_str()));
    assert!(!refs(&report, "/data/attributes/withoutOwner").contains(&solo.as_str()));
}

// ---------------------------------------------------------------------------------------
// Requirement: Type filter exclusions are stated
// ---------------------------------------------------------------------------------------

/// Scenario: Excluded library is found.
#[test]
fn excluded_library_is_found() {
    let report = json("library-pass-through");
    // Every library component of the fixture, read from its entity file.
    let mut libraries: Vec<String> = fixture_entities("library-pass-through")
        .iter()
        .filter(|entity| entity["kind"] == "Component" && entity["spec"]["type"] == "library")
        .map(|entity| component(entity["metadata"]["name"].as_str().expect("a name")))
        .collect();
    libraries.sort_unstable();
    assert_eq!(libraries.len(), 3);

    let filter = items(&report, "/data/typeFilter");
    assert_eq!(filter.len(), 1);
    assert_eq!(string(&filter[0], "/type"), "library");
    assert_eq!(refs(&report, "/data/typeFilter/0"), libraries);
    assert_eq!(report["analysis"]["excludedCounts"]["library"], 3);

    // A configured type that matches no component is shown with a count of zero.
    let report = json_with(
        "library-pass-through",
        &["--exclude-type", "website,library"],
    );
    let filter: Vec<(&str, u64)> = items(&report, "/data/typeFilter")
        .iter()
        .map(|row| (string(row, "/type"), number(row, "/count")))
        .collect();
    assert_eq!(filter, [("library", 3), ("website", 0)]);
}

/// Scenario: Near match is not excluded.
#[test]
fn near_match_is_not_excluded() {
    let report = json("relation-edge-cases");
    for excluded in items(&report, "/data/typeFilter") {
        assert_eq!(number(excluded, "/count"), 0);
        assert!(items(excluded, "/entities").is_empty());
    }
    let types = items(&report, "/data/entities/componentTypes");
    assert!(
        types.contains(&serde_json::json!({"type": "web-library", "count": 1, "excluded": false})),
        "{types:?}"
    );
    // It is in scope: it is listed with the components that have no dependency edge.
    assert!(
        refs(&report, "/data/dependencyEdges/componentsWithoutEdge")
            .contains(&component("ui-kit").as_str())
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Every measure is broken down by owner and by system
// ---------------------------------------------------------------------------------------

/// Scenario: Breakdown adds up.
#[test]
fn breakdown_adds_up() {
    let report = json("bridge");
    let measures = items(&report, "/data/breakdown/measures");
    assert!(measures.len() > 30, "{}", measures.len());
    for dimension in ["byOwner", "bySystem"] {
        let groups = items(&report, &format!("/data/breakdown/{dimension}"));
        for measure in measures {
            let id = string(measure, "/id");
            let sum: u64 = groups
                .iter()
                .map(|group| group["counts"][id].as_u64().unwrap_or(0))
                .sum();
            assert_eq!(sum, number(measure, "/overall"), "{dimension}: {id}");
        }
    }
    // The two systems, and the island, which declares none.
    let systems: Vec<(&str, Option<&str>)> = items(&report, "/data/breakdown/bySystem")
        .iter()
        .map(|group| (string(group, "/membership"), group["ref"].as_str()))
        .collect();
    assert_eq!(
        systems,
        [
            ("declared", Some("system:default/left")),
            ("declared", Some("system:default/right")),
            ("none-declared", None),
        ]
    );
    // Each measure of the sections is a measure of the breakdown, with the same count.
    let overall = |id: &str| -> u64 {
        measures
            .iter()
            .find(|measure| string(measure, "/id") == id)
            .map_or_else(
                || panic!("no measure `{id}`"),
                |measure| number(measure, "/overall"),
            )
    };
    let data = at(&report, "/data");
    for (id, pointer) in [
        ("entities", "/entities/inSnapshot"),
        ("components.in-scope", "/dependencyEdges/componentsInScope"),
        (
            "components.with-outgoing-edge",
            "/dependencyEdges/withOutgoing/count",
        ),
        (
            "components.with-incoming-edge",
            "/dependencyEdges/withIncoming/count",
        ),
        (
            "components.without-dependency-edge",
            "/dependencyEdges/componentsWithoutEdge/count",
        ),
        (
            "resources.without-dependency-edge",
            "/dependencyEdges/resourcesWithoutEdge/count",
        ),
        (
            "resources.without-dependent",
            "/dependencyEdges/resourcesWithoutDependent/count",
        ),
        ("apis.without-provider", "/apis/withoutProvider/count"),
        ("apis.without-consumer", "/apis/withoutConsumer/count"),
        (
            "apis.with-several-providers",
            "/apis/withSeveralProviders/count",
        ),
        (
            "apis.definition.not-usable",
            "/apis/definitions/notUsable/count",
        ),
        ("entities.without-owner", "/attributes/withoutOwner/count"),
        ("entities.without-system", "/attributes/withoutSystem/count"),
        ("components.excluded.library", "/typeFilter/0/count"),
    ] {
        assert_eq!(overall(id), number(data, pointer), "{id}");
    }
    for kind in items(data, "/entities/kinds") {
        assert_eq!(
            overall(&format!("entities.kind.{}", string(kind, "/kind"))),
            number(kind, "/inSnapshot")
        );
    }
    for row in items(data, "/entities/componentTypes") {
        assert_eq!(
            overall(&format!("components.type.{}", string(row, "/type"))),
            number(row, "/count")
        );
    }
    for row in items(data, "/apis/definitions/byStatus") {
        assert_eq!(
            overall(&format!("apis.definition.status.{}", string(row, "/name"))),
            number(row, "/count")
        );
    }
    for row in items(data, "/relations/stored") {
        assert_eq!(
            overall(&format!(
                "relations.{}.{}",
                string(row, "/class"),
                string(row, "/type")
            )),
            number(row, "/count")
        );
    }
    for kind in items(data, "/findings") {
        assert_eq!(
            overall(&format!("findings.{}", string(kind, "/kind"))),
            number(kind, "/count")
        );
    }
    assert_eq!(overall("components.in-scope"), 15);
    assert_eq!(
        number(
            &at(data, "/breakdown/bySystem")[0],
            "/counts/components.in-scope"
        ),
        6
    );
}

/// Scenario: Unowned entities have their own group.
#[test]
fn unowned_entities_have_their_own_group() {
    let report = json("relation-edge-cases");
    assert!(refs(&report, "/data/attributes/withoutOwner").contains(&component("loop").as_str()));
    let unowned: Vec<&Value> = items(&report, "/data/breakdown/byOwner")
        .iter()
        .filter(|group| string(group, "/membership") == "none-declared")
        .collect();
    assert_eq!(unowned.len(), 1);
    assert_eq!(unowned[0]["ref"], Value::Null);
    // The group holds every entity that declares no owner, `loop` among them.
    assert_eq!(
        unowned[0]["counts"]["entities.without-owner"],
        report["data"]["attributes"]["withoutOwner"]["count"]
    );
    // `loop` is the one component without an owner, and the group counts it as a component.
    let components_without_owner = refs(&report, "/data/attributes/withoutOwner")
        .iter()
        .filter(|entity| entity.starts_with("component:"))
        .count();
    assert_eq!(components_without_owner, 1);
    assert_eq!(unowned[0]["counts"]["entities.kind.component"], 1);
}

// ---------------------------------------------------------------------------------------
// Requirement: Coverage reports and never decides
// ---------------------------------------------------------------------------------------

/// Scenario: Sparse catalog gets no verdict.
#[test]
fn sparse_catalog_gets_no_verdict() {
    let dir = TempDir::with("disconnected");
    for format in FORMATS {
        let rendered = coverage(&dir.data_dir(), &["--format", format])
            .report()
            .to_owned();
        let words = words(&rendered);
        for word in [
            "pass",
            "passes",
            "passed",
            "fail",
            "fails",
            "failure",
            "go",
            "nogo",
            "score",
            "scored",
            "grade",
            "graded",
            "verdict",
            "rating",
            "recommend",
            "recommended",
            "recommendation",
            "sufficient",
            "insufficient",
            "good",
            "bad",
            "poor",
            "healthy",
            "ok",
        ] {
            assert!(!words.contains(word), "{format}: `{word}` in\n{rendered}");
        }
        if format == "json" {
            let report: Value = serde_json::from_str(&rendered).expect("the report is JSON");
            let outgoing = at(&report, "/data/dependencyEdges/withOutgoing");
            assert_eq!(
                (number(outgoing, "/count"), number(outgoing, "/of")),
                (3, 9)
            );
            let incoming = at(&report, "/data/dependencyEdges/withIncoming");
            assert_eq!(
                (number(incoming, "/count"), number(incoming, "/of")),
                (5, 9)
            );
        } else {
            let rows = rows(&rendered, format);
            for (label, share) in [
                (
                    "Components with at least one outgoing dependency edge",
                    "3 of 9 (33.3%)",
                ),
                (
                    "Components with at least one incoming dependency edge",
                    "5 of 9 (55.6%)",
                ),
            ] {
                assert!(
                    has_row(&rows, &[label.to_owned(), share.to_owned()]),
                    "{format}: {rendered}"
                );
            }
        }
    }
}

/// Scenario: Markup in a title stays text.
#[test]
fn markup_in_a_title_stays_text() {
    let title = "UI kit [docs](https://example.invalid/ui-kit) | v2";
    let rendered = rendered("relation-edge-cases", "md");

    // The title is there, inside a code span: Markdown reads no link in it.
    let lines: Vec<&str> = rendered
        .lines()
        .filter(|line| line.contains("https://example.invalid/ui-kit"))
        .collect();
    assert!(!lines.is_empty(), "{rendered}");
    for line in &lines {
        assert!(line.contains(&format!("`{title}`")), "{line}");
        // Never in a table row, where its pipe could start a cell.
        assert!(
            line.starts_with("- `component:default/ui-kit`, declared title `"),
            "{line}"
        );
    }
    // Outside the code spans nothing is left that could open a link or a tag.
    for line in rendered.lines() {
        let outside: String = line.split('`').step_by(2).collect();
        assert!(!outside.contains(['[', ']', '<', '>']), "{line}");
        assert!(!outside.contains("http"), "{line}");
    }
    // Every row of every table has the cells of its header, and no more.
    let mut header_cells = None;
    for line in rendered.lines() {
        if line.starts_with('|') {
            let cells = line.replace("\\|", "").matches('|').count();
            assert_eq!(*header_cells.get_or_insert(cells), cells, "{line}");
        } else {
            header_cells = None;
        }
    }
    // The JSON document carries the title as data, unchanged.
    let report = json("relation-edge-cases");
    let titled = items(
        &report,
        "/data/dependencyEdges/componentsWithoutEdge/entities",
    )
    .iter()
    .find(|entity| string(entity, "/ref") == component("ui-kit"))
    .expect("ui-kit has no dependency edge");
    assert_eq!(string(titled, "/title"), title);
}

// ---------------------------------------------------------------------------------------
// Spec `snapshot-management`. Requirement: Snapshot selection by id, latest or path
// ---------------------------------------------------------------------------------------

/// Scenario: Selection by id.
#[test]
fn selection_by_id() {
    let dir = TempDir::new();
    let star = ingest(&dir.data_dir(), "star");
    let cycle = ingest(&dir.data_dir(), "cycle");
    assert_ne!(star, cycle);
    for format in FORMATS {
        let run = coverage(
            &dir.data_dir(),
            &["--snapshot", star.as_str(), "--format", format],
        );
        assert!(run.report().contains(star.as_str()), "{format}");
        assert!(!run.report().contains(cycle.as_str()), "{format}");
    }
}

/// Scenario: Pointer follows the last successful ingest. `latest` is the default.
#[test]
fn pointer_follows_the_last_successful_ingest() {
    let dir = TempDir::new();
    let star = ingest(&dir.data_dir(), "star");
    let cycle = ingest(&dir.data_dir(), "cycle");
    for arguments in [&[][..], &["--snapshot", "latest"][..]] {
        let run = coverage(&dir.data_dir(), arguments);
        assert!(run.report().contains(cycle.as_str()));
        assert!(!run.report().contains(star.as_str()));
    }
}

/// Scenario: Selection by path.
#[test]
fn selection_by_path() {
    let dir = TempDir::new();
    let star = ingest(&dir.data_dir(), "star");
    let stored = SnapshotStore::open(dir.data_dir()).snapshot_path(&star);
    let copy = dir.path().join("elsewhere.json");
    fs::copy(&stored, &copy).expect("the snapshot file is copied");
    let empty = dir.path().join("empty");

    let by_path = coverage(
        &empty,
        &[
            "--snapshot",
            copy.to_str().expect("a UTF-8 path"),
            "--format",
            "json",
        ],
    );
    let report: Value = serde_json::from_str(by_path.report()).expect("the report is JSON");
    assert_eq!(string(&report, "/snapshot/id"), star.as_str());
    // The same snapshot, the same report.
    let by_id = coverage(&dir.data_dir(), &["--format", "json"]);
    assert_eq!(by_path.report(), by_id.report());
    // Reading wrote nothing.
    assert!(!empty.exists());
}

/// Scenario: Unknown id.
#[test]
fn unknown_id() {
    let dir = TempDir::with("star");
    let unknown = "ab".repeat(32);
    let run = coverage(&dir.data_dir(), &["--snapshot", &unknown]);
    assert!(run.failure().contains(&unknown), "{}", run.stderr);

    // `latest` in an empty data directory fails the same way and names the value.
    let empty = dir.path().join("empty");
    let run = coverage(&empty, &[]);
    assert!(run.failure().contains("latest"), "{}", run.stderr);
    // So does a path that is no file.
    let run = coverage(&empty, &["--snapshot", "./no-such-file.json"]);
    assert!(
        run.failure().contains("./no-such-file.json"),
        "{}",
        run.stderr
    );
}

/// Scenario: Analysis commands leave the file untouched, for the one analysis command that
/// exists so far.
#[test]
fn coverage_leaves_the_snapshot_file_untouched() {
    let dir = TempDir::new();
    let id = ingest(&dir.data_dir(), "bridge");
    let path = SnapshotStore::open(dir.data_dir()).snapshot_path(&id);
    let before = fs::read(&path).expect("the snapshot file is read");
    let listing = |dir: &Path| -> BTreeSet<PathBuf> {
        fs::read_dir(dir)
            .expect("the data directory is read")
            .map(|entry| entry.expect("an entry").path())
            .collect()
    };
    let files = listing(&dir.data_dir());
    for format in FORMATS {
        coverage(&dir.data_dir(), &["--format", format]).report();
    }
    assert_eq!(fs::read(&path).expect("the snapshot file is read"), before);
    assert_eq!(listing(&dir.data_dir()), files);
}
