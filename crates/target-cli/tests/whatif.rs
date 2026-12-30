//! `target whatif`, run as a user runs it: the scenarios of spec `graph-analytics` on the
//! what-if removal, the removal of an edge by its id, the betweenness recomputed on
//! request, and the what-if halves of the determinism and naming requirements, one test
//! per scenario, named after it. The scenario of spec `snapshot-management` on the
//! analysis commands and the stored file is held here too.
//!
//! Every test ingests a fixture from its files into a data directory of its own, then
//! starts the binary. The JSON format is the document the two others are rendered from:
//! most scenarios are read there, and held to the table and the Markdown where the wording
//! matters. The properties on generated catalogs, "Removal never enlarges an exposure"
//! among them, are in `crates/target-core/src/whatif/tests.rs`, and on `generated-large`
//! itself in `generated_large.rs`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde_json::{Value, json};

const FORMATS: [&str; 3] = ["table", "json", "md"];

/// Every fixture, with a node to remove from it.
const FIXTURES: [(&str, &str); 12] = [
    ("linear-chain", "component:default/c"),
    ("star", "resource:default/h"),
    ("diamond", "component:default/d"),
    ("shared-database", "resource:default/db"),
    ("bridge", "component:default/r1"),
    ("cycle", "component:default/y"),
    ("disconnected", "component:default/a2"),
    ("multi-path", "component:default/m"),
    ("library-pass-through", "component:default/lib"),
    ("self-consumption", "api:default/own-api"),
    ("relation-edge-cases", "api:default/payments-api"),
    ("api-definitions", "api:default/orders-openapi"),
];

const UPPER_BOUND: &str = "upper bound over declared dependencies";
const BRIDGE_EDGE: &str = "component:default/l1,technical,component:default/r1";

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
            "target-whatif-test-{}-{serial}",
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

/// Ingests a fixture from its directory.
fn ingest(data_dir: &Path, fixture: &str) {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage")
        .join(fixture);
    let output = target()
        .arg("ingest")
        .arg("--from-file")
        .arg(fixture_dir)
        .arg("--data-dir")
        .arg(data_dir)
        .output()
        .expect("the binary runs");
    let run = Run::of(output);
    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
}

/// `target <command> --data-dir <data_dir> <arguments>`.
fn run(command: &str, data_dir: &Path, arguments: &[&str]) -> Run {
    let output = target()
        .arg(command)
        .arg("--data-dir")
        .arg(data_dir)
        .args(arguments)
        .output()
        .expect("the binary runs");
    Run::of(output)
}

fn whatif(data_dir: &Path, arguments: &[&str]) -> Run {
    run("whatif", data_dir, arguments)
}

/// The output of one format on a data directory, with the given extra arguments.
fn rendered(dir: &TempDir, format: &str, arguments: &[&str]) -> String {
    let mut all = vec!["--format", format];
    all.extend_from_slice(arguments);
    whatif(&dir.data_dir(), &all).report().to_owned()
}

/// The JSON document on a data directory, with the given extra arguments.
fn json_in(dir: &TempDir, arguments: &[&str]) -> Value {
    serde_json::from_str(&rendered(dir, "json", arguments)).expect("the output is JSON")
}

fn at<'a>(value: &'a Value, pointer: &str) -> &'a Value {
    value
        .pointer(pointer)
        .unwrap_or_else(|| panic!("no `{pointer}` in {value}"))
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

fn float(value: &Value, pointer: &str) -> f64 {
    at(value, pointer)
        .as_f64()
        .unwrap_or_else(|| panic!("`{pointer}` is not a number"))
}

/// `component:default/<name>` for each name.
fn components(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| format!("component:default/{name}"))
        .collect()
}

fn strings(value: &Value, pointer: &str) -> Vec<String> {
    items(value, pointer)
        .iter()
        .map(|item| item.as_str().expect("a string").to_owned())
        .collect()
}

/// The byte offsets of every occurrence of `needle` in `text`, letter case ignored.
fn occurrences(text: &str, needle: &str) -> Vec<usize> {
    let (text, needle) = (text.to_lowercase(), needle.to_lowercase());
    text.match_indices(&needle).map(|(at, _)| at).collect()
}

