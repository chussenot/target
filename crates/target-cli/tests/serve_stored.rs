//! `target serve`: the stored proposals, their packages and their results over HTTP, one test per
//! scenario, named after it. The service runs in process on a data directory of fixtures and reads
//! a directory of `fixtures/directories`, or one a test makes; where a scenario compares with the
//! command, the binary runs on the same data.
//!
//! | Requirement of `http-api` | Tests |
//! |---|---|
//! | Read-only GET endpoint set | `write_method_refused_on_the_proposal_routes` |
//! | Response envelope | `proposal_routes_that_depend_on_the_snapshot` |
//! | Stored proposals list endpoint | `stored_directory`, `filter_by_target`, `unknown_ref_in_the_filter`, `stored_proposal_whose_target_left_the_snapshot`, and `a_filter_keeps_what_is_not_a_proposal`, `the_list_is_answered_from_the_pinned_snapshot` |
//! | Stored proposal endpoint | `stored_proposal_by_id`, `unknown_id`, `ambiguous_request`, and `an_id_is_never_a_path`, `an_id_several_files_have_is_not_served` |
//! | Proposal as YAML over HTTP | `yaml_of_a_stored_proposal` |
//! | Proposals directory is optional and only read | `no_directory_configured`, `directory_mounted_read_only`, `file_added_while_serving`, and `the_directory_and_the_environments_given_at_start`, `a_directory_that_cannot_be_read_is_a_failure_of_the_service` |
//! | Envelope exceptions | `package_and_results_carry_no_snapshot` |
//! | Package endpoint | `package_of_the_complete_fixture`, `hashes_in_the_document`, `unknown_id_of_a_package`, and `package_equals_what_the_command_writes` |
//! | Refusal answered with 200 and a typed body | `refused_package`, and `a_refused_package_names_each_field_it_concerns` |
//! | Service allow-list cannot be widened by a request | `default_service`, `parameter_ignored` |
//! | Results endpoint | `results_of_the_complete_fixture`, `no_result`, and `a_missing_parameter_is_refused`, `results_without_a_listed_proposal` |
//! | Proposal commands and routes give one document | `status_from_the_command_and_from_the_service` |
//!
//! The container of `directory_mounted_read_only` is of the smoke test: here the same requests are
//! held to touch nothing. `serve_proposal.rs` holds the drafts.

mod serve_support;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use target_proposal::{ExperimentResult, Proposal};

use serve_support::{
    LogBuffer, Served, Service, TempDir, assert_one_document, encoded, files, request, send,
    stored_dir,
};

const HUB: &str = "component:default/hub-selector";
const COMPLETE: &str = "tgt-hub-selector-97126965a5";
const PROPOSALS: &str = "/api/v1/proposals";

/// The last-seen time of the first ingest of a [`Served`].
const FIRST_SEEN: &str = "1970-01-01T00:00:01.000Z";

/// `workload-hints` with the directory `stored`, and no allowed environment.
fn stored() -> Served {
    Served::storing(&["workload-hints"], &stored_dir("stored"), &[])
}

fn proposal_of(id: &str) -> String {
    format!("/api/v1/proposal?id={}", encoded(id))
}

fn package_of(id: &str) -> String {
    format!("/api/v1/proposal/package?id={}", encoded(id))
}

fn results_of(id: &str) -> String {
    format!("/api/v1/results?proposal={}", encoded(id))
}

/// `workload-hints` with the directory `stored`, and `kind-test` allowed.
fn allowing() -> Served {
    Served::storing(&["workload-hints"], &stored_dir("stored"), &["kind-test"])
}

/// The proposal of a fixture file.
fn fixture(path: &Path) -> Proposal {
    Proposal::from_yaml(&fs::read_to_string(path).expect("a file")).expect("a proposal")
}

fn one_inferred() -> Proposal {
    fixture(&stored_dir("stored").join("one-inferred.yaml"))
}

/// The members `name` of the items of a list.
fn all<'a>(list: &'a Value, name: &str) -> Vec<&'a str> {
    list.as_array()
        .expect("a list")
        .iter()
        .map(|item| item[name].as_str().expect("a text"))
        .collect()
}

