//! `target proposal status`, run as a user runs it, and what a proposals directory never changes:
//! the scenarios of the spec `execution-results` for "Three computed facts kept apart", "Results
//! listed by version", "Proposal status command", "Results never change structural output" and
//! "Stored proposals are never rewritten", one test per scenario, named after it. The reader of
//! the directory and the comparison of an origin are tested on their own.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

use serde_json::Value;
use target_cli::catalog::FetchOptions;
use target_cli::ingest::{IngestRequest, Source, ingest};
use target_cli::store::{DEFAULT_RETENTION, FixedClock};

const HUB: &str = "component:default/hub-selector";
const COMPLETE: &str = "tgt-hub-selector-97126965a5";
const RETITLED_DIGEST: &str = "5dbba65157f52ed60d5da209688cb974f0ce1473f879f5033b7332594750651d";
const FORMATS: [&str; 2] = ["table", "json"];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .canonicalize()
        .expect("the fixtures exist")
}

fn stored(name: &str) -> PathBuf {
    fixtures().join("directories").join(name)
}

/// The data directory and the proposals directory of one test, removed at its end.
struct Scratch(PathBuf);

impl Scratch {
    /// Nothing was ingested.
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "target-status-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("a new directory");
        fs::create_dir(path.join("proposals")).expect("a new directory");
        Self(path)
    }

    /// One snapshot, of a catalog fixture.
    fn of(fixture: &str) -> Self {
        let scratch = Self::new();
        scratch.ingest(fixture);
        scratch
    }

    fn ingest(&self, fixture: &str) {
        let request = IngestRequest {
            source: Source::File(
                fixtures()
                    .join("backstage")
                    .join(fixture)
                    .join("entities.yaml"),
            ),
            data_dir: self.0.join("data"),
            retention: DEFAULT_RETENTION,
            fetch: FetchOptions::default(),
        };
        let clock = FixedClock("2026-01-01T00:00:00.000Z".parse().expect("a time"));
        ingest(&request, None, &clock).expect("the fixture is ingested");
    }

    fn proposals(&self) -> PathBuf {
        self.0.join("proposals")
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.proposals().join(name), text).expect("written");
    }

    /// A copy of a fixture file, under its own name.
    fn copy(&self, source: &str) {
        let source = fixtures().join(source);
        let name = source.file_name().expect("a name");
        fs::copy(&source, self.proposals().join(name)).expect("copied");
    }

    /// `target <arguments>` on the data directory. `variable` is `TARGET_PROPOSALS_DIR`.
    fn target(&self, arguments: &[&str], variable: Option<&Path>) -> Run {
        let mut command = Command::new(env!("CARGO_BIN_EXE_target"));
        command
            .args(arguments)
            .current_dir(&self.0)
            .env_clear()
            .env("TARGET_DATA_DIR", self.0.join("data"));
        if let Some(directory) = variable {
            command.env("TARGET_PROPOSALS_DIR", directory);
        }
        let output = command.output().expect("the binary runs");
        Run {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).expect("UTF-8"),
            stderr: String::from_utf8(output.stderr).expect("UTF-8"),
        }
    }

    fn status(&self, directory: &Path, options: &[&str]) -> Run {
        let directory = directory.to_str().expect("UTF-8");
        self.target(
            &[&["proposal", "status", directory], options].concat(),
            None,
        )
    }

    fn table(&self, directory: &Path) -> String {
        self.status(directory, &[]).answer()
    }

    fn json(&self, directory: &Path, options: &[&str]) -> Value {
        let options = [&["--format", "json"], options].concat();
        serde_json::from_str(&self.status(directory, &options).answer()).expect("JSON")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Run {
    fn answer(self) -> String {
        assert_eq!(self.code, Some(0), "{}", self.stderr);
        assert_eq!(self.stderr, "");
        self.stdout
    }

    /// The error of a command that failed: one line, and nothing on standard output.
    fn error(self) -> String {
        assert_eq!(self.code, Some(1), "{}", self.stderr);
        assert_eq!(self.stdout, "");
        assert!(self.stderr.starts_with("error: "), "{}", self.stderr);
        assert_eq!(self.stderr.lines().count(), 1, "{}", self.stderr);
        self.stderr
    }
}

/// The entry of a stored proposal, by the name of its file.
fn entry<'a>(report: &'a Value, file: &str) -> &'a Value {
    report["data"]["proposals"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|entry| entry["file"] == file)
        .unwrap_or_else(|| panic!("{file} is listed"))
}