/// Checks the naming rules on one output: no forbidden word, nothing on what a node can
/// still do, and no "SPOF" that is not a "Potential SPOF" (or the identifier, or a field
/// named after the floor).
fn assert_wording(output: &str, context: &str) {
    for forbidden in [
        "redundant",
        "redundancy",
        "alternative path",
        "fallback",
        "still works",
    ] {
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

/// What one entry of a directory holds: the bytes of a file, none for a directory, and the
/// modification time. Comparing the bytes themselves says more than comparing a hash of
/// them, and needs no hashing dependency in this crate.
type Entry = (Option<Vec<u8>>, SystemTime);

/// Every file and directory under `dir`, by its path from `dir`.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Entry> {
    fn walk(root: &Path, dir: &Path, found: &mut BTreeMap<PathBuf, Entry>) {
        for entry in fs::read_dir(dir).expect("a readable directory") {
            let path = entry.expect("an entry").path();
            let metadata = fs::metadata(&path).expect("metadata");
            let modified = metadata.modified().expect("a modification time");
            let name = path.strip_prefix(root).expect("under the root").to_owned();
            if metadata.is_dir() {
                found.insert(name, (None, modified));
                walk(root, &path, found);
            } else {
                let bytes = fs::read(&path).expect("a readable file");
                found.insert(name, (Some(bytes), modified));
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(dir, dir, &mut found);
    found
}

/// The one snapshot file of a data directory.
fn snapshot_file(data_dir: &Path) -> PathBuf {
    let mut files: Vec<PathBuf> = fs::read_dir(data_dir.join("snapshots"))
        .expect("the snapshots directory")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    assert_eq!(files.len(), 1, "one snapshot is stored");
    files.remove(0)
}

// ---------------------------------------------------------------------------------------
// Requirement: What-if removal
// ---------------------------------------------------------------------------------------

/// Scenario: Removing the shared database.
#[test]
fn removing_the_shared_database() {
    let dir = TempDir::with("shared-database");
    let file = snapshot_file(&dir.data_dir());
    let stored = fs::read(&file).expect("the stored snapshot");
    let before = tree(&dir.data_dir());

    let document = json_in(&dir, &["--remove", "resource:default/db"]);
    assert_eq!(
        strings(&document, "/data/impact/direct"),
        components(&["o1", "o2", "p1", "s1"])
    );
    assert_eq!(
        strings(&document, "/data/impact/transitive"),
        components(&["w"])
    );
    assert_eq!(at(&document, "/data/impact/qualifier"), UPPER_BOUND);
    assert_eq!(number(&document, "/data/impact/count"), 5);
    assert_eq!(
        at(&document, "/data/impact/bySystem"),
        &json!({
            "system:default/orders": 2,
            "system:default/payments": 1,
            "system:default/shipping": 1,
            "system:default/storefront": 1,
        })
    );
    assert_eq!(
        at(&document, "/data/impact/byOwner"),
        &json!({
            "group:default/team-orders": 2,
            "group:default/team-payments": 1,
            "group:default/team-shipping": 1,
            "group:default/team-web": 1,
        })
    );
    assert_eq!(
        at(&document, "/data/removed/nodes"),
        &json!([{"ref": "resource:default/db", "kind": "resource", "excludedType": false}])
    );

    // The island of the shape goes from 6 nodes to 5 and stays one island.
    let islands = at(&document, "/data/islands");
    assert_eq!(number(islands, "/before"), number(islands, "/after"));
    let changed = items(islands, "/changed");
    assert_eq!(changed.len(), 1);
    assert_eq!(number(&changed[0], "/before/size"), 6);
    assert_eq!(number(&changed[0], "/removedMembers"), 1);
    assert_eq!(items(&changed[0], "/after").len(), 1);
    assert_eq!(number(&changed[0], "/after/0/size"), 5);
    assert_eq!(at(&changed[0], "/gone"), false);

    // Worded as an upper bound over declared dependencies, in every format.
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--remove", "resource:default/db"]);
        let unwrapped = output.replace('\n', " ");
        assert!(
            unwrapped.contains(&format!(
                "Nodes that lose a declared dependency (5, {UPPER_BOUND})"
            )),
            "{format}: {output}"
        );
        assert!(unwrapped.contains("stays one island"), "{format}");
        for name in ["o1", "o2", "p1", "s1", "w"] {
            assert!(
                output.contains(&format!("component:default/{name}")),
                "{format}: {name}"
            );
        }
    }

    // The snapshot id and the stored snapshot are the same before and after.
    let id = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a file named after its id");
    assert_eq!(at(&document, "/snapshot/id"), id);
    assert!(fs::read(&file).expect("the stored snapshot") == stored);
    assert!(
        tree(&dir.data_dir()) == before,
        "the data directory changed"
    );
}

/// Scenario: Removing the bridge edge.
#[test]
fn removing_the_bridge_edge() {
    let dir = TempDir::with("bridge");
    let document = json_in(&dir, &["--remove-edge", BRIDGE_EDGE]);
    assert_eq!(
        strings(&document, "/data/impact/direct"),
        components(&["l1"])
    );
    assert_eq!(
        strings(&document, "/data/impact/transitive"),
        components(&["l2", "l3", "l4", "l5", "l6"])
    );
    // No `r` is listed.
    let impact = at(&document, "/data/impact").to_string();
    assert!(!impact.contains("component:default/r"), "{impact}");
    assert_eq!(
        at(&document, "/data/removed/edges"),
        &json!([{
            "id": "component:default/l1 technical component:default/r1",
            "source": "component:default/l1",
            "class": "technical",
            "target": "component:default/r1",
            "pairStillJoined": false,
        }])
    );

    // The island of 12 becomes two islands of 6.
    let islands = at(&document, "/data/islands");
    assert_eq!(number(islands, "/after"), number(islands, "/before") + 1);
    assert_eq!(
        at(islands, "/changed"),
        &json!([{
            "before": {"id": "island:component:default/l1", "size": 12, "excludedTypeMembers": 0},
            "members": {
                "total": 12,
                "sample": components(&["l1", "l2", "l3", "l4", "l5", "l6", "r1", "r2", "r3", "r4"]),
            },
            "excludedTypeMembers": {"total": 0, "sample": []},
            "removedMembers": 0,
            "after": [
                {"id": "island:component:default/l1", "size": 6, "excludedTypeMembers": 0},
                {"id": "island:component:default/r1", "size": 6, "excludedTypeMembers": 0},
            ],
            "gone": false,
        }])
    );
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--remove-edge", BRIDGE_EDGE]).replace('\n', " ");
        assert!(output.contains("becomes 2 islands"), "{format}: {output}");
    }
    // The blast radius of every `r` loses the six of the other side.
    let changed = items(&document, "/data/blastRadius/changed");
    assert_eq!(changed.len(), 6);
    for change in changed {
        assert!(
            at(change, "/ref")
                .as_str()
                .is_some_and(|id| id.starts_with("component:default/r"))
        );
        assert_eq!(number(change, "/before"), number(change, "/after") + 6);
    }
    assert_eq!(at(&document, "/data/blastRadius/qualifier"), UPPER_BOUND);
    // The two ends no longer couple anything.
    let lost: Vec<(&str, bool)> = items(&document, "/data/labels/targets")
        .iter()
        .map(|change| {
            (
                at(change, "/ref").as_str().expect("a ref"),
                strings(change, "/lost").contains(&"cluster-coupling".to_owned()),
            )
        })
        .filter(|(_, lost)| *lost)
        .collect();
    assert_eq!(
        lost,
        [
            ("component:default/l1", true),
            ("component:default/r1", true)
        ]
    );
}

/// Scenario: Removing a cycle member.
#[test]
fn removing_a_cycle_member() {
    let dir = TempDir::with("cycle");
    let document = json_in(&dir, &["--remove", "component:default/y"]);
    assert_eq!(
        strings(&document, "/data/impact/direct"),
        components(&["x"])
    );
    assert_eq!(
        strings(&document, "/data/impact/transitive"),
        components(&["in", "z"])
    );
    assert!(
        !at(&document, "/data/impact")
            .to_string()
            .contains("component:default/out")
    );
    assert_eq!(
        at(&document, "/data/cycles"),
        &json!({
            "before": 1,
            "after": 0,
            "changed": [{
                "before": {"id": "cycle:component:default/x", "size": 3, "excludedTypeMembers": 0},
                "members": {"total": 3, "sample": components(&["x", "y", "z"])},
                "excludedTypeMembers": {"total": 0, "sample": []},
                "removedMembers": 1,
                "after": [],
                "gone": true,
            }],
        })
    );
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--remove", "component:default/y"]);
        assert!(
            output.replace('\n', " ").contains("the cycle is gone"),
            "{format}: {output}"
        );
    }
    // `x` and `z` are no longer members of a cycle.
    assert_eq!(
        at(&document, "/data/labels/targets"),
        &json!([
            {"ref": "component:default/x", "gained": [], "lost": ["cycle-member"]},
            {"ref": "component:default/z", "gained": [], "lost": ["cycle-member"]},
        ])
    );
}

/// Scenario: Removing a masked node.
#[test]
fn removing_a_masked_node() {
    let dir = TempDir::with("library-pass-through");
    let document = json_in(&dir, &["--remove", "component:default/lib"]);
    assert_eq!(
        at(&document, "/data/removed/nodes"),
        &json!([{"ref": "component:default/lib", "kind": "component", "excludedType": true}])
    );
    assert_eq!(
        strings(&document, "/data/impact/direct"),
        ["api:default/mixed-api", "component:default/svc"]
    );
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--remove", "component:default/lib"]);
        assert!(output.contains("an excluded type"), "{format}: {output}");
    }
}