/// A proposals directory a test writes in.
struct Directory(TempDir);

impl Directory {
    fn new() -> Self {
        let directory = Self(TempDir::new());
        fs::create_dir(directory.path()).expect("a directory");
        directory
    }

    /// A copy of a directory of the fixtures.
    fn copy_of(name: &str) -> Self {
        let directory = Self::new();
        for entry in fs::read_dir(stored_dir(name)).expect("a directory") {
            directory.copy(&entry.expect("an entry").path());
        }
        directory
    }

    fn path(&self) -> PathBuf {
        self.0.data_dir()
    }

    fn copy(&self, source: &Path) {
        let name = source.file_name().expect("a name");
        fs::copy(source, self.path().join(name)).expect("a copy");
    }
}

/// Every request of the proposal routes, one of each kind.
fn every_request() -> Vec<String> {
    vec![
        PROPOSALS.to_owned(),
        format!("{PROPOSALS}?ref={HUB}"),
        proposal_of(COMPLETE),
        format!("{}&format=yaml", proposal_of(COMPLETE)),
        proposal_of("tgt-nope-0000000000"),
        format!("/api/v1/proposal?ref={HUB}"),
        package_of(COMPLETE),
        package_of(&one_inferred().id),
        results_of(COMPLETE),
    ]
}

// ---------------------------------------------------------------------------------------
// Read-only GET endpoint set, Response envelope
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn write_method_refused_on_the_proposal_routes() {
    let directory = Directory::copy_of("stored");
    let served = Served::storing(&["workload-hints"], &directory.path(), &["kind-test"]);
    let before = files(&directory.path());
    for method in [
        "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "TRACE", "PROPFIND",
    ] {
        for uri in every_request() {
            let answer = send(&served.app, request(method, &uri, &[])).await;
            assert_eq!(answer.status, 405, "{method} {uri}");
            if method != "HEAD" {
                // The answer to a `HEAD` has no body.
                answer.assert_problem(405);
            }
            assert_eq!(answer.header("allow"), Some("GET"), "{method} {uri}");
        }
    }
    assert_eq!(files(&directory.path()), before);
}

#[tokio::test]
async fn proposal_routes_that_depend_on_the_snapshot() {
    let served = stored();
    let targets = served.json("/api/v1/targets").await;
    for uri in [
        PROPOSALS.to_owned(),
        proposal_of(COMPLETE),
        format!("/api/v1/proposal?ref={HUB}"),
    ] {
        let answer = served.json(&uri).await;
        assert_eq!(answer["snapshot"], targets["snapshot"], "{uri}");
        assert_eq!(answer["analysis"], targets["analysis"], "{uri}");
        assert!(answer["data"].is_object(), "{uri}");
    }
}

// ---------------------------------------------------------------------------------------
// Stored proposals list endpoint
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn stored_directory() {
    let served = stored();
    let answer = served.json(PROPOSALS).await;
    let data = &answer["data"];
    assert_eq!(
        all(&data["proposals"], "file"),
        ["one-inferred.yaml", "complete.yaml"]
    );
    let ids = all(&data["proposals"], "id");
    assert!(ids.is_sorted(), "{ids:?}");
    for proposal in data["proposals"].as_array().expect("a list") {
        assert!(proposal["completeness"]["outcome"].is_string());
        assert!(proposal["origin"]["outcome"].is_string());
        assert!(proposal["results"].is_array());
    }
    let complete = &data["proposals"][1];
    assert_eq!(complete["id"], COMPLETE);
    assert_eq!(complete["targetRef"], HUB);
    assert_eq!(complete["labelId"], "potential-spof");
    assert_eq!(complete["completeness"]["outcome"], "complete");
    assert_eq!(complete["results"].as_array().map(Vec::len), Some(2));
    assert_eq!(all(&data["unread"], "file"), ["broken.yaml"]);
    assert!(
        data["unread"][0]["reasons"][0]["message"]
            .as_str()
            .is_some_and(|why| !why.is_empty())
    );
    assert!(data.get("noDirectory").is_none(), "one is configured");
}

