//! The set `litmus` (`fixtures/litmus/README.md`): every file is what its name says, read by a
//! YAML reader that shares no code with TARGET.

use std::fs;
use std::path::{Path, PathBuf};

use serde_yaml_ng::Value;

mod common;

use common::{at, exportable, fixture, read, string};

/// A `ChaosResult`: the proposal whose engine it names, its verdict, its phase, whether it holds
/// a target, and each probe with its verdict.
struct Expected {
    name: &'static str,
    engine_of: &'static str,
    verdict: &'static str,
    phase: &'static str,
    targets: bool,
    probes: &'static [(&'static str, &'static str)],
}

const fn of_complete(
    name: &'static str,
    (verdict, phase): (&'static str, &'static str),
    targets: bool,
    probes: &'static [(&'static str, &'static str)],
) -> Expected {
    Expected {
        name,
        engine_of: "complete",
        verdict,
        phase,
        targets,
        probes,
    }
}

const BOTH_PASSED: &[(&str, &str)] = &[
    ("pre-hub-selector", "Passed"),
    ("hyp-hub-selector", "Passed"),
];
const HYPOTHESIS_FAILED: &[(&str, &str)] = &[
    ("pre-hub-selector", "Passed"),
    ("hyp-hub-selector", "Failed"),
];
const HYPOTHESIS_NOT_RUN: &[(&str, &str)] =
    &[("pre-hub-selector", "Passed"), ("hyp-hub-selector", "N/A")];

const RESULTS: [Expected; 16] = [
    of_complete(
        "awaited",
        ("Awaited", "Running"),
        false,
        &[
            ("pre-hub-selector", "Awaited"),
            ("hyp-hub-selector", "Awaited"),
        ],
    ),
    of_complete("error", ("Error", "Error"), true, HYPOTHESIS_NOT_RUN),
    of_complete(
        "extra-probe",
        ("Pass", "Completed"),
        true,
        &[
            ("pre-hub-selector", "Passed"),
            ("hyp-hub-selector", "Passed"),
            ("added-by-hand", "Passed"),
        ],
    ),
    of_complete(
        "fail-error",
        ("Fail", "Completed_With_Probe_Failure"),
        true,
        HYPOTHESIS_FAILED,
    ),
    of_complete(
        "fail-hypothesis",
        ("Fail", "Completed_With_Probe_Failure"),
        true,
        HYPOTHESIS_FAILED,
    ),
    of_complete(
        "fail-probes-passed",
        ("Fail", "Completed"),
        true,
        BOTH_PASSED,
    ),
    Expected {
        engine_of: "one-inferred",
        ..of_complete("other-engine", ("Pass", "Completed"), true, BOTH_PASSED)
    },
    of_complete("pass", ("Pass", "Completed"), true, BOTH_PASSED),
    of_complete(
        "stopped-error",
        ("Stopped", "Stopped"),
        true,
        HYPOTHESIS_FAILED,
    ),
    of_complete(
        "stopped-hypothesis",
        ("Stopped", "Stopped"),
        true,
        HYPOTHESIS_FAILED,
    ),
    Expected {
        engine_of: "complete-retitled",
        ..of_complete(
            "stopped-hypothesis-retitled",
            ("Stopped", "Stopped"),
            true,
            HYPOTHESIS_FAILED,
        )
    },
    of_complete(
        "stopped-no-target",
        ("Stopped", "Stopped"),
        false,
        HYPOTHESIS_FAILED,
    ),
    of_complete(
        "stopped-outside",
        ("Stopped", "Stopped"),
        true,
        HYPOTHESIS_NOT_RUN,
    ),
    of_complete(
        "stopped-precondition",
        ("Stopped", "Stopped"),
        false,
        &[("pre-hub-selector", "Failed"), ("hyp-hub-selector", "N/A")],
    ),
    Expected {
        engine_of: "two-probes",
        ..of_complete(
            "stopped-second-precondition",
            ("Stopped", "Stopped"),
            false,
            &[
                ("pre-hub-selector", "Passed"),
                ("pre-second", "Failed"),
                ("hyp-hub-selector", "N/A"),
                ("hyp-second", "N/A"),
            ],
        )
    },
    of_complete(
        "verdict-unknown",
        ("Skipped", "Completed"),
        true,
        BOTH_PASSED,
    ),
];

const ENGINE: &str = "engine-complete";

fn set() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/litmus")
}

fn file(name: &str) -> Value {
    let path = set().join(format!("{name}.yaml"));
    read(&fs::read_to_string(path).unwrap_or_else(|error| panic!("{name}: {error}")))
}

/// The engine of the package of a proposal: its id and the start of its digest.
fn engine_name(proposal: &str) -> String {
    let proposal = fixture(proposal);
    let digest = proposal.digest().expect("a digest");
    format!("{}-{}", proposal.id, &digest[..12])
}

#[test]
fn every_file_of_the_set_is_listed() {
    let mut found: Vec<String> = fs::read_dir(set())
        .expect("the set")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "yaml")
        })
        .map(|path| path.file_stem().expect("a name").to_string_lossy().into())
        .collect();
    found.sort();
    let mut listed: Vec<&str> = RESULTS.iter().map(|expected| expected.name).collect();
    listed.push(ENGINE);
    listed.sort_unstable();
    assert_eq!(found, listed);
}

#[test]
fn a_chaos_result_holds_what_its_name_says() {
    for expected in &RESULTS {
        let name = expected.name;
        let result = file(name);
        assert_eq!(string(&result, "kind"), "ChaosResult", "{name}");
        let engine = engine_name(expected.engine_of);
        assert_eq!(string(&result, "spec.engine"), engine, "{name}");
        assert_eq!(string(&result, "spec.experiment"), "pod-delete", "{name}");
        assert_eq!(
            string(&result, "metadata.name"),
            format!("{engine}-pod-delete"),
            "{name}"
        );
        let status = at(&result, "status.experimentStatus");
        assert_eq!(string(status, "verdict"), expected.verdict, "{name}");
        assert_eq!(string(status, "phase"), expected.phase, "{name}");
        let targets = at(&result, "status.history").get("targets");
        assert_eq!(targets.is_some(), expected.targets, "{name}");
        let probes = at(&result, "status.probeStatuses").as_sequence();
        let probes: Vec<(&str, &str)> = probes
            .expect("a list")
            .iter()
            .map(|probe| (string(probe, "name"), string(probe, "status.verdict")))
            .collect();
        assert_eq!(probes, expected.probes, "{name}");
    }
}

/// `stopped-outside` lost every label but one.
#[test]
fn a_result_stopped_during_the_run_kept_one_label() {
    for name in ["stopped-outside", "stopped-hypothesis"] {
        let result = file(name);
        let labels = at(&result, "metadata.labels").as_mapping().expect("labels");
        assert_eq!(labels.len(), 1, "{name}");
        assert!(labels.contains_key("chaosUID"), "{name}");
    }
}

#[test]
fn the_engine_file_is_of_the_engine_of_complete() {
    let engine = file(ENGINE);
    assert_eq!(string(&engine, "kind"), "ChaosEngine");
    let name = exportable(fixture("complete"))
        .engine_name()
        .expect("a name");
    assert_eq!(string(&engine, "metadata.name"), name);
    assert_eq!(
        string(&engine, "status.experiments.0.lastUpdateTime"),
        "2026-12-30T21:45:22Z"
    );
    let uid = string(&engine, "metadata.uid");
    let result = file("pass");
    assert_eq!(string(&result, "metadata.labels.chaosUID"), uid);
}