/// Requirement "Islands", "masked nodes marked", in a what-if: on `library-pass-through`,
/// `svc → lib → db` with `lib` of an excluded type. Without `db`, the island that held the
/// three still holds `lib`: it is marked, in every format, and the sizes say they count it.
#[test]
fn an_excluded_type_member_of_an_island_is_marked() {
    let dir = TempDir::with("library-pass-through");
    let arguments = ["--remove", "resource:default/db"];
    let document = json_in(&dir, &arguments);
    let islands = items(&document, "/data/islands/changed");
    let island = islands
        .iter()
        .find(|island| {
            strings(island, "/members/sample").contains(&"component:default/lib".to_owned())
        })
        .expect("the island of lib changes");
    assert_eq!(
        at(island, "/excludedTypeMembers"),
        &json!({"total": 1, "sample": ["component:default/lib"]})
    );
    assert_eq!(number(island, "/before/excludedTypeMembers"), 1);
    // `lib` is a member, and counted in the size: the size is of the island, not of targets.
    assert_eq!(
        number(island, "/before/size"),
        number(island, "/members/total")
    );
    let after: u64 = items(island, "/after")
        .iter()
        .map(|part| number(part, "/excludedTypeMembers"))
        .sum();
    assert_eq!(after, 1, "lib stays, in one island of the reduced graph");

    for (format, marked) in [
        ("table", "; 1 of an excluded type: component:default/lib)"),
        ("md", "; 1 of an excluded type: `component:default/lib`)"),
    ] {
        // The table folds long lines: read it as one run of words.
        let output = rendered(&dir, format, &arguments);
        let words = output.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(words.contains(marked), "{format}: {output}");
        assert!(
            words.contains("nodes, 1 of an excluded type)"),
            "{format}: {output}"
        );
        assert!(
            words.contains("A size counts every member, nodes of an excluded type included"),
            "{format}: {output}"
        );
    }
}

