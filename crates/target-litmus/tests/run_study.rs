//! Every `ChaosResult` kept by the study of the confirmations
//! (`docs/explanation/studies/litmus-confirmations.md`), written by Litmus 3.33.0 on a cluster:
//! each still reads as it did when the table of readings was drawn.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use target_litmus::{ExportedFile, result_of_run};
use target_proposal::{Proposal, Reading, untrusted_yaml};

mod common;

use common::fixture;

const CONTRADICTS: [&str; 7] = [
    "attempts/result-contradicts",
    "fail-nostop/result",
    "pair-before-retry/result",
    "pair-before/result",
    "pair-fault/result",
    "rerun/result-first",
    "role-reduced-stop/result",
];

const INCONCLUSIVE: [&str; 9] = [
    "error-no-pod/result",
    "error-recovery/result",
    "full-run/second-start/chaosresult",
    "pair-aborted/result",
    "pair-before-ramp/result",
    "pair-before-two/result",
    "pair-precondition/result",
    "rerun/result",
    "sequence-unknown/result",
];

/// The kept files, by their path without the extension, sorted.
fn kept() -> Vec<(String, Value)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/explanation/studies/litmus-confirmations/outputs");
    let mut directories: Vec<PathBuf> = vec![root.clone()];
    let mut found = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(directory).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let text = fs::read_to_string(&path).expect("text");
            if path.extension().is_none_or(|end| end != "yaml") {
                continue;
            }
            let Ok(document) = untrusted_yaml(&text) else {
                continue;
            };
            if document.get("kind") == Some(&json!("ChaosResult")) {
                let name = path.strip_prefix(&root).expect("under the root");
                let name = name.with_extension("").to_string_lossy().into_owned();
                found.push((name, document));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// `complete` with the probes of a run.
fn proposal_of(run: &Value) -> Proposal {
    let mut proposal = fixture("complete");
    let probe = proposal.validation.probes[0].clone();
    proposal.validation.probes = run["status"]["probeStatuses"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|status| status["name"].as_str()?.strip_prefix("pre-"))
        .map(|name| {
            let mut probe = probe.clone();
            name.clone_into(&mut probe.name);
            probe
        })
        .collect();
    proposal
}

#[test]
fn every_kept_run_reads_as_recorded() {
    let kept = kept();
    let mut readings = Vec::new();
    for (name, mut run) in kept {
        let proposal = proposal_of(&run);
        let digest = proposal.digest().expect("a digest");
        // The runs of the study were of engines written by hand.
        run["spec"]["engine"] = json!(format!("{}-{}", proposal.id, &digest[..12]));
        let text = run.to_string();
        let file = ExportedFile {
            name: "result.json",
            text: &text,
        };
        let result = result_of_run(&proposal, file, None);
        let result = result.unwrap_or_else(|error| panic!("{name}: {error}"));
        readings.push((name, result.reading));
    }
    assert_eq!(readings.len(), 36);
    let of = |wanted: Reading| -> Vec<&str> {
        readings
            .iter()
            .filter(|(_, reading)| *reading == wanted)
            .map(|(name, _)| name.as_str())
            .collect()
    };
    assert_eq!(of(Reading::Contradicts), CONTRADICTS);
    assert_eq!(of(Reading::Inconclusive), INCONCLUSIVE);
}