#[tokio::test]
async fn filter_by_target() {
    let served = stored();
    for written in [HUB, "Component:hub-selector"] {
        let answer = served
            .json(&format!("{PROPOSALS}?ref={}", encoded(written)))
            .await;
        assert_eq!(all(&answer["data"]["proposals"], "id"), [COMPLETE]);
    }
    // A target of the snapshot that no stored proposal is about.
    let none = served
        .json(&format!("{PROPOSALS}?ref=component:default/hub-both"))
        .await;
    assert_eq!(none["data"]["proposals"], json!([]));
}

#[tokio::test]
async fn unknown_ref_in_the_filter() {
    let served = stored();
    served
        .get(&format!("{PROPOSALS}?ref=component:default/nope"))
        .await
        .assert_problem(404);
    let empty = served.get(&format!("{PROPOSALS}?ref=")).await;
    assert_eq!(empty.assert_problem(400)["parameter"], "ref");
}

#[tokio::test]
async fn stored_proposal_whose_target_left_the_snapshot() {
    let directory = Directory::new();
    directory.copy(
        &stored_dir("../proposals/drafts/workload-hints").join("component-default-hub-both.yaml"),
    );
    let served = Served::storing(&["workload-hints-changed"], &directory.path(), &[]);
    let answer = served.json(PROPOSALS).await;
    let [proposal] = answer["data"]["proposals"]
        .as_array()
        .expect("a list")
        .as_slice()
    else {
        panic!("one proposal: {answer}");
    };
    assert_eq!(proposal["targetRef"], "component:default/hub-both");
    assert_eq!(proposal["origin"]["outcome"], "gone");
}

/// The files that give no proposal name no target: a filter hides none of them, and a result of a
/// proposal the filter leaves out is not said to have none.
#[tokio::test]
async fn a_filter_keeps_what_is_not_a_proposal() {
    let served = stored();
    let whole = served.json(PROPOSALS).await;
    let filtered = served
        .json(&format!("{PROPOSALS}?ref=component:default/hub-both"))
        .await;
    for list in ["unread", "duplicates", "resultsWithoutProposal"] {
        assert_eq!(filtered["data"][list], whole["data"][list], "{list}");
    }
}

#[tokio::test]
async fn the_list_is_answered_from_the_pinned_snapshot() {
    let served = Served::storing(
        &["workload-hints", "star"],
        &stored_dir("stored"),
        &["kind-test"],
    );
    let id = served.ids[0].as_str();
    for (query, outcome) in [
        (String::new(), "gone"),
        (format!("&snapshot={id}"), "current"),
    ] {
        let list = served.json(&format!("{PROPOSALS}?{query}")).await;
        assert_eq!(list["data"]["proposals"][1]["origin"]["outcome"], outcome);
        let one = served
            .json(&format!("{}{query}", proposal_of(COMPLETE)))
            .await;
        assert_eq!(one["data"]["origin"]["outcome"], outcome);
    }
}

// ---------------------------------------------------------------------------------------
// Stored proposal endpoint
// ---------------------------------------------------------------------------------------

/// The digest `target proposal validate` prints for a file.
fn validated_digest(served: &Served, file: &Path) -> String {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_target"))
        .args(["proposal", "validate", "--format", "json"])
        .arg(file)
        .current_dir(served.dir.data_dir())
        .output()
        .expect("the binary runs");
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(report["verdict"], "valid", "{report}");
    report["digest"].as_str().expect("a digest").to_owned()
}

#[tokio::test]
async fn stored_proposal_by_id() {
    let served = stored();
    let file = stored_dir("stored").join("complete.yaml");
    let digest = validated_digest(&served, &file);
    let answer = served.json(&proposal_of(COMPLETE)).await;
    let data = &answer["data"];
    let proposal = Proposal::from_json(&data["proposal"].to_string()).expect("a proposal");
    assert_eq!(proposal, fixture(&file));
    assert_eq!(proposal.digest().expect("a digest"), digest);
    assert_eq!(data["digest"], digest);

    // The facts of the list.
    let list = served.json(PROPOSALS).await;
    let listed = &list["data"]["proposals"][1];
    for fact in ["file", "completeness", "origin", "results"] {
        assert_eq!(data[fact], listed[fact], "{fact}");
    }
}

