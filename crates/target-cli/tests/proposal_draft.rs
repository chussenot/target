//! `target proposal draft`, run as a user runs it: the scenarios of spec `proposal-generation`
//! on the command line, one test per scenario, named after it. What a draft holds is held in
//! `crates/target-core/tests/proposal_*.rs`.
//!
//! # Golden files
//!
//! `fixtures/proposals/drafts/<fixture>/<ref>.yaml` and `.json` hold what the command prints for
//! the targets of [`GOLDEN`], from a snapshot ingested at [`INGESTED_AT`]. The test
//! `golden_drafts` compares bytes and never writes a golden file by itself. After a change of
//! wording that is meant, write them again with
//!
//! ```text
//! TARGET_UPDATE_GOLDEN=1 cargo test -p target-cli --test proposal_draft golden_drafts
//! ```
//!
//! then read the diff. A golden file holds the tool version: a version bump rewrites them all.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use target_cli::catalog::FetchOptions;
use target_cli::ingest::{IngestRequest, Source, ingest};
use target_cli::store::{DEFAULT_RETENTION, FixedClock};
use target_proposal::Proposal;

/// The JSON of a draft holds the first-ingest time of its snapshot: this one.
const INGESTED_AT: &str = "2026-01-01T00:00:00.000Z";

const UPDATE_GOLDEN: &str = "TARGET_UPDATE_GOLDEN";

const FORMATS: [&str; 2] = ["yaml", "json"];

const HUB: &str = "component:default/hub-selector";

/// Every fixture target that gives a draft and has a golden one, with the options it needs.
const GOLDEN: [(&str, &str, &[&str]); 12] = [
    ("workload-hints", HUB, &[]),
    ("workload-hints", "component:default/hub-id", &[]),
    ("workload-hints", "component:default/hub-both", &[]),
    ("workload-hints", "component:default/hub-name", &[]),
    ("workload-hints", "component:default/hub-empty", &[]),
    ("workload-hints", "component:default/hub-set", &[]),
    ("workload-hints", "component:default/hub-multi", &[]),
    ("workload-hints", "component:default/hub-invalid", &[]),
    ("workload-hints", "component:default/hub-cluster", &[]),
    ("proposal-rows", "api:default/orders-api", &[]),
    ("bridge", "component:default/l1", &[]),
    (
        "proposal-rows",
        "resource:default/cache",
        &["--potential-spof-floor", "2"],
    ),
];

/// A directory of its own for one test, removed when the test ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("target-draft-test-{}-{serial}", std::process::id()));
        // Left by an earlier run of the same pid, if at all.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the temporary directory is created");
        Self(path)
    }

    /// A directory whose `data` holds one snapshot: the fixture `name`.
    fn store_of(name: &str) -> Self {
        let dir = Self::new();
        let entities = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/backstage")
            .join(name)
            .join("entities.yaml");
        dir.ingest(entities);
        dir
    }

    fn ingest(&self, file: PathBuf) {
        let request = IngestRequest {
            source: Source::File(file),
            data_dir: self.data_dir(),
            retention: DEFAULT_RETENTION,
            fetch: FetchOptions::default(),
        };
        let clock = FixedClock(INGESTED_AT.parse().expect("a time in the store's format"));
        ingest(&request, None, &clock).expect("the fixture is ingested");
    }

    fn data_dir(&self) -> PathBuf {
        self.0.join("data")
    }

    /// Every file below, with its bytes.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut directories = vec![self.0.clone()];
        while let Some(directory) = directories.pop() {
            for entry in fs::read_dir(directory).expect("a directory") {
                let path = entry.expect("a directory entry").path();
                if path.is_dir() {
                    directories.push(path);
                } else {
                    let bytes = fs::read(&path).expect("a readable file");
                    files.insert(path, bytes);
                }
            }
        }
        files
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
    /// The answer, a draft or a refusal: the status is 0 and nothing else is said.
    #[track_caller]
    fn answer(self) -> String {
        assert_eq!(self.code, Some(0), "{}", self.stderr);
        assert_eq!(self.stderr, "");
        assert!(self.stdout.ends_with('\n'));
        self.stdout
    }

    /// The one line of a failure, after checking that no draft and no refusal was printed.
    #[track_caller]
    fn failure(self) -> String {
        assert_eq!(self.code, Some(1), "{}", self.stdout);
        assert_eq!(self.stdout, "");
        assert!(self.stderr.starts_with("error: proposal draft failed"));
        assert_eq!(self.stderr.lines().count(), 1, "{}", self.stderr);
        self.stderr
    }
}