/// Scenario: Unknown and non-dependency inputs.
#[test]
fn unknown_and_non_dependency_inputs() {
    let dir = TempDir::with("shared-database");
    for format in FORMATS {
        let unknown = whatif(
            &dir.data_dir(),
            &["--remove", "component:default/nope", "--format", format],
        );
        assert_eq!(unknown.code, Some(1), "{format}");
        assert_eq!(unknown.stdout, "", "{format}: no partial result");
        assert!(
            unknown
                .stderr
                .contains("not found: `component:default/nope`"),
            "{}",
            unknown.stderr
        );

        let group = whatif(
            &dir.data_dir(),
            &["--remove", "group:default/team-orders", "--format", format],
        );
        assert_eq!(group.code, Some(1), "{format}");
        assert_eq!(group.stdout, "", "{format}: no partial result");
        assert!(
            group.stderr.contains("invalid: ")
                && group
                    .stderr
                    .contains("a Group is outside the dependency projection"),
            "{}",
            group.stderr
        );
    }
    // One refused input refuses the whole command: nothing is removed for the valid one.
    let mixed = whatif(
        &dir.data_dir(),
        &[
            "--remove",
            "resource:default/db",
            "component:default/nope",
            "--format",
            "json",
        ],
    );
    assert_eq!(mixed.code, Some(1));
    assert_eq!(mixed.stdout, "");
    // A containment edge is in the snapshot and outside the dependency projection.
    let containment = whatif(
        &dir.data_dir(),
        &[
            "--remove-edge",
            "component:default/o1,containment,system:default/orders",
        ],
    );
    assert_eq!(containment.code, Some(1));
    assert_eq!(containment.stdout, "");
    assert!(
        containment.stderr.contains("invalid: ")
            && containment
                .stderr
                .contains("outside the dependency projection"),
        "{}",
        containment.stderr
    );
    // Nothing to remove is a command line that cannot be read.
    let nothing = whatif(&dir.data_dir(), &[]);
    assert_eq!(nothing.code, Some(2));
    assert_eq!(nothing.stdout, "");
}