#[tokio::test]
async fn unknown_id() {
    let served = stored();
    let problem = served
        .get("/api/v1/proposal?id=tgt-nope-0000000000")
        .await
        .assert_problem(404);
    assert_eq!(problem["type"], "urn:target:problem:proposal-not-stored");
    // The files that are not read are not proposals.
    for id in ["broken", "broken.yaml", "complete.yaml"] {
        served.get(&proposal_of(id)).await.assert_problem(404);
    }
}

#[tokio::test]
async fn ambiguous_request() {
    let served = stored();
    for query in [
        String::new(),
        format!("?id={COMPLETE}&ref={HUB}"),
        format!("?id={COMPLETE}&edge=a%20b%20c"),
        format!("?id={COMPLETE}&ref={HUB}&edge=a%20b%20c"),
    ] {
        let problem = served
            .get(&format!("/api/v1/proposal{query}"))
            .await
            .assert_problem(400);
        let detail = problem["detail"].as_str().expect("a detail");
        for name in ["`id`", "`ref`", "`edge`"] {
            assert!(detail.contains(name), "{query}: {detail}");
        }
    }
    for query in ["?id=".to_owned(), format!("?id={COMPLETE}&id={COMPLETE}")] {
        let problem = served
            .get(&format!("/api/v1/proposal{query}"))
            .await
            .assert_problem(400);
        assert_eq!(problem["parameter"], "id", "{query}");
    }
}

/// An id is compared with the ids that were read. A path to a valid proposal is one of none.
#[tokio::test]
async fn an_id_is_never_a_path() {
    let served = stored();
    let absolute = stored_dir("stored").join("complete.yaml");
    for id in [
        "../stored/complete.yaml",
        "../../proposals/complete",
        "./complete.yaml",
        absolute.to_str().expect("UTF-8"),
        "tgt-hub-selector-97126965a5/",
        "tgt-hub-selector-97126965a5\0",
        "TGT-hub-selector-97126965a5",
        "*",
    ] {
        let answer = served.get(&proposal_of(id)).await;
        answer.assert_problem(404);
        assert!(
            !answer.text().contains("directories"),
            "{id}: {}",
            answer.text()
        );
    }
}

#[tokio::test]
async fn an_id_several_files_have_is_not_served() {
    let served = Served::storing(
        &["workload-hints"],
        &stored_dir("stored-duplicate"),
        &["kind-test"],
    );
    let problem = served.get(&proposal_of(COMPLETE)).await.assert_problem(404);
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|why| why.contains("several")),
        "{problem}"
    );
}

#[tokio::test]
async fn yaml_of_a_stored_proposal() {
    let served = stored();
    let answer = served
        .get(&format!("{}&format=yaml", proposal_of(COMPLETE)))
        .await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert_eq!(answer.header("content-type"), Some("application/yaml"));
    assert_eq!(
        answer.header("x-target-snapshot"),
        Some(served.ids[0].as_str())
    );
    let copy = Directory::new();
    let file = copy.path().join("copied.yaml");
    fs::write(&file, &answer.body).expect("written");
    assert_eq!(
        validated_digest(&served, &file),
        validated_digest(&served, &stored_dir("stored").join("complete.yaml"))
    );
}

// ---------------------------------------------------------------------------------------
// Proposals directory is optional and only read
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn no_directory_configured() {
    let served = Served::fixtures(&["workload-hints"]);
    let answer = served.json(PROPOSALS).await;
    assert_eq!(answer["data"]["proposals"], json!([]));
    let said = answer["data"]["noDirectory"].as_str().expect("a sentence");
    assert!(
        said.contains("No proposals directory is configured"),
        "{said}"
    );
    served.get(&proposal_of(COMPLETE)).await.assert_problem(404);
    let draft = served.get(&format!("/api/v1/proposal?ref={HUB}")).await;
    assert_eq!(draft.status, 200);
}