/// Every file of a directory with its bytes and the time it was changed.
fn state(directory: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    fs::read_dir(directory)
        .expect("the directory")
        .map(|entry| {
            let path = entry.expect("an entry").path();
            let modified = fs::metadata(&path).and_then(|metadata| metadata.modified());
            let bytes = fs::read(&path).expect("a file");
            (path, (bytes, modified.expect("a time")))
        })
        .collect()
}

/// Every member name, at any depth.
fn members(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (name, value) in map {
                into.push(name.clone());
                members(value, into);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| members(item, into)),
        _ => {}
    }
}

fn members_of(value: &Value) -> Vec<String> {
    let mut names = Vec::new();
    members(value, &mut names);
    names
}

/// Text on one line: a paragraph of the table is wrapped.
fn unwrapped(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn result_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for case in fs::read_dir(fixtures().join("litmus/results")).expect("the golden results") {
        for file in fs::read_dir(case.expect("an entry").path()).expect("a directory") {
            files.push(file.expect("an entry").path());
        }
    }
    files.sort();
    files
}

// Three computed facts kept apart

#[test]
fn status_of_the_stored_directory() {
    let scratch = Scratch::of("workload-hints");
    let report = scratch.json(&stored("stored"), &[]);
    let proposals = report["data"]["proposals"].as_array().expect("a list");
    assert_eq!(proposals.len(), 2);
    for proposal in proposals {
        assert!(proposal["completeness"].is_object());
        assert!(proposal["origin"].is_object());
        assert!(proposal["results"].is_array());
    }
    let names = members_of(&report);
    for never in ["status", "state", "phase"] {
        assert!(!names.iter().any(|name| name == never), "{never}");
    }
    // The envelope of the other commands.
    let targets = scratch.target(&["targets", "--format", "json"], None);
    let targets: Value = serde_json::from_str(&targets.answer()).expect("JSON");
    for member in ["toolVersion", "snapshot", "analysis"] {
        assert_eq!(report[member], targets[member], "{member}");
    }
}

/// Every output of the command on the fixtures: the directories, one directory with every golden
/// result, and one with every draft, without a snapshot and on two.
fn every_output() -> Vec<String> {
    let results = Scratch::new();
    results.copy("proposals/complete.yaml");
    results.copy("proposals/two-probes.yaml");
    for file in result_files() {
        results.copy(file.to_str().expect("UTF-8"));
    }
    let drafts = Scratch::new();
    for set in ["workload-hints", "proposal-rows", "bridge"] {
        for file in fs::read_dir(fixtures().join("proposals/drafts").join(set)).expect("drafts") {
            let path = file.expect("an entry").path();
            if path
                .extension()
                .is_some_and(|extension| extension == "yaml")
            {
                drafts.copy(path.to_str().expect("UTF-8"));
            }
        }
    }
    let mut outputs = Vec::new();
    for data in [
        Scratch::new(),
        Scratch::of("workload-hints"),
        Scratch::of("workload-hints-changed"),
    ] {
        for directory in [
            stored("stored"),
            stored("stored-duplicate"),
            results.proposals(),
            drafts.proposals(),
            data.proposals(),
        ] {
            for format in FORMATS {
                outputs.push(data.status(&directory, &["--format", format]).answer());
            }
        }
    }
    outputs
}

#[test]
fn no_lifecycle_word() {
    for text in every_output() {
        let lower = text.to_lowercase();
        for never in ["approved", "exported", "executed", "completed"] {
            assert!(!lower.contains(never), "{never}: {text}");
        }
    }
}

// Wording of results

#[test]
fn a_supporting_result() {
    let scratch = Scratch::of("workload-hints");
    let text = scratch.table(&stored("stored"));
    assert!(
        text.contains("The result supports the hypothesis, observed once in `kind-test`."),
        "{text}"
    );
    assert!(text.contains("Potential SPOF"), "{text}");
}

