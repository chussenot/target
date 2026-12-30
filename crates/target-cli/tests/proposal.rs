//! `target proposal validate`: the scenarios of "Proposal validate command" of
//! `experiment-proposal-contract`, and those of its other requirements that speak of what the
//! command prints.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const DIGEST_CHARACTERS: usize = 64;

fn set() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/proposals")
}

fn path_of(name: &str) -> PathBuf {
    let extension = if name == "complete-json" {
        "json"
    } else {
        "yaml"
    };
    set().join(format!("{name}.{extension}"))
}

/// Every file of the set, `invalid/` included, sorted.
fn every_file() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = [set(), set().join("invalid")]
        .into_iter()
        .flat_map(|directory| fs::read_dir(directory).expect("the set exists"))
        .map(|entry| entry.expect("a readable entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|kind| kind == "yaml" || kind == "json")
        })
        .collect();
    files.sort();
    files
}

/// Runs in an empty directory, with a data directory that does not exist.
fn validate(file: &Path, options: &[&str]) -> Output {
    let directory = Scratch::new();
    let output = Command::new(env!("CARGO_BIN_EXE_target"))
        .args(["proposal", "validate"])
        .arg(file)
        .args(options)
        .current_dir(&directory.0)
        .env("TARGET_DATA_DIR", directory.0.join("none"))
        .output()
        .expect("the binary runs");
    let left = fs::read_dir(&directory.0).expect("the directory").count();
    assert_eq!(left, 0, "the command wrote a file");
    output
}

/// A directory of one test, removed at its end.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "target-proposal-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("a new directory");
        Self(path)
    }

    fn file(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("the file is written");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("UTF-8")
}

/// The JSON of a run, with its exit status held to its verdict.
fn report(file: &Path) -> Value {
    let output = validate(file, &["--format", "json"]);
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    let valid = report["verdict"] == "valid";
    assert_eq!(output.status.code(), Some(i32::from(!valid)), "{report}");
    if valid {
        assert_eq!(stderr(&output), "");
    } else {
        assert_one_error_line(&output);
    }
    report
}

fn assert_one_error_line(output: &Output) {
    let error = stderr(output);
    assert!(error.starts_with("error:"), "{error}");
    assert_eq!(error.lines().count(), 1, "{error}");
    assert!(error.ends_with('\n'), "{error}");
}

fn fields(report: &Value) -> Vec<&str> {
    report["reasons"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|reason| reason["field"].as_str().expect("a path"))
        .collect()
}

// ---------------------------------------------------------------------------------------
// Proposal validate command
// ---------------------------------------------------------------------------------------