/// What the container shows with a read-only mount is held here without one: the answers do not
/// depend on the permissions, and nothing of the directory is touched.
#[tokio::test]
async fn directory_mounted_read_only() {
    let directory = Directory::copy_of("stored");
    let served = Served::storing(&["workload-hints"], &directory.path(), &["kind-test"]);
    let mut writable = Vec::new();
    for uri in every_request() {
        writable.push(served.get(&uri).await.body);
    }
    let mut paths: Vec<PathBuf> = files(&directory.path()).into_keys().collect();
    paths.push(directory.path());
    let set_read_only = |read_only| {
        for path in &paths {
            let mut permissions = fs::metadata(path).expect("a file").permissions();
            permissions.set_readonly(read_only);
            fs::set_permissions(path, permissions).expect("the permissions are set");
        }
    };
    set_read_only(true);
    let before = files(&directory.path());
    let listed = fs::metadata(directory.path())
        .and_then(|metadata| metadata.modified())
        .expect("a time");
    let (log, guard) = LogBuffer::capture();
    let mut read_only = Vec::new();
    for uri in every_request() {
        read_only.push(served.get(&uri).await.body);
    }
    drop(guard);
    assert_eq!(files(&directory.path()), before);
    // A file made and removed again would move the time of the directory.
    assert_eq!(
        fs::metadata(directory.path())
            .and_then(|metadata| metadata.modified())
            .expect("a time"),
        listed
    );
    set_read_only(false);
    assert_eq!(read_only, writable);
    assert!(
        log.records()
            .iter()
            .all(|record| record["level"] != "ERROR")
    );
}

/// The options and the variables of the binary reach the routes, and its log names no file.
#[test]
fn the_directory_and_the_environments_given_at_start() {
    let scratch = TempDir::new();
    scratch.ingest_fixture("workload-hints", 1);
    let directory = stored_dir("stored");
    let directory = directory.to_str().expect("UTF-8");
    let flags = [
        "--proposals-dir",
        directory,
        "--allow-environment",
        "kind-test",
    ];
    let variables = [
        ("TARGET_PROPOSALS_DIR", directory),
        ("TARGET_ALLOWED_ENVIRONMENTS", "staging,kind-test"),
    ];
    for (arguments, environment) in [(&flags[..], &[][..]), (&[][..], &variables[..])] {
        let mut service = Service::start(&scratch.data_dir(), arguments, environment);
        let listening =
            service.wait_for_record("listening", |record| record["message"] == "listening");
        assert_eq!(listening["proposals_directory"], true);
        service.wait_for_readiness(200);
        let answer = service.get(&package_of(COMPLETE), &[]);
        assert!(
            answer.body.contains("\"outcome\":\"package\""),
            "{}",
            answer.body
        );
        assert!(!service.log().contains("complete.yaml"));
    }
}

/// A result of a proposal, made from the golden one of `complete`.
fn result_for(proposal: &Proposal) -> ExperimentResult {
    let golden = stored_dir("stored").join("tgt-hub-selector-97126965a5.ca051a205c4e.result.yaml");
    let mut result = ExperimentResult::from_yaml(&fs::read_to_string(golden).expect("a file"))
        .expect("a result");
    result.proposal_id = proposal.id.clone();
    result.proposal_digest = proposal.digest().expect("a digest");
    result
}

#[tokio::test]
async fn file_added_while_serving() {
    let directory = Directory::copy_of("stored");
    let served = Served::storing(&["workload-hints"], &directory.path(), &[]);
    let proposal = one_inferred();
    let listed = served.json(PROPOSALS).await;
    assert_eq!(listed["data"]["proposals"][0]["results"], json!([]));

    let result = result_for(&proposal);
    let name = result.file_name().expect("a name");
    fs::write(
        directory.path().join(&name),
        result.to_yaml().expect("YAML"),
    )
    .expect("written");
    let listed = served.json(PROPOSALS).await;
    assert_eq!(
        all(&listed["data"]["proposals"][0]["results"], "file"),
        [name.as_str()]
    );
}