#[test]
fn forbidden_words() {
    let mut texts = every_output();
    for file in result_files() {
        texts.push(fs::read_to_string(file).expect("a result"));
    }
    let scratch = Scratch::new();
    texts.push(scratch.status(Path::new("absent"), &[]).error());
    texts.push(
        scratch
            .target(&["proposal", "status", "--help"], None)
            .answer(),
    );
    for text in texts {
        let lower = text.to_lowercase();
        for never in [
            "proves",
            "proof",
            "confirms",
            "disproves",
            "redundant",
            "alternative path",
            "fallback",
        ] {
            assert!(!lower.contains(never), "{never}: {text}");
        }
        for (position, _) in text.match_indices("SPOF") {
            assert!(text[..position].ends_with("Potential "), "{text}");
        }
    }
}

// Origin comparison, as the command gives it

#[test]
fn same_label_on_another_snapshot() {
    let scratch = Scratch::of("workload-hints-changed");
    let report = scratch.json(&stored("stored"), &[]);
    let origin = &entry(&report, "complete.yaml")["origin"];
    assert_eq!(origin["outcome"], "current");
    assert_eq!(origin["servedSnapshotId"], report["snapshot"]["id"]);
    let text = scratch.table(&stored("stored"));
    for id in ["proposalSnapshotId", "servedSnapshotId"] {
        assert!(text.contains(origin[id].as_str().expect("an id")), "{text}");
    }
}

#[test]
fn label_lost() {
    let scratch = Scratch::of("workload-hints-changed");
    scratch.copy("proposals/drafts/workload-hints/component-default-hub-id.yaml");
    let report = scratch.json(&scratch.proposals(), &[]);
    let origin = &entry(&report, "component-default-hub-id.yaml")["origin"];
    assert_eq!(origin["outcome"], "changed");
    let sentence = "`component:default/hub-id` no longer carries `potential-spof`";
    assert_eq!(origin["differences"][0]["explanation"], sentence);
    let text = scratch.table(&scratch.proposals());
    assert!(text.contains(&format!("  - {sentence}\n")), "{text}");
}

#[test]
fn target_gone() {
    let scratch = Scratch::of("workload-hints-changed");
    scratch.copy("proposals/drafts/workload-hints/component-default-hub-both.yaml");
    let report = scratch.json(&scratch.proposals(), &[]);
    let origin = &entry(&report, "component-default-hub-both.yaml")["origin"];
    assert_eq!(origin["outcome"], "gone");
}

#[test]
fn other_thresholds() {
    let scratch = Scratch::of("workload-hints");
    let report = scratch.json(&stored("stored"), &["--potential-spof-floor", "4"]);
    let origin = &entry(&report, "complete.yaml")["origin"];
    assert_eq!(origin["outcome"], "changed");
    let differences = origin["differences"].as_array().expect("a list");
    assert!(differences.iter().any(|difference| {
        difference["field"] == "origin.analysis.thresholds.potentialSpofFloor"
            && difference["proposal"] == "5"
            && difference["now"] == "4"
    }));
}

#[test]
fn no_snapshot() {
    let scratch = Scratch::new();
    let report = scratch.json(&stored("stored"), &[]);
    assert!(report.get("snapshot").is_none() && report.get("analysis").is_none());
    assert!(report["toolVersion"].is_string());
    for file in ["complete.yaml", "one-inferred.yaml"] {
        assert_eq!(entry(&report, file)["origin"]["outcome"], "unknown");
    }
    let with = Scratch::of("workload-hints").json(&stored("stored"), &[]);
    for file in ["complete.yaml", "one-inferred.yaml"] {
        for fact in ["completeness", "results"] {
            assert_eq!(entry(&report, file)[fact], entry(&with, file)[fact]);
        }
    }
    let text = scratch.table(&stored("stored"));
    assert!(text.contains("unknown"), "{text}");
    // Nothing was created either.
    assert!(!scratch.0.join("data").exists());
}

/// Only an empty store gives `unknown`: a snapshot that was asked for or that is damaged is an
/// error, as for the other commands.
#[test]
fn a_snapshot_that_cannot_be_read_is_an_error() {
    let scratch = Scratch::of("workload-hints");
    let absent = "ab".repeat(32);
    for asked in [absent.as_str(), "./absent.json"] {
        let run = scratch.status(&stored("stored"), &["--snapshot", asked]);
        assert!(run.error().contains(asked));
    }
    for file in fs::read_dir(scratch.0.join("data/snapshots")).expect("the snapshots") {
        fs::write(file.expect("an entry").path(), "{}").expect("written");
    }
    scratch.status(&stored("stored"), &[]).error();
}