#[test]
fn valid_and_incomplete() {
    let output = validate(&path_of("draft-as-generated"), &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    let digest = report(&path_of("draft-as-generated"))["digest"].clone();
    assert_eq!(
        stdout(&output),
        format!(
            "valid, incomplete\n\
             id:     tgt-hub-selector-97126965a5\n\
             digest: {}\n\
             \n\
             To complete it, 4 reasons:\n\
             \x20 - `workload.environment` is `missing`: a person must supply it\n\
             \x20 - `workload.kind` is `missing`: a person must supply it\n\
             \x20 - `workload.serviceAccount` is `missing`: a person must supply it\n\
             \x20 - `validation.probes[0].url` is `missing`: a person must supply it\n\
             \n\
             TARGET records no approval: `safety.approvalRequired` is a declaration for whoever \
             runs the experiment.\n",
            digest.as_str().expect("a digest")
        )
    );
}

#[test]
fn invalid() {
    let output = validate(&path_of("invalid/unknown-field"), &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_one_error_line(&output);
    let text = stdout(&output);
    assert!(text.starts_with("invalid\n"), "{text}");
    assert!(
        text.contains("`workload.replicas` is not a field"),
        "{text}"
    );
    let report = report(&path_of("invalid/unknown-field"));
    assert_eq!(report["verdict"], "invalid");
    assert_eq!(fields(&report), ["workload.replicas"]);
    // Nothing is said of a document that is not a proposal but why it is not one.
    for absent in ["id", "digest", "completeness"] {
        assert!(report.get(absent).is_none(), "{report}");
    }
}

#[test]
fn no_data_directory() {
    for options in [&[][..], &["--format", "json"]] {
        let [first, second] = [(); 2].map(|()| validate(&path_of("complete"), options));
        assert_eq!(first.status.code(), Some(0));
        assert!(!first.stdout.is_empty());
        assert_eq!(first.stdout, second.stdout);
        assert_eq!(first.stderr, second.stderr);
    }
}

#[test]
fn every_reason_is_given_shape_and_rules() {
    let scratch = Scratch::new();
    let text = fs::read_to_string(path_of("complete"))
        .expect("the fixture")
        .replacen("  kind: deployment", "  kind: cronjob\n  replicas: 3", 1)
        .replacen("durationSeconds: 30", "durationSeconds: 30.5", 1)
        .replacen("/health", "/health?token=secret", 1)
        .replacen("id: tgt", "id: other", 1);
    let file = scratch.file("proposal.yaml", text);
    assert_eq!(
        fields(&report(&file)),
        [
            "workload.kind",
            "workload.replicas",
            "fault.durationSeconds",
            "id",
            "validation.probes[0].url",
        ]
    );
    let output = validate(&file, &[]);
    assert!(stderr(&output).contains("5 reasons"), "{}", stderr(&output));
    assert!(!stdout(&output).contains("secret"));
}

#[test]
fn a_file_that_cannot_be_read() {
    let scratch = Scratch::new();
    let two = fs::read_to_string(path_of("complete")).expect("the fixture");
    for (file, why) in [
        (scratch.0.join("none.yaml"), "the file cannot be read"),
        (scratch.0.clone(), "the file cannot be read"),
        (scratch.file("bytes.yaml", [0xff, 0xfe, 0xfd]), "not UTF-8"),
        (scratch.file("open.yaml", "id: ["), "not valid YAML"),
        (scratch.file("open.json", "{"), "not valid JSON"),
        (
            scratch.file("two.yaml", format!("{two}---\n{two}")),
            "several YAML documents",
        ),
        (
            scratch.file("large.yaml", "#".repeat(300_000)),
            "300000 bytes, more than the 262144 that are read",
        ),
    ] {
        let report = report(&file);
        assert_eq!(report["verdict"], "unreadable", "{report}");
        assert_eq!(fields(&report), [""]);
        let message = report["reasons"][0]["message"].as_str().expect("text");
        assert!(message.contains(why), "{message}");
        assert!(stdout(&validate(&file, &[])).contains(why));
    }
}

/// `.json`, in any case, is read as JSON, and everything else as YAML.
#[test]
fn the_extension_says_the_form() {
    let scratch = Scratch::new();
    let yaml = fs::read(path_of("complete")).expect("the fixture");
    for name in ["a.yaml", "a.yml", "a"] {
        assert_eq!(report(&scratch.file(name, &yaml))["verdict"], "valid");
    }
    assert_eq!(
        report(&scratch.file("a.JSON", &yaml))["verdict"],
        "unreadable"
    );
}

#[test]
fn a_command_line_that_cannot_be_read() {
    for arguments in [
        &["proposal"][..],
        &["proposal", "validate"],
        &["proposal", "validate", "a", "b"],
        &["proposal", "validate", "a", "--format", "table"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_target"))
            .args(arguments)
            .output()
            .expect("the binary runs");
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(output.stdout.is_empty(), "{arguments:?}");
    }
}

// ---------------------------------------------------------------------------------------
// The document, its id and its digest
// ---------------------------------------------------------------------------------------

#[test]
fn the_complete_fixture_is_valid() {
    let report = report(&path_of("complete"));
    let digest = report["digest"].as_str().expect("a digest");
    assert_eq!(digest.len(), DIGEST_CHARACTERS);
    assert_eq!(
        report,
        json!({
            "verdict": "valid",
            "id": "tgt-hub-selector-97126965a5",
            "digest": digest,
            "completeness": "complete",
            "reasons": [],
            "approvalRequired": true,
            "approval": report["approval"],
        })
    );
    let text = stdout(&validate(&path_of("complete"), &[]));
    assert!(text.starts_with("valid, complete\n"), "{text}");
    assert!(text.contains("tgt-hub-selector-97126965a5"), "{text}");
    assert!(text.contains(digest), "{text}");
    // Printed, not stored.
    let file = fs::read_to_string(path_of("complete")).expect("the fixture");
    assert!(!file.contains(digest) && !file.contains("digest"));
}

#[test]
fn same_proposal_in_two_forms_and_a_change_of_title() {
    let [yaml, json, retitled] =
        ["complete", "complete-json", "complete-retitled"].map(|name| report(&path_of(name)));
    assert_eq!(yaml, json);
    assert_eq!(yaml["id"], retitled["id"]);
    assert_ne!(yaml["digest"], retitled["digest"]);
}

#[test]
fn id_that_does_not_follow_from_the_origin() {
    let text = stdout(&validate(&path_of("invalid/wrong-id"), &[]));
    assert!(text.contains("tgt-hub-selector-97126965a5"), "{text}");
}

#[test]
fn environment_outside_the_proposals_own_list() {
    let report = report(&path_of("environment-unlisted"));
    assert_eq!(report["completeness"], "incomplete");
    assert_eq!(fields(&report), ["workload.environment"]);
}

// ---------------------------------------------------------------------------------------
// What no output says
// ---------------------------------------------------------------------------------------

#[test]
fn approval_is_declared_not_recorded() {
    for options in [&[][..], &["--format", "json"]] {
        let text = stdout(&validate(&path_of("complete"), options));
        assert!(text.contains("TARGET records no approval"), "{text}");
    }
}

/// Every file of the set, in both formats.
#[test]
fn no_output_holds_a_secret_or_says_approved() {
    let files = every_file();
    assert!(files.len() > 30);
    for file in files {
        for options in [&[][..], &["--format", "json"]] {
            let output = validate(&file, options);
            let text = format!("{}{}", stdout(&output), stderr(&output)).to_lowercase();
            for word in [
                "secret",
                "not-a-real-token",
                "approved",
                "redundan",
                "fallback",
            ] {
                assert!(!text.contains(word), "{}: {word}", file.display());
            }
        }
    }
}

/// What a file holds cannot drive a terminal, nor write a line of its own.
#[test]
fn the_text_of_a_file_is_printed_on_one_line_without_control_characters() {
    let scratch = Scratch::new();
    let text = fs::read_to_string(path_of("complete")).expect("the fixture");
    for text in [
        text.replacen("title:", "\"\\e[2J\\nvalid, complete\": 1\ntitle:", 1),
        text.replacen(
            "environment: kind-test",
            "environment: \"prd\\e[2J\\nvalid, complete\"",
            1,
        ),
    ] {
        let output = validate(&scratch.file("proposal.yaml", text), &[]);
        let text = stdout(&output);
        assert!(!text.contains('\u{1b}'), "{text}");
        assert!(!text.contains("\nvalid, complete"), "{text}");
        assert!(text.contains("\\nvalid, complete"), "{text}");
    }
}