/// A mounted directory that is not there yet, or no longer: the drafts need none.
#[tokio::test]
async fn a_directory_that_cannot_be_read_is_a_failure_of_the_service() {
    let directory = Directory::new();
    let missing = directory.path().join("missing");
    let served = Served::storing(&["workload-hints"], &missing, &["kind-test"]);
    let (log, guard) = LogBuffer::capture();
    for uri in [PROPOSALS.to_owned(), proposal_of(COMPLETE)] {
        let answer = served.get(&uri).await;
        answer.assert_problem(500);
        assert!(!answer.text().contains("missing"), "{}", answer.text());
    }
    drop(guard);
    assert!(
        log.text().contains("the proposals directory"),
        "{}",
        log.text()
    );
    let draft = served.get(&format!("/api/v1/proposal?ref={HUB}")).await;
    assert_eq!(draft.status, 200);

    // And no restart once it is there.
    fs::create_dir(&missing).expect("a directory");
    served.json(PROPOSALS).await;
}

// ---------------------------------------------------------------------------------------
// Envelope exceptions
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn package_and_results_carry_no_snapshot() {
    let mut served = allowing();
    let mut before = Vec::new();
    for uri in [package_of(COMPLETE), results_of(COMPLETE)] {
        let answer = served.json(&uri).await;
        let members: Vec<&String> = answer.as_object().expect("an object").keys().collect();
        assert_eq!(members, ["data", "toolVersion"], "{uri}");
        // A parameter of the other routes is one they do not know.
        let none = "0".repeat(64);
        let pinned = served.get(&format!("{uri}&snapshot={none}")).await;
        assert_eq!(pinned.status, 200);
        before.push(served.get(&uri).await.body);
    }
    served.ingest(&serve_support::fixture_dir("star"));
    let mut after = Vec::new();
    for uri in [package_of(COMPLETE), results_of(COMPLETE)] {
        after.push(served.get(&uri).await.body);
    }
    assert_eq!(before, after);
}

// ---------------------------------------------------------------------------------------
// Package endpoint, Refusal answered with 200 and a typed body
// ---------------------------------------------------------------------------------------

/// The files of a package, by path.
fn package_files(answer: &Value) -> Vec<(String, String)> {
    let files = &answer["data"]["files"];
    all(files, "path")
        .into_iter()
        .zip(all(files, "text"))
        .map(|(path, text)| (path.to_owned(), text.to_owned()))
        .collect()
}

#[tokio::test]
async fn package_of_the_complete_fixture() {
    let answer = allowing().json(&package_of(COMPLETE)).await;
    let data = &answer["data"];
    assert_eq!(data["outcome"], "package");
    assert_eq!(data["proposalId"], COMPLETE);
    assert_eq!(data["litmusVersion"], target_litmus::LITMUS_VERSION);
    let complete = fixture(&stored_dir("stored").join("complete.yaml"));
    assert_eq!(data["proposalDigest"], complete.digest().expect("a digest"));
    let golden = stored_dir("../proposals/complete/golden");
    let expected: Vec<(String, String)> = [
        "README.md",
        "manifests/chaosengine.yaml",
        "manifests/chaosexperiment-pod-delete.yaml",
        "package.json",
    ]
    .into_iter()
    .map(|path| {
        let text = fs::read_to_string(golden.join(path)).expect("a golden file");
        (path.to_owned(), text)
    })
    .collect();
    assert_eq!(files(&golden).len(), expected.len());
    assert_eq!(package_files(&answer), expected);
}