/// Runs `target <arguments>` in the directory, on its data directory.
fn target(dir: &TempDir, arguments: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_target"))
        .args(arguments)
        .current_dir(&dir.0)
        .env("TARGET_DATA_DIR", dir.data_dir())
        .env_remove("TARGET_APP_BASE_URL")
        .output()
        .expect("the binary runs");
    Run {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout).expect("UTF-8"),
        stderr: String::from_utf8(output.stderr).expect("UTF-8"),
    }
}

fn draft(dir: &TempDir, asked: &str, options: &[&str]) -> Run {
    target(dir, &[&["proposal", "draft", asked], options].concat())
}

fn json(dir: &TempDir, asked: &str, options: &[&str]) -> Value {
    let text = draft(dir, asked, &[options, &["--format", "json"]].concat()).answer();
    serde_json::from_str(&text).expect("JSON")
}

// ---------------------------------------------------------------------------------------
// Draft on request for one target
// ---------------------------------------------------------------------------------------

#[test]
fn draft_of_a_labelled_component() {
    let dir = TempDir::store_of("workload-hints");
    let before = dir.files();
    let yaml = draft(&dir, HUB, &["--label", "potential-spof"]).answer();
    assert_eq!(dir.files(), before, "the command wrote a file");
    assert!(yaml.starts_with("apiVersion: target.internal/v1alpha1\n"));

    fs::write(dir.0.join("draft.yaml"), yaml).expect("the draft is written");
    let report = target(&dir, &["proposal", "validate", "draft.yaml"]).answer();
    assert!(report.starts_with("valid, incomplete\n"), "{report}");
    assert!(report.contains("To complete it, 4 reasons:"), "{report}");
}

#[test]
fn unknown_ref() {
    let dir = TempDir::store_of("workload-hints");
    for format in FORMATS {
        let error = draft(&dir, "component:default/nope", &["--format", format]).failure();
        assert!(
            error.contains("not found: `component:default/nope`"),
            "{error}"
        );
    }
}

#[test]
fn a_ref_that_is_not_a_target_fails_as_for_the_dossier() {
    let dir = TempDir::store_of("workload-hints");
    for asked in ["group:default/team-web", "component:default/extra-lib"] {
        let error = draft(&dir, asked, &[]).failure();
        assert!(error.contains("invalid: "), "{error}");
    }
}