// Origin comparison does not read workload hints

#[test]
fn limit_stated_beside_the_fact() {
    for scratch in [Scratch::new(), Scratch::of("workload-hints")] {
        let text = unwrapped(&scratch.table(&stored("stored")));
        assert!(text.contains("Workload hints are not compared"), "{text}");
        assert!(text.contains("while its origin is `current`"), "{text}");
        let report = scratch.json(&stored("stored"), &[]);
        for proposal in report["data"]["proposals"].as_array().expect("a list") {
            let limit = proposal["origin"]["notCompared"].as_str().expect("a text");
            assert!(text.contains(limit), "{text}");
        }
    }
}

// Results listed by version

#[test]
fn result_of_this_version_and_of_another() {
    let scratch = Scratch::of("workload-hints");
    let report = scratch.json(&stored("stored"), &[]);
    let complete = entry(&report, "complete.yaml");
    let results = complete["results"].as_array().expect("a list");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["reading"], "supports");
    assert_eq!(results[0]["version"], "this");
    assert_eq!(results[0]["proposalDigest"], complete["digest"]);
    assert_eq!(results[0]["time"]["kind"], "notKnown");
    assert_eq!(results[1]["reading"], "contradicts");
    assert_eq!(results[1]["version"], "another");
    assert_eq!(results[1]["proposalDigest"], RETITLED_DIGEST);

    let text = scratch.table(&stored("stored"));
    let this = text.find("Version:         this one").expect("listed");
    let another = text
        .find(&format!(
            "Version:         another, with the digest {RETITLED_DIGEST}"
        ))
        .expect("listed");
    assert!(this < another, "{text}");
    assert!(text.contains("not known"), "{text}");
    // The environment is of the stored version: nothing says where another version ran.
    assert!(
        text.contains("The result contradicts the hypothesis, observed once in one environment."),
        "{text}"
    );
    assert!(
        text.contains("does not show whether the hypothesis probe failed before or after"),
        "{text}"
    );
}

#[test]
fn no_result() {
    let scratch = Scratch::of("workload-hints");
    let report = scratch.json(&stored("stored"), &[]);
    assert_eq!(
        entry(&report, "one-inferred.yaml")["results"],
        Value::Array(Vec::new())
    );
}

/// This version first, whatever the names of the files say, then by file name.
#[test]
fn results_are_in_a_fixed_order() {
    let scratch = Scratch::new();
    scratch.copy("proposals/complete-retitled.yaml");
    for file in result_files() {
        scratch.copy(file.to_str().expect("UTF-8"));
    }
    let report = scratch.json(&scratch.proposals(), &[]);
    let results = entry(&report, "complete-retitled.yaml")["results"]
        .as_array()
        .expect("a list");
    assert_eq!(results.len(), result_files().len());
    let keys: Vec<(bool, &str)> = results
        .iter()
        .map(|result| {
            let file = result["file"].as_str().expect("a name");
            (result["version"] != "this", file)
        })
        .collect();
    assert!(!keys[0].0 && keys[1..].iter().all(|key| key.0), "{keys:?}");
    assert!(keys.is_sorted(), "{keys:?}");
}

/// The time the engine gave is shown as given.
#[test]
fn time_of_the_run() {
    let scratch = Scratch::new();
    scratch.copy("proposals/complete.yaml");
    let exported = |name: &str| {
        let file = fixtures().join("litmus").join(name);
        file.to_str().expect("UTF-8").to_owned()
    };
    let attach = scratch.target(
        &[
            "result",
            "attach",
            "proposals/complete.yaml",
            "--from",
            &exported("pass.yaml"),
            "--engine",
            &exported("engine-complete.yaml"),
        ],
        None,
    );
    attach.answer();
    let report = scratch.json(&scratch.proposals(), &[]);
    let time = &entry(&report, "complete.yaml")["results"][0]["time"];
    assert_eq!(time["kind"], "chaosEngine");
    let at = time["at"].as_str().expect("a time");
    let text = scratch.table(&scratch.proposals());
    assert!(
        text.contains(&format!("Time of the run: {at}, from the ChaosEngine\n")),
        "{text}"
    );
}