#[tokio::test]
async fn package_equals_what_the_command_writes() {
    let answer = allowing().json(&package_of(COMPLETE)).await;
    let output = Directory::new();
    let exported = std::process::Command::new(env!("CARGO_BIN_EXE_target"))
        .args(["proposal", "export", "--to", "litmus"])
        .args(["--allow-environment", "kind-test", "--output"])
        .arg(output.path())
        .arg(stored_dir("stored").join("complete.yaml"))
        .output()
        .expect("the binary runs");
    assert!(exported.status.success(), "{exported:?}");
    for (path, text) in package_files(&answer) {
        let written = fs::read(output.path().join(&path)).expect("a file");
        assert_eq!(written, text.as_bytes(), "{path}");
    }
}

#[tokio::test]
async fn hashes_in_the_document() {
    let answer = allowing().json(&package_of(COMPLETE)).await;
    let files = &answer["data"]["files"];
    let given = all(files, "sha256");
    let computed: Vec<String> = all(files, "text")
        .into_iter()
        .map(|text| target_proposal::canonical_json::sha256_hex(text.as_bytes()))
        .collect();
    assert_eq!(given, computed);
    assert_eq!(given.len(), 4);
}

#[tokio::test]
async fn unknown_id_of_a_package() {
    let served = allowing();
    for id in ["tgt-nope-0000000000", "../stored/complete.yaml"] {
        served.get(&package_of(id)).await.assert_problem(404);
    }
    for query in ["", "?id="] {
        let uri = format!("/api/v1/proposal/package{query}");
        let problem = served.get(&uri).await.assert_problem(400);
        assert_eq!(problem["parameter"], "id");
    }
    let without = Served::fixtures(&["workload-hints"]);
    without.get(&package_of(COMPLETE)).await.assert_problem(404);
}

#[tokio::test]
async fn refused_package() {
    let answer = allowing().get(&package_of(&one_inferred().id)).await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("content-type"), Some("application/json"));
    let data = &answer.json()["data"];
    assert_eq!(data["outcome"], "refusal");
    assert_eq!(data["reason"], "incomplete");
    assert!(data.get("files").is_none(), "{data}");
    assert!(
        data["explanation"]
            .as_str()
            .is_some_and(|why| why.starts_with("the proposal is incomplete"))
    );
}

/// What a refusal concerns, for the refusals a stored proposal can give.
#[tokio::test]
async fn a_refused_package_names_each_field_it_concerns() {
    let complete = fixture(&stored_dir("stored").join("complete.yaml"));
    let mut kind = complete.clone();
    kind.workload.kind = Some(target_proposal::WorkloadKind::StatefulSet);
    let mut version = complete;
    version.execution_requirements.litmus_version = "2.0.0".to_owned();
    for (proposal, reason, field) in [
        (kind, "unsupported-parameter", "workload.kind"),
        (
            version,
            "litmus-version-mismatch",
            "executionRequirements.litmusVersion",
        ),
    ] {
        let directory = Directory::new();
        fs::write(
            directory.path().join("changed.yaml"),
            proposal.to_yaml().expect("YAML"),
        )
        .expect("written");
        let served = Served::storing(&["workload-hints"], &directory.path(), &["kind-test"]);
        let answer = served.json(&package_of(COMPLETE)).await;
        assert_eq!(answer["data"]["reason"], reason, "{answer}");
        assert_eq!(all(&answer["data"]["reasons"], "field"), [field]);
    }
}

// ---------------------------------------------------------------------------------------
// Service allow-list cannot be widened by a request
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn default_service() {
    let served = stored();
    let answer = served.get(&package_of(COMPLETE)).await;
    assert_eq!(answer.status, 200);
    let data = &answer.json()["data"];
    assert_eq!(data["outcome"], "refusal");
    assert_eq!(data["reason"], "environment-not-allowed");
    assert_eq!(all(&data["reasons"], "field"), ["workload.environment"]);
    assert!(data.get("files").is_none());
}