// ---------------------------------------------------------------------------------------
// Requirement: What-if edge removal by edge id
// ---------------------------------------------------------------------------------------

/// Scenario: One class of two removed. That the other edge is still in the reduced graph
/// and still gives a consumer is read on the reduced graph itself, in
/// `crates/target-core/src/whatif/tests.rs`.
#[test]
fn one_class_of_two_removed() {
    let dir = TempDir::with("relation-edge-cases");
    let edge = "component:default/checkout,technical,api:default/payments-api";
    let document = json_in(&dir, &["--remove-edge", edge, "--recompute-betweenness"]);
    // The `api-consumption` edge of the pair is still there: the pair stays joined.
    assert_eq!(
        at(&document, "/data/removed/edges"),
        &json!([{
            "id": "component:default/checkout technical api:default/payments-api",
            "source": "component:default/checkout",
            "class": "technical",
            "target": "api:default/payments-api",
            "pairStillJoined": true,
        }])
    );
    let pair = items(&document, "/data/betweenness/edges");
    assert_eq!(pair.len(), 1);
    assert_eq!(
        strings(&pair[0], "/edgeIds"),
        [
            "component:default/checkout api-consumption api:default/payments-api",
            "component:default/checkout technical api:default/payments-api",
        ]
    );
    assert_eq!(float(&pair[0], "/after"), float(&pair[0], "/before"));
    // The islands are unchanged, and so is every blast radius: the component still
    // requires the API.
    let islands = at(&document, "/data/islands");
    assert_eq!(number(islands, "/before"), number(islands, "/after"));
    assert!(items(islands, "/changed").is_empty());
    assert!(items(&document, "/data/blastRadius/changed").is_empty());
    assert!(items(&document, "/data/labels/targets").is_empty());
    // The component is listed as the source of the removed edge.
    assert_eq!(
        strings(&document, "/data/impact/direct"),
        ["component:default/checkout"]
    );
    let output = rendered(&dir, "md", &["--remove-edge", edge]);
    assert!(
        output.contains("another declared edge still joins the two"),
        "{output}"
    );
}