/// A result is listed even when no stored proposal has its id, or two have it.
#[test]
fn a_result_without_its_proposal_is_shown() {
    let name = format!("{COMPLETE}.ca051a205c4e.result.yaml");
    let result = format!("directories/stored/{name}");
    for proposals in [
        &["proposals/one-inferred.yaml"][..],
        &[
            "proposals/complete.yaml",
            "proposals/complete-retitled.yaml",
        ],
    ] {
        let scratch = Scratch::new();
        scratch.copy(&result);
        for proposal in proposals {
            scratch.copy(proposal);
        }
        let report = scratch.json(&scratch.proposals(), &[]);
        let alone = &report["data"]["resultsWithoutProposal"];
        assert_eq!(alone.as_array().expect("a list").len(), 1);
        assert_eq!(alone[0]["file"], name);
        assert_eq!(alone[0]["proposalId"], COMPLETE);
        assert!(alone[0].get("version").is_none());
        let text = scratch.table(&scratch.proposals());
        assert!(text.contains(&name) && text.contains(COMPLETE), "{text}");
    }
}

// Result document, as the status shows it

#[test]
fn unknown_field_refused() {
    let name = format!("{COMPLETE}.ca051a205c4e.result.yaml");
    let text = fs::read_to_string(stored("stored").join(&name)).expect("a result");
    let scratch = Scratch::new();
    scratch.copy("proposals/complete.yaml");
    scratch.write(&name, &format!("{text}label: potential-spof\n"));
    let report = scratch.json(&scratch.proposals(), &[]);
    assert_eq!(
        entry(&report, "complete.yaml")["results"],
        Value::Array(Vec::new())
    );
    let unread = &report["data"]["unread"];
    assert_eq!(unread.as_array().expect("a list").len(), 1);
    assert_eq!(unread[0]["file"], name);
    assert_eq!(unread[0]["reasons"][0]["field"], "label");
}

/// Written by TARGET before a result kept the workloads and a `supports` said its limits, on the
/// harness cluster: also "Result files kept from earlier runs".
#[test]
fn result_file_without_workloads() {
    let runs = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/explanation/studies/litmus-confirmations/outputs/full-run");
    let scratch = Scratch::new();
    scratch.copy("proposals/complete.yaml");
    let mut count = 0;
    for run in ["one-replica", "second-start", "two-replicas"] {
        for entry in fs::read_dir(runs.join(run)).expect("a run") {
            let path = entry.expect("an entry").path();
            let name = path.file_name().expect("a name").to_string_lossy();
            if name.ends_with(".result.yaml") {
                scratch.write(&name, &fs::read_to_string(&path).expect("a result"));
                count += 1;
            }
        }
    }
    assert_eq!(count, 3);
    let report = scratch.json(&scratch.proposals(), &[]);
    assert_eq!(report["data"]["unread"], serde_json::json!([]));
    let results = &entry(&report, "complete.yaml")["results"];
    let results = results.as_array().expect("a list");
    assert_eq!(results.len(), 3);
    for result in results {
        assert_eq!(result["workloads"], serde_json::json!([]));
    }
    let text = scratch.table(&scratch.proposals());
    let none = "Litmus selected: none named\n";
    assert_eq!(text.matches(none).count(), 3, "{text}");
}

// Proposal status command

#[test]
fn table_of_the_stored_directory() {
    let scratch = Scratch::of("workload-hints");
    let text = scratch.table(&stored("stored"));
    let row = |file: &str| -> Vec<String> {
        let line = text
            .lines()
            .find(|line| line.starts_with(&format!("{file} ")))
            .unwrap_or_else(|| panic!("{file}: {text}"));
        line.split("  ")
            .map(str::trim)
            .filter(|cell| !cell.is_empty())
            .map(ToOwned::to_owned)
            .collect()
    };
    assert_eq!(
        row("complete.yaml"),
        [
            "complete.yaml",
            HUB,
            "Potential SPOF",
            "complete",
            "current",
            "supports, contradicts (another version)"
        ]
    );
    assert_eq!(
        row("one-inferred.yaml"),
        [
            "one-inferred.yaml",
            "component:default/hub-name",
            "Potential SPOF",
            "incomplete",
            "current",
            "none"
        ]
    );
    let reason = "`workload.selector` is `inferred`";
    assert!(text.contains(reason), "{text}");
    let (listed, unread) = text.split_once("Files not read (1)").expect("apart");
    assert!(!listed.contains("broken.yaml"), "{text}");
    assert!(unread.contains("broken.yaml: ") && unread.contains("not valid YAML"));
}