/// One ref, and no option that names several targets. The routes of the service that speak of a
/// proposal, once there are some, are held to the same.
#[test]
fn no_bulk_form() {
    let dir = TempDir::new();
    let help = target(&dir, &["proposal", "draft", "--help"]).answer();
    assert!(
        help.contains("Usage: target proposal draft [OPTIONS] <ENTITY_REF>\n"),
        "{help}"
    );
    for option in ["--kind", "--system", "--domain", "--owner", "--all"] {
        assert!(!help.contains(option), "{option}: {help}");
    }
    for arguments in [
        &["proposal", "draft"][..],
        &["proposal", "draft", "--label", "potential-spof"],
        &["proposal", "draft", HUB, "component:default/hub-id"],
        &["proposal", "draft", HUB, "--label", "a-label"],
    ] {
        let run = target(&dir, arguments);
        assert_eq!(run.code, Some(2), "{arguments:?}");
        assert_eq!(run.stdout, "", "{arguments:?}");
    }

    let openapi = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../openapi/target.openapi.json");
    let openapi: Value =
        serde_json::from_str(&fs::read_to_string(openapi).expect("the document")).expect("JSON");
    let routes = openapi["paths"].as_object().expect("the routes");
    assert!(!routes.is_empty());
    for (route, operations) in routes
        .iter()
        .filter(|(route, _)| route.contains("proposal"))
    {
        for parameter in operations["get"]["parameters"]
            .as_array()
            .into_iter()
            .flatten()
        {
            assert_ne!(parameter["schema"]["type"], "array", "{route}: {parameter}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// Default label
// ---------------------------------------------------------------------------------------

#[test]
fn two_labels_on_one_hub() {
    let dir = TempDir::store_of("workload-hints");
    let answer = json(&dir, HUB, &[]);
    let data = &answer["data"];
    assert_eq!(data["outcome"], "draft");
    assert_eq!(data["label"], "potential-spof");
    assert_eq!(data["proposal"]["origin"]["labelId"], "potential-spof");
    assert_eq!(data["otherLabels"], serde_json::json!(["fan-in-hub"]));
    // The time of the hints is beside the proposal, never in it.
    assert_eq!(answer["snapshot"]["firstIngestedAt"], INGESTED_AT);
    assert!(!data.to_string().contains("2026-"), "{data}");
}

/// The two formats hold one proposal, with the digest `target proposal validate` prints.
#[test]
fn the_yaml_and_the_json_hold_one_proposal() {
    let dir = TempDir::store_of("workload-hints");
    let yaml = draft(&dir, HUB, &[]).answer();
    let answer = json(&dir, HUB, &[]);
    let proposal = Proposal::from_yaml(&yaml).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        serde_json::to_value(&proposal).expect("a proposal serializes"),
        answer["data"]["proposal"]
    );
    fs::write(dir.0.join("draft.yaml"), yaml).expect("the draft is written");
    let report = target(
        &dir,
        &["proposal", "validate", "draft.yaml", "--format", "json"],
    )
    .answer();
    let report: Value = serde_json::from_str(&report).expect("JSON");
    assert_eq!(report["digest"], answer["data"]["digest"]);
}

// ---------------------------------------------------------------------------------------
// Edge refusal
// ---------------------------------------------------------------------------------------

const BRIDGE: &str = "component:default/l1 technical component:default/r1";

#[test]
fn labelled_edge_of_the_bridge() {
    let dir = TempDir::store_of("bridge");
    let answer = json(&dir, BRIDGE, &[]);
    assert_eq!(answer["data"]["outcome"], "refusal");
    assert_eq!(answer["data"]["reason"], "edge-target");
    assert_eq!(answer["data"]["edgeId"], BRIDGE);
}

#[test]
fn unknown_edge() {
    let dir = TempDir::store_of("bridge");
    let edge = "component:default/r1 technical component:default/l1";
    let error = draft(&dir, edge, &[]).failure();
    assert!(error.contains("not found"), "{error}");
}

// ---------------------------------------------------------------------------------------
// Refusal is a typed answer
// ---------------------------------------------------------------------------------------

#[test]
fn refusal_in_json() {
    let dir = TempDir::store_of("proposal-rows");
    let answer = json(&dir, "resource:default/ledger", &[]);
    let data = answer["data"].as_object().expect("an object");
    assert_eq!(data["outcome"], "refusal");
    assert_eq!(data["reason"], "resource-without-hints");
    assert_eq!(data["targetRef"], "resource:default/ledger");
    assert_eq!(data["label"], "shared-resource");
    assert!(!data.contains_key("proposal"));
    // YAML is the refusal alone, which no reader takes for a proposal.
    let yaml = draft(&dir, "resource:default/ledger", &[]).answer();
    assert!(
        yaml.starts_with("outcome: refusal\nreason: resource-without-hints\n"),
        "{yaml}"
    );
    let read: Value = serde_saphyr::from_str(&yaml).expect("YAML");
    assert_eq!(read, answer["data"]);
    assert!(Proposal::from_yaml(&yaml).is_err());
}

/// The refusals of the fixtures, one for each reason id.
const REFUSALS: [(&str, &str, &[&str], &str); 8] = [
    (
        "proposal-rows",
        "api:default/pay-api",
        &[],
        "multi-provider-api",
    ),
    (
        "proposal-rows",
        "api:default/orphan-api",
        &[],
        "api-without-provider",
    ),
    (
        "proposal-rows",
        "resource:default/ledger",
        &[],
        "resource-without-hints",
    ),
    ("bridge", BRIDGE, &[], "edge-target"),
    (
        "cycle",
        "component:default/x",
        &["--label", "cycle-member"],
        "cycle-member",
    ),
    ("fan-out", "component:default/g", &[], "label-not-supported"),
    (
        "star",
        "resource:default/h",
        &["--label", "potential-spof"],
        "label-not-carried",
    ),
    ("linear-chain", "component:default/a", &[], "no-label"),
];

#[test]
fn two_runs_of_a_refusal() {
    for (fixture, asked, options, reason) in REFUSALS {
        let dir = TempDir::store_of(fixture);
        for format in FORMATS {
            let options = [options, &["--format", format]].concat();
            let [first, second] = [(); 2].map(|()| draft(&dir, asked, &options).answer());
            assert_eq!(first, second, "{asked}");
            assert!(first.contains(reason), "{first}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// Deterministic drafts
// ---------------------------------------------------------------------------------------

#[test]
fn two_runs() {
    let dir = TempDir::store_of("workload-hints");
    for format in FORMATS {
        let [first, second] = ["1", "4"].map(|threads| {
            let options = ["--label", "potential-spof", "--format", format];
            draft(&dir, HUB, &[&options[..], &["--threads", threads]].concat()).answer()
        });
        assert_eq!(first, second, "{format}");
    }
}

fn drafts_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/proposals/drafts")
}

fn golden_path(fixture: &str, entity_ref: &str, extension: &str) -> PathBuf {
    let file = entity_ref.replace([':', '/'], "-");
    drafts_directory()
        .join(fixture)
        .join(format!("{file}.{extension}"))
}

#[test]
fn golden_drafts() {
    let update = std::env::var_os(UPDATE_GOLDEN).is_some_and(|value| value == "1");
    let mut differing = Vec::new();
    let mut expected = Vec::new();
    for (fixture, entity_ref, options) in GOLDEN {
        let dir = TempDir::store_of(fixture);
        for format in FORMATS {
            let options = [options, &["--format", format]].concat();
            let produced = draft(&dir, entity_ref, &options).answer();
            let path = golden_path(fixture, entity_ref, format);
            expected.push(path.clone());
            if update {
                fs::create_dir_all(path.parent().expect("a directory")).expect("created");
                fs::write(&path, produced).expect("the golden file is written");
                continue;
            }
            let golden = fs::read_to_string(&path).unwrap_or_else(|error| {
                panic!(
                    "{}: {error}; write it with {UPDATE_GOLDEN}=1 (see the top of this file)",
                    path.display()
                )
            });
            if golden != produced {
                differing.push(path);
            }
        }
    }
    assert!(
        differing.is_empty(),
        "these drafts differ from their golden files: {differing:#?}\nIf the change is meant, \
         write them again with {UPDATE_GOLDEN}=1 and read the diff."
    );
    expected.sort();
    assert_eq!(
        golden_files_on_disk(),
        expected,
        "a golden file of no target"
    );
}

fn golden_files_on_disk() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(drafts_directory())
        .expect("the golden drafts")
        .map(|entry| entry.expect("a directory entry").path())
        .flat_map(|fixture| fs::read_dir(fixture).expect("a directory for each fixture"))
        .map(|entry| entry.expect("a directory entry").path())
        .collect();
    files.sort();
    files
}

// ---------------------------------------------------------------------------------------
// Generation changes no existing document
// ---------------------------------------------------------------------------------------

/// Every command that reports, in every format, around a draft and a refusal.
#[test]
fn dossier_bytes_around_a_draft() {
    let dir = TempDir::store_of("workload-hints");
    let before = dir.files();
    let snapshot = "latest";
    let reports = || -> Vec<String> {
        let mut reports = Vec::new();
        for command in [
            &["dossier", HUB][..],
            &["targets"],
            &["coverage"],
            &["whatif", "--remove", HUB],
            &["diff", snapshot, snapshot],
        ] {
            for format in ["json", "md", "table"] {
                reports.push(target(&dir, &[command, &["--format", format]].concat()).answer());
            }
        }
        reports
    };
    let first = reports();
    draft(&dir, HUB, &[]).answer();
    draft(&dir, "component:default/u1", &[]).answer();
    assert_eq!(reports(), first);
    assert_eq!(dir.files(), before, "the data directory changed");
}

// ---------------------------------------------------------------------------------------
// Wording of generated text
// ---------------------------------------------------------------------------------------

#[test]
fn forbidden_words_on_every_golden_draft() {
    let mut texts: Vec<(String, String)> = golden_files_on_disk()
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).expect("a golden file is UTF-8");
            (path.display().to_string(), text)
        })
        .collect();
    assert_eq!(texts.len(), GOLDEN.len() * FORMATS.len());
    for (fixture, asked, options, _) in REFUSALS {
        let dir = TempDir::store_of(fixture);
        for format in FORMATS {
            let options = [options, &["--format", format]].concat();
            texts.push((asked.to_owned(), draft(&dir, asked, &options).answer()));
        }
    }
    for (from, text) in texts {
        let lower = text.to_lowercase();
        for word in [
            "redundant",
            "alternative path",
            "fallback",
            "proves",
            "proof",
        ] {
            assert!(!lower.contains(word), "{from}: {word}");
        }
        assert_eq!(
            lower.matches("redundancy").count(),
            text.matches("runtime-redundancy").count(),
            "{from}"
        );
        for (position, _) in text.match_indices("SPOF") {
            assert!(text[..position].ends_with("Potential "), "{from}");
        }
    }
}

/// What an annotation holds cannot drive a terminal, nor write a line of its own.
#[test]
fn an_annotation_is_printed_without_control_characters() {
    let dir = TempDir::new();
    let entities = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage/workload-hints/entities.yaml");
    let text = fs::read_to_string(entities).expect("the fixture").replacen(
        "kubernetes-namespace: \"shop\"",
        "kubernetes-namespace: \"shop\\e[2J\\nsafety: 1\"",
        1,
    );
    let file = dir.0.join("entities.yaml");
    fs::write(&file, text).expect("the file is written");
    dir.ingest(file);
    for format in FORMATS {
        let text = draft(&dir, HUB, &["--format", format]).answer();
        assert!(text.contains("[2J"), "{text}");
        assert!(!text.contains('\u{1b}'), "{text}");
        assert!(!text.contains("\nsafety: 1"), "{text}");
    }
}