/// Scenario: Class that is not declared for the pair.
#[test]
fn class_that_is_not_declared_for_the_pair() {
    let dir = TempDir::with("bridge");
    let run = whatif(
        &dir.data_dir(),
        &[
            "--remove-edge",
            "component:default/l1,infrastructure,component:default/r1",
        ],
    );
    assert_eq!(run.code, Some(1));
    assert_eq!(run.stdout, "", "no partial result");
    assert!(
        run.stderr
            .contains("not found: `component:default/l1 infrastructure component:default/r1`"),
        "{}",
        run.stderr
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: What-if betweenness recomputed on request
// ---------------------------------------------------------------------------------------

/// Scenario: Default leaves betweenness alone.
#[test]
fn default_leaves_betweenness_alone() {
    let dir = TempDir::with("bridge");
    let document = json_in(&dir, &["--remove-edge", BRIDGE_EDGE]);
    assert_eq!(at(&document, "/data/query/recomputeBetweenness"), false);
    let betweenness = at(&document, "/data/betweenness");
    assert_eq!(at(betweenness, "/recomputed"), false);
    assert!(items(betweenness, "/nodes").is_empty());
    assert!(items(betweenness, "/edges").is_empty());
    assert!(
        at(betweenness, "/note")
            .as_str()
            .is_some_and(|note| note.starts_with("Betweenness was not recomputed"))
    );
    // No betweenness value anywhere: the document holds no number that is not a count.
    fn floats(value: &Value, found: &mut Vec<String>) {
        match value {
            Value::Number(number) if number.is_f64() => found.push(number.to_string()),
            Value::Object(map) => map.values().for_each(|value| floats(value, found)),
            Value::Array(list) => list.iter().for_each(|value| floats(value, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    floats(&document, &mut found);
    assert_eq!(found, [] as [String; 0]);
    // A label that reads the betweenness is not compared.
    assert!(!strings(&document, "/data/labels/compared").contains(&"transit-point".to_owned()));
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--remove-edge", BRIDGE_EDGE]).replace('\n', " ");
        assert!(
            output.contains("Betweenness was not recomputed"),
            "{format}: {output}"
        );
    }
}

/// Scenario: Recomputed on the bridge fixture.
#[test]
fn recomputed_on_the_bridge_fixture() {
    let dir = TempDir::with("bridge");
    let targets: Value =
        serde_json::from_str(run("targets", &dir.data_dir(), &["--format", "json"]).report())
            .expect("JSON");
    // n: the nodes of the fixture that are not of an excluded type.
    #[allow(clippy::cast_precision_loss)]
    let n = number(&targets, "/data/populations/nodes/size") as f64;
    let close = |found: f64, exact: f64| (found - exact).abs() <= 1e-11 * exact.abs().max(1.0);

    let document = json_in(
        &dir,
        &["--remove-edge", BRIDGE_EDGE, "--recompute-betweenness"],
    );
    assert_eq!(at(&document, "/data/betweenness/recomputed"), true);
    let nodes = items(&document, "/data/betweenness/nodes");
    for end in ["l1", "r1"] {
        let change = nodes
            .iter()
            .find(|change| at(change, "/ref") == &json!(format!("component:default/{end}")))
            .unwrap_or_else(|| panic!("{end} is listed"));
        let before = float(change, "/before");
        assert!(
            close(before, 30.0 / ((n - 1.0) * (n - 2.0))),
            "{end}: {before}"
        );
        assert!(close(float(change, "/after"), 0.0), "{end}");
    }
    // The removed edge, with its former value.
    let edges = items(&document, "/data/betweenness/edges");
    let removed = edges
        .iter()
        .find(|change| {
            strings(change, "/edgeIds") == ["component:default/l1 technical component:default/r1"]
        })
        .expect("the removed edge is listed");
    let before = float(removed, "/before");
    assert!(close(before, 36.0 / (n * (n - 1.0))), "{before}");
    assert_eq!(at(removed, "/after"), &Value::Null);
    // The label that reads the betweenness is now compared.
    assert!(strings(&document, "/data/labels/compared").contains(&"transit-point".to_owned()));
    let output = rendered(
        &dir,
        "table",
        &["--remove-edge", BRIDGE_EDGE, "--recompute-betweenness"],
    );
    assert!(
        output.contains("recomputed on the reduced graph"),
        "{output}"
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Deterministic analysis output
// ---------------------------------------------------------------------------------------

/// Scenario: What-if is repeatable. Also with one worker thread and with several, and in
/// the three formats.
#[test]
fn what_if_is_repeatable() {
    let dir = TempDir::with("bridge");
    for format in FORMATS {
        let arguments = [
            "--remove-edge",
            BRIDGE_EDGE,
            "--recompute-betweenness",
            "--format",
            format,
        ];
        let first = whatif(&dir.data_dir(), &arguments).report().to_owned();
        let second = whatif(&dir.data_dir(), &arguments).report().to_owned();
        assert_eq!(first, second, "{format}");
        for threads in ["1", "4"] {
            let mut with_threads = arguments.to_vec();
            with_threads.extend(["--threads", threads]);
            assert_eq!(
                whatif(&dir.data_dir(), &with_threads).report(),
                first,
                "{format}, {threads} threads"
            );
        }
    }
    // The table and the Markdown are rendered from the JSON document: its counts are theirs.
    let document = json_in(&dir, &["--remove-edge", BRIDGE_EDGE]);
    let count = number(&document, "/data/impact/count");
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--remove-edge", BRIDGE_EDGE]);
        assert!(
            output.contains(&format!("Nodes that lose a declared dependency ({count}, ")),
            "{format}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Naming rules for analysis output
// ---------------------------------------------------------------------------------------

/// Scenario: Several paths are not redundancy. The half on `target whatif`.
#[test]
fn several_paths_are_not_redundancy() {
    let dir = TempDir::with("multi-path");
    for format in FORMATS {
        let output = rendered(&dir, format, &["--remove", "component:default/m"]);
        assert_wording(&output, &format!("multi-path, {format}"));
    }
    // `s` requires `t` three ways, one of them through `m`: it is listed.
    let document = json_in(&dir, &["--remove", "component:default/m"]);
    assert_eq!(
        strings(&document, "/data/impact/direct"),
        components(&["s"])
    );
    assert_eq!(number(&document, "/data/impact/count"), 1);
    for format in ["table", "md"] {
        let output = rendered(&dir, format, &["--remove", "component:default/m"]);
        let listed = output
            .lines()
            .find(|line| line.contains("component:default/s") && line.contains("directly"))
            .unwrap_or_else(|| panic!("{format}: `s` is listed in {output}"));
        assert!(!listed.contains("component:default/s1"), "{format}");
        assert!(
            output
                .replace('\n', " ")
                .contains("lose a declared dependency"),
            "{format}"
        );
    }
}

/// Scenario: Forbidden words on every fixture. The half on `target whatif`: one removal per
/// fixture, with the betweenness recomputed and thresholds low enough for labels to change.
#[test]
fn forbidden_words_on_every_fixture() {
    let low = [
        "--recompute-betweenness",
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
    for (fixture, removed) in FIXTURES {
        let dir = TempDir::with(fixture);
        for format in FORMATS {
            for extra in [&[] as &[&str], &low] {
                let mut arguments = vec!["--remove", removed, "--format", format];
                arguments.extend_from_slice(extra);
                let run = whatif(&dir.data_dir(), &arguments);
                let output = run.report();
                assert!(!output.is_empty(), "{fixture}, {format}");
                assert_wording(output, &format!("{fixture}, {format}"));
                // Every what-if impact is an upper bound over declared dependencies.
                assert!(
                    output.replace('\n', " ").contains(UPPER_BOUND),
                    "{fixture}, {format}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Spec `snapshot-management`, requirement: Snapshot immutability
// ---------------------------------------------------------------------------------------

/// Scenario: Analysis commands leave the file untouched: `target whatif`, `target targets`
/// and `target diff`; `target dossier` and `target coverage` are held to the same rule. Not only the file:
/// nothing of the data directory is written, created or removed.
#[test]
fn analysis_commands_leave_the_file_untouched() {
    let dir = TempDir::with("bridge");
    let data_dir = dir.data_dir();
    let file = snapshot_file(&data_dir);
    let stored = fs::read(&file).expect("the stored snapshot");
    let before = tree(&data_dir);
    assert!(before.len() >= 3, "{before:?}");

    let id = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("the file is named after the snapshot id")
        .to_owned();
    let path = file.display().to_string();
    let commands: [(&str, &[&str]); 10] = [
        ("targets", &[]),
        ("dossier", &["component:default/r1"]),
        // A refused dossier writes nothing either.
        ("dossier", &["component:default/nope"]),
        // By `latest`, by id and by path: the three ways a diff reads the stored file.
        ("diff", &["latest", "latest"]),
        ("diff", &[&id, &path]),
        // A refused diff writes nothing either.
        ("diff", &["latest", "./no-such-snapshot.json"]),
        ("whatif", &["--remove-edge", BRIDGE_EDGE]),
        (
            "whatif",
            &[
                "--remove",
                "component:default/l1",
                "component:default/r2",
                "--recompute-betweenness",
            ],
        ),
        // A refused what-if writes nothing either.
        ("whatif", &["--remove", "component:default/nope"]),
        ("coverage", &[]),
    ];
    for (command, arguments) in commands {
        for format in FORMATS {
            let mut all = arguments.to_vec();
            all.extend(["--format", format]);
            let run = run(command, &data_dir, &all);
            let refused =
                all.contains(&"component:default/nope") || all.contains(&"./no-such-snapshot.json");
            assert_eq!(run.code, Some(if refused { 1 } else { 0 }), "{all:?}");
            let context = format!("after `target {command} {}`", all.join(" "));
            assert!(
                fs::read(&file).expect("the stored snapshot") == stored,
                "{context}: the snapshot file changed"
            );
            assert!(
                tree(&data_dir) == before,
                "{context}: the data directory changed"
            );
        }
    }
    assert!(fs::read(&file).expect("the stored snapshot") == stored);
}