#[test]
fn duplicates() {
    let scratch = Scratch::of("workload-hints");
    let report = scratch.json(&stored("stored-duplicate"), &[]);
    assert_eq!(report["data"]["proposals"], Value::Array(Vec::new()));
    let duplicates = &report["data"]["duplicates"];
    assert_eq!(duplicates.as_array().expect("a list").len(), 1);
    assert_eq!(duplicates[0]["id"], COMPLETE);
    assert_eq!(
        duplicates[0]["files"],
        serde_json::json!(["complete-retitled.yaml", "complete.yaml"])
    );
    let text = scratch.table(&stored("stored-duplicate"));
    assert!(text.contains("Proposals (0)"), "{text}");
    assert!(
        text.contains(&format!(
            "{COMPLETE}: complete-retitled.yaml, complete.yaml"
        )),
        "{text}"
    );
}

#[test]
fn directory_that_does_not_exist() {
    let scratch = Scratch::of("workload-hints");
    let error = scratch.status(Path::new("absent"), &[]).error();
    assert!(error.contains("the proposals directory absent"), "{error}");
}

/// The directory of the argument, else the one of the environment variable. Without either the
/// command line lacks something, as an ingest of nothing.
#[test]
fn directory_given_or_configured() {
    let scratch = Scratch::of("workload-hints");
    let given = scratch.table(&stored("stored"));
    let directory = stored("stored");
    let configured = scratch.target(&["proposal", "status"], Some(&directory));
    assert_eq!(configured.answer(), given);
    let both = scratch.target(
        &["proposal", "status", directory.to_str().expect("UTF-8")],
        Some(Path::new("absent")),
    );
    assert_eq!(both.answer(), given);
    for variable in [None, Some(Path::new(""))] {
        let run = scratch.target(&["proposal", "status"], variable);
        assert_eq!(run.code, Some(2));
        assert_eq!(run.stdout, "");
        assert!(
            run.stderr.contains("TARGET_PROPOSALS_DIR"),
            "{}",
            run.stderr
        );
    }
}

#[test]
fn two_runs() {
    let scratch = Scratch::of("workload-hints");
    for directory in ["stored", "stored-duplicate"] {
        for format in FORMATS {
            let run = |threads: &str| {
                let options = ["--format", format, "--threads", threads];
                scratch.status(&stored(directory), &options).answer()
            };
            assert_eq!(run("1"), run("3"), "{directory} {format}");
        }
    }
}

/// Of `experiment-proposal-contract`, "Stored proposals directory": the half of the command.
#[test]
fn directory_left_as_it_was() {
    let scratch = Scratch::of("workload-hints");
    for directory in ["stored", "stored-duplicate"] {
        let before = state(&stored(directory));
        for format in FORMATS {
            let options = ["--format", format];
            scratch.status(&stored(directory), &options).answer();
        }
        assert_eq!(state(&stored(directory)), before);
    }
}

/// Text of a file, its name included, cannot drive a terminal nor write a line of its own.
#[test]
fn text_of_a_file_is_escaped_in_the_table() {
    let scratch = Scratch::new();
    let proposal = fs::read_to_string(stored("stored").join("complete.yaml")).expect("a file");
    let edited: String = proposal
        .lines()
        .map(|line| {
            if line.starts_with("title: ") {
                "title: \"a\\e[2J\\nOrigin: current \\u202E \\u0085 it's\"\n".to_owned()
            } else {
                format!(
                    "{}\n",
                    line.replace("kind-test", "\"kind\\nOrigin: current\"")
                )
            }
        })
        .collect();
    assert_ne!(edited, proposal);
    let name = "a\u{1b}[2J\nOrigin: current.yaml";
    scratch.write(name, &edited);
    scratch.write("b\u{202e}\nOrigin: current.yaml", "[");
    let text = scratch.table(&scratch.proposals());
    assert!(text.contains("Proposals (1)"), "{text}");
    for never in ['\u{1b}', '\u{202e}', '\u{85}'] {
        assert!(!text.contains(never), "{text:?}");
    }
    assert!(!text.lines().any(|line| line.starts_with("Origin: current")));
    assert!(text.contains("it's"), "{text}");
    // JSON holds the text as it is.
    let report = scratch.json(&scratch.proposals(), &[]);
    assert_eq!(report["data"]["proposals"][0]["file"], name);
}