#[tokio::test]
async fn parameter_ignored() {
    let served = stored();
    let refused = served.get(&package_of(COMPLETE)).await;
    let uri = package_of(COMPLETE);
    for query in [
        "environment=kind-test",
        "allowEnvironment=kind-test",
        "allow-environment=kind-test",
        "TARGET_ALLOWED_ENVIRONMENTS=kind-test",
    ] {
        let answer = served.get(&format!("{uri}&{query}")).await;
        assert_eq!(answer.status, 200, "{query}");
        assert_eq!(answer.body, refused.body, "{query}");
    }
    // Nor does a header.
    let headers = [
        ("x-environment", "kind-test"),
        ("x-target-allowed-environments", "kind-test"),
    ];
    let answer = send(&served.app, request("GET", &uri, &headers)).await;
    assert_eq!(answer.body, refused.body);
    // And with another allowed, the list is not told.
    let other = Served::storing(&["workload-hints"], &stored_dir("stored"), &["staging-7"]);
    let answer = other.get(&uri).await;
    assert_eq!(answer.json()["data"]["reason"], "environment-not-allowed");
    assert!(!answer.text().contains("staging-7"));
}

// ---------------------------------------------------------------------------------------
// Results endpoint
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn results_of_the_complete_fixture() {
    let served = stored();
    let answer = served.json(&results_of(COMPLETE)).await;
    let data = &answer["data"];
    assert_eq!(data["proposalId"], COMPLETE);
    assert!(data.get("noDirectory").is_none());
    assert_eq!(all(&data["results"], "version"), ["this", "another"]);
    for entry in data["results"].as_array().expect("a list") {
        let file = stored_dir("stored").join(entry["file"].as_str().expect("a name"));
        let written = ExperimentResult::from_yaml(&fs::read_to_string(file).expect("a file"))
            .expect("a result");
        assert_eq!(
            entry["result"],
            serde_json::to_value(&written).expect("JSON")
        );
        assert_eq!(entry["result"]["reading"], written.reading.name());
    }
    // The order and the facts of the list.
    let list = served.json(PROPOSALS).await;
    let listed = &list["data"]["proposals"][1]["results"];
    for fact in ["file", "version", "summary"] {
        assert_eq!(all(&data["results"], fact), all(listed, fact), "{fact}");
    }
}

#[tokio::test]
async fn no_result() {
    let served = stored();
    for id in [one_inferred().id.as_str(), "tgt-nope-0000000000"] {
        let answer = served.json(&results_of(id)).await;
        assert_eq!(answer["data"]["results"], json!([]), "{id}");
    }
    let without = Served::fixtures(&["workload-hints"]);
    let answer = without.json(&results_of(COMPLETE)).await;
    assert_eq!(answer["data"]["results"], json!([]));
    assert!(
        answer["data"]["noDirectory"]
            .as_str()
            .is_some_and(|said| said.contains("No proposals directory is configured"))
    );
}

#[tokio::test]
async fn a_missing_parameter_is_refused() {
    let served = stored();
    for query in ["", "?proposal=", "?id=tgt-hub-selector-97126965a5"] {
        let problem = served
            .get(&format!("/api/v1/results{query}"))
            .await
            .assert_problem(400);
        assert_eq!(problem["parameter"], "proposal", "{query}");
    }
}

/// Which version was run cannot be said when no stored proposal is served under the id.
#[tokio::test]
async fn results_without_a_listed_proposal() {
    let directory = Directory::copy_of("stored");
    fs::remove_file(directory.path().join("complete.yaml")).expect("removed");
    let served = Served::storing(&["workload-hints"], &directory.path(), &[]);
    let answer = served.json(&results_of(COMPLETE)).await;
    let results = answer["data"]["results"].as_array().expect("a list");
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|entry| entry.get("version").is_none()));
}

// ---------------------------------------------------------------------------------------
// Proposal commands and routes give one document
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn status_from_the_command_and_from_the_service() {
    for name in ["stored", "stored-duplicate"] {
        let directory = stored_dir(name);
        let served = Served::storing(&["workload-hints"], &directory, &["kind-test"]);
        let answer = served.get(PROPOSALS).await;
        let command = served.command(&[
            "proposal",
            "status",
            directory.to_str().expect("UTF-8"),
            "--format",
            "json",
        ]);
        assert_one_document(&answer.text(), &command, FIRST_SEEN);
    }
}