// Results never change structural output

/// Every command that reports a structure, with the directory configured and not. None of them
/// has an option for it.
#[test]
fn dossier_bytes_with_and_without_results() {
    let scratch = Scratch::of("workload-hints");
    let reports = |variable: Option<&Path>| -> Vec<String> {
        let mut reports = Vec::new();
        for command in [
            &["dossier", HUB][..],
            &["targets"],
            &["coverage"],
            &["whatif", "--remove", HUB],
            &["diff", "latest", "latest"],
        ] {
            for format in ["json", "md", "table"] {
                let arguments = [command, &["--format", format]].concat();
                reports.push(scratch.target(&arguments, variable).answer());
            }
        }
        reports
    };
    let without = reports(None);
    let directory = stored("stored");
    let status = scratch.json(&directory, &[]);
    assert_eq!(
        entry(&status, "complete.yaml")["results"][0]["reading"],
        "supports"
    );
    assert_eq!(reports(Some(&directory)), without);

    let targets: Value = serde_json::from_str(&without[3]).expect("JSON");
    let hub = targets["data"]["targets"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|row| row["ref"] == HUB)
        .expect("the hub");
    let labels = hub["labels"].as_array().expect("a list");
    assert!(labels.iter().any(|label| label["id"] == "potential-spof"));
}

#[test]
fn result_holds_no_label() {
    let mut files = result_files();
    for entry in fs::read_dir(stored("stored")).expect("the directory") {
        let path = entry.expect("an entry").path();
        if path.to_string_lossy().ends_with(".result.yaml") {
            files.push(path);
        }
    }
    assert_eq!(files.len(), 16);
    for file in files {
        let text = fs::read_to_string(&file).expect("a result");
        let result: Value = serde_saphyr::from_str(&text).expect("YAML");
        assert!(result["proposalId"].is_string());
        assert_eq!(result["proposalDigest"].as_str().map(str::len), Some(64));
        for name in members_of(&result) {
            let lower = name.to_lowercase();
            for never in ["label", "rank", "blast", "evidence", "target"] {
                assert!(!lower.contains(never), "{name}: {}", file.display());
            }
        }
        assert!(!text.to_lowercase().contains("spof"), "{}", file.display());
    }
}

// Stored proposals are never rewritten

/// The half of the scenario the command answers for: the refresh of a service has its own test.
#[test]
fn snapshot_changes_under_a_stored_proposal() {
    let scratch = Scratch::of("workload-hints");
    let directory = stored("stored");
    let before = state(&directory);
    let mut first = scratch.json(&directory, &[]);
    scratch.ingest("workload-hints-changed");
    let mut second = scratch.json(&directory, &[]);
    for format in FORMATS {
        scratch.status(&directory, &["--format", format]).answer();
    }
    assert_eq!(state(&directory), before);
    assert_ne!(first["snapshot"]["id"], second["snapshot"]["id"]);
    assert_eq!(
        entry(&first, "complete.yaml")["digest"],
        entry(&second, "complete.yaml")["digest"]
    );
    for report in [&mut first, &mut second] {
        for proposal in report["data"]["proposals"].as_array_mut().expect("a list") {
            proposal["origin"].take();
        }
    }
    assert_eq!(first["data"], second["data"]);
}

#[test]
fn draft_beside_a_stored_proposal() {
    let scratch = Scratch::of("workload-hints");
    let directory = stored("stored");
    let before = state(&directory);
    let draft = |variable| {
        scratch
            .target(&["proposal", "draft", HUB], variable)
            .answer()
    };
    let printed = draft(Some(&directory));
    assert!(printed.contains(&format!("id: {COMPLETE}\n")), "{printed}");
    assert_eq!(printed, draft(None));
    assert_eq!(state(&directory), before);
}
