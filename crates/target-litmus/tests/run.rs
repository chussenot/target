//! The result of a run: the scenarios of the spec `execution-results` on "Binding by the engine
//! name", "Result document", "Time of the run from the engine or not known", "Reading of a
//! result", "A contradicts reading states its limit", "Unfinished and unknown runs" and "Wording
//! of results". What the command does with it is tested in `target-cli`.

use std::path::{Path, PathBuf};
use std::{env, fs};

use target_litmus::{ExportedFile, ProbeRole, RunRefusal, result_of_run};
use target_proposal::canonical_json::sha256_hex;
use target_proposal::{
    ExperimentResult, ProbeOutcomeRole, Proposal, Reading, RunTime, untrusted_yaml,
};

mod common;

use common::{exported, fixture, golden, with_more_probes};
use serde_json::{Value, json};

/// Every file that gives a result, with the proposal it is of and the reading.
const ATTACHABLE: [(&str, &str, Reading); 14] = [
    ("error", "complete", Reading::Inconclusive),
    ("extra-probe", "complete", Reading::Inconclusive),
    ("fail-error", "complete", Reading::Inconclusive),
    ("fail-hypothesis", "complete", Reading::Contradicts),
    ("fail-probes-passed", "complete", Reading::Inconclusive),
    ("pass", "complete", Reading::Supports),
    ("stopped-error", "complete", Reading::Inconclusive),
    ("stopped-hypothesis", "complete", Reading::Contradicts),
    (
        "stopped-hypothesis-retitled",
        "complete-retitled",
        Reading::Contradicts,
    ),
    ("stopped-no-target", "complete", Reading::Inconclusive),
    ("stopped-outside", "complete", Reading::Inconclusive),
    ("stopped-precondition", "complete", Reading::Inconclusive),
    (
        "stopped-second-precondition",
        "two-probes",
        Reading::Inconclusive,
    ),
    ("verdict-unknown", "complete", Reading::Inconclusive),
];

const ORDER_NOT_SHOWN: &str = "does not show whether the hypothesis probe failed before or after \
                               the first deletion";

const PODS_NOT_SHOWN: &str = "The file does not show how many pods served the target, nor a check \
                              that was missed or passed at a later attempt: one pod replaced in \
                              time gives the same result.";

fn attach_text(
    proposal: &Proposal,
    text: &str,
    engine: Option<&str>,
) -> Result<ExperimentResult, RunRefusal> {
    result_of_run(
        proposal,
        ExportedFile {
            name: "result.yaml",
            text,
        },
        engine.map(|text| ExportedFile {
            name: "engine.yaml",
            text,
        }),
    )
}

fn attach(name: &str, proposal: &str) -> Result<ExperimentResult, RunRefusal> {
    let file = format!("{name}.yaml");
    result_of_run(
        &fixture(proposal),
        ExportedFile {
            name: &file,
            text: &exported(name),
        },
        None,
    )
}

fn attached(name: &str, proposal: &str) -> ExperimentResult {
    attach(name, proposal).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn refused(name: &str, proposal: &str) -> String {
    attach(name, proposal).expect_err(name).to_string()
}

/// `pass` with the value at a pointer replaced, as JSON.
fn pass_with(changes: &[(&str, Value)]) -> String {
    changed("pass", changes)
}

fn changed(name: &str, changes: &[(&str, Value)]) -> String {
    let mut document = untrusted_yaml(&exported(name)).expect("YAML");
    for (pointer, value) in changes {
        *document.pointer_mut(pointer).expect(pointer) = value.clone();
    }
    document.to_string()
}

fn says(result: &ExperimentResult, text: &str) -> bool {
    result.explanation.iter().any(|said| said.contains(text))
}

// Binding by the engine name

#[test]
fn result_of_another_proposal() {
    let error = refused("other-engine", "complete");
    assert!(error.contains("another proposal"), "{error}");
    assert!(error.contains("`tgt-hub-name-a041c74ddf-e1090d9c8626`"));
    assert!(error.contains("`tgt-hub-selector-97126965a5-8d8cabb09eef`"));
}

#[test]
fn result_of_another_version() {
    let error = refused("pass", "complete-retitled");
    assert!(
        error.contains("another version of this proposal"),
        "{error}"
    );
    assert!(error.contains("`tgt-hub-selector-97126965a5-8d8cabb09eef`"));
    assert!(error.contains("`tgt-hub-selector-97126965a5-5dbba65157f5`"));
}

#[test]
fn stopped_result_without_labels() {
    attached("stopped-outside", "complete");
    let mut document = untrusted_yaml(&exported("pass")).expect("YAML");
    document["metadata"]
        .as_object_mut()
        .expect("a mapping")
        .remove("labels");
    let result = attach_text(&fixture("complete"), &document.to_string(), None).expect("bound");
    assert_eq!(result.chaos_result.chaos_uid, None);
    assert_eq!(result.chaos_result.job_name, None);
}

/// A name that only starts like the engine, and the right engine under another experiment.
#[test]
fn a_run_is_bound_by_the_whole_engine_name_and_the_experiment() {
    let complete = fixture("complete");
    let engine = "tgt-hub-selector-97126965a5-8d8cabb09eef";
    for (pointer, value) in [
        ("/spec/engine", "tgt-hub-selector-97126965a5".to_owned()),
        ("/spec/engine", format!("{engine}0")),
        ("/spec/engine", engine.to_uppercase()),
        (
            "/spec/engine",
            "tgt-hub-selector-97126965a5-not-a-digest".into(),
        ),
        ("/spec/experiment", "pod-network-loss".to_owned()),
    ] {
        let text = pass_with(&[(pointer, json!(value))]);
        let error = attach_text(&complete, &text, None).expect_err("another run");
        assert!(
            matches!(error, RunRefusal::AnotherProposal { .. }),
            "{value}: {error}"
        );
    }
}

// Result document

#[test]
fn content_of_a_passed_result() {
    let result = attached("pass", "complete");
    let complete = fixture("complete");
    assert_eq!(result.proposal_id, complete.id);
    assert_eq!(result.proposal_digest, complete.digest().expect("a digest"));
    assert_eq!(result.proposal_digest.len(), 64);
    assert_eq!(result.verdict, "Pass");
    assert_eq!(result.phase, "Completed");
    assert_eq!(result.reading, Reading::Supports);
    let roles: Vec<_> = result
        .probes
        .iter()
        .map(|probe| (probe.name.as_str(), probe.role, probe.verdict.as_str()))
        .collect();
    assert_eq!(
        roles,
        [
            ("pre-hub-selector", ProbeOutcomeRole::Precondition, "Passed"),
            ("hyp-hub-selector", ProbeOutcomeRole::Hypothesis, "Passed"),
        ]
    );
    assert_eq!(
        result.original.sha256,
        sha256_hex(exported("pass").as_bytes())
    );
    assert_eq!(result.original.file_name, "pass.yaml");
    assert_eq!(result.counters.passed_runs, Some(1));
    assert_eq!(result.chaos_result.namespace, "shop");
    assert_eq!(
        result.chaos_result.job_name.as_deref(),
        Some("pod-delete-3wqg0t")
    );
    assert_eq!(result.error_output, None);

    let error = attached("error", "complete")
        .error_output
        .expect("an error");
    assert_eq!(error.error_code.as_deref(), Some("STATUS_CHECKS_ERROR"));
    assert_eq!(error.reason, None);
}

/// The names and the bytes of every result: the golden files. Written again under
/// `TARGET_UPDATE_GOLDEN=1`, never by itself.
#[test]
fn golden_results() {
    let update = env::var_os("TARGET_UPDATE_GOLDEN").is_some_and(|value| value == "1");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/litmus/results");
    if update {
        let _ = fs::remove_dir_all(&root);
    }
    let mut expected = Vec::new();
    for (name, proposal, reading) in ATTACHABLE {
        let result = attached(name, proposal);
        assert_eq!(result.reading, reading, "{name}");
        let text = result.to_yaml().expect("YAML");
        assert_eq!(ExperimentResult::from_yaml(&text).as_ref(), Ok(&result));
        let directory = root.join(name);
        let path = directory.join(result.file_name().expect("a name"));
        if update {
            fs::create_dir_all(&directory).expect("a directory");
            fs::write(&path, &text).expect("written");
        }
        let golden =
            fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert!(golden == text, "{name} differs from its golden file");
        expected.push(path);
    }
    let found: Vec<PathBuf> = fs::read_dir(&root)
        .expect("the golden files")
        .flat_map(|entry| fs::read_dir(entry.expect("an entry").path()).expect("a directory"))
        .map(|entry| entry.expect("an entry").path())
        .collect();
    assert_eq!(found.len(), expected.len(), "a golden file is of no run");
}

/// No address and no credential of an exported file reaches a result, wherever it stands.
#[test]
fn no_url_is_copied() {
    for (name, proposal, _) in ATTACHABLE {
        let text = attached(name, proposal).to_yaml().expect("YAML");
        assert!(!text.contains("://"), "{name}: {text}");
    }
    let secret = "http://user:pass-word@h/a?token=not-a-real-token";
    let hostile = changed(
        "error",
        &[
            ("/metadata/name", json!(secret)),
            ("/metadata/namespace", json!(secret)),
            ("/metadata/uid", json!(secret)),
            ("/metadata/labels/chaosUID", json!(secret)),
            ("/metadata/labels/job-name", json!(secret)),
            ("/status/experimentStatus/verdict", json!(secret)),
            ("/status/experimentStatus/phase", json!(secret)),
            (
                "/status/experimentStatus/errorOutput/errorCode",
                json!(secret),
            ),
            (
                "/status/experimentStatus/errorOutput/reason",
                json!(format!("a {secret} b")),
            ),
            ("/status/probeStatuses/0/name", json!(secret)),
            ("/status/probeStatuses/0/status/verdict", json!(secret)),
            ("/status/probeStatuses/0/status/description", json!(secret)),
        ],
    );
    let result = attach_text(&fixture("complete"), &hostile, None).expect("a result");
    let text = result.to_yaml().expect("YAML");
    for part in ["://", "pass-word", "not-a-real-token", "user:"] {
        assert!(!text.contains(part), "{part}: {text}");
    }
    assert_eq!(result.reading, Reading::Inconclusive);

    for pointer in ["/kind", "/spec/engine", "/spec/experiment"] {
        let text = pass_with(&[(pointer, json!(secret))]);
        let error = attach_text(&fixture("complete"), &text, None).expect_err("refused");
        assert!(!error.to_string().contains("pass-word"), "{error}");
    }
}

/// The values of the golden dossier vocabulary that are not of a result.
#[test]
fn result_holds_no_label() {
    for (name, proposal, _) in ATTACHABLE {
        let text = attached(name, proposal).to_yaml().expect("YAML");
        for never in [
            "label",
            "rank",
            "blast",
            "spof",
            "fan-in",
            "snapshot",
            "targetRef",
            "evidence",
        ] {
            assert!(!text.to_lowercase().contains(never), "{name}: {never}");
        }
    }
}

// Workloads Litmus says it selected

const TO_CHECK: &str = "A person has to check that the workloads Litmus says it selected are the \
                        one of the proposal";

#[test]
fn workload_of_a_passed_run() {
    let result = attached("pass", "complete");
    let targets: Vec<_> = result
        .workloads()
        .iter()
        .map(|t| (t.kind(), t.name()))
        .collect();
    assert_eq!(targets, [("deployment", "hub-selector")]);
    assert!(says(&result, TO_CHECK));
    for (name, proposal, _) in ATTACHABLE {
        let result = attached(name, proposal);
        assert_eq!(
            says(&result, TO_CHECK),
            !result.workloads().is_empty(),
            "{name}"
        );
    }
}

#[test]
fn malformed_targets() {
    let with = |targets: Value| {
        let text = pass_with(&[("/status/history/targets", targets)]);
        attach_text(&fixture("complete"), &text, None).expect("a result")
    };
    let none = with(json!([
        7,
        {"kind": "deployment"},
        {"kind": "deployment", "name": "<b>x</b>"},
        {"kind": "", "name": "x"},
        {"kind": ["deployment"], "name": "x"},
        {"kind": "deployment", "name": "http://user:pass-word@h/"},
    ]));
    assert_eq!(none.workloads(), []);
    assert_eq!(none.reading, Reading::Inconclusive);
    assert!(says(&none, "Nothing was deleted"));
    assert!(!says(&none, TO_CHECK));

    let one = with(json!([7, {"kind": "statefulset", "name": "other", "chaosStatus": "targeted"}]));
    assert_eq!(one.workloads().len(), 1);
    assert_eq!(one.reading, Reading::Supports);
}

#[test]
fn a_result_keeps_twenty_workloads_and_says_that_there_were_more() {
    let with = |count: usize| {
        let targets: Vec<Value> = (0..count)
            .map(|index| json!({"kind": "deployment", "name": format!("w{index}")}))
            .collect();
        let text = pass_with(&[("/status/history/targets", json!(targets))]);
        attach_text(&fixture("complete"), &text, None).expect("a result")
    };
    let more = "more workloads than the 20 listed";
    assert!(!says(&with(20), more));
    let result = with(21);
    assert!(says(&result, more));
    assert_eq!(result.workloads().len(), 20);
    assert_eq!(result.reading, Reading::Supports);
}

// Time of the run from the engine or not known

#[test]
fn with_the_engine_file() {
    let engine = exported("engine-complete");
    let result = attach_text(&fixture("complete"), &exported("pass"), Some(&engine));
    assert_eq!(
        result.expect("a result").time,
        RunTime::ChaosEngine {
            at: "2026-12-30T21:45:22Z".to_owned()
        }
    );
}

#[test]
fn without_the_engine_file() {
    let result = attached("pass", "complete");
    assert_eq!(result.time, RunTime::NotKnown {});
    let text = result.to_yaml().expect("YAML");
    assert!(text.contains("time:\n  kind: notKnown\n"), "{text}");
    // The time the ChaosResult object was created is not the time of a run.
    assert!(!text.contains("2026-"), "{text}");
}

#[test]
fn an_engine_file_that_gives_no_time_of_this_run_is_refused() {
    let complete = fixture("complete");
    let pass = exported("pass");
    let experiment = "/status/experiments/0";
    for (pointer, value, expected) in [
        ("/kind", json!("ChaosResult"), "is not a ChaosEngine"),
        ("/metadata/name", json!("another"), "`another`"),
        ("/metadata/uid", json!("another"), "created again"),
        (
            &*format!("{experiment}/lastUpdateTime"),
            Value::Null,
            "no time",
        ),
        (
            &*format!("{experiment}/lastUpdateTime"),
            json!("yesterday"),
            "no time",
        ),
        (
            &*format!("{experiment}/name"),
            json!("pod-network-loss"),
            "no time",
        ),
        ("/status", Value::Null, "no time"),
    ] {
        let engine = changed("engine-complete", &[(pointer, value)]);
        let error = attach_text(&complete, &pass, Some(&engine)).expect_err("refused");
        assert!(error.to_string().contains(expected), "{error}");
    }
}

// Reading of a result: one test per row of the table

#[test]
fn pass() {
    let result = attached("pass", "complete");
    assert_eq!(result.reading, Reading::Supports);
    assert!(!says(&result, ORDER_NOT_SHOWN));
}

/// The scenario "One pod or several", and no other reading says it.
#[test]
fn one_pod_or_several() {
    let result = attached("pass", "complete");
    assert_eq!(result.reading, Reading::Supports);
    assert_eq!(
        result.explanation.last().map(String::as_str),
        Some(PODS_NOT_SHOWN)
    );
    for (name, proposal, reading) in ATTACHABLE {
        assert_eq!(
            says(&attached(name, proposal), PODS_NOT_SHOWN),
            reading == Reading::Supports,
            "{name}"
        );
    }
}

#[test]
fn hypothesis_probe_failed_run_went_on_or_stopped_itself() {
    for (name, verdict) in [
        ("fail-hypothesis", "Fail"),
        ("stopped-hypothesis", "Stopped"),
    ] {
        let result = attached(name, "complete");
        assert_eq!(result.reading, Reading::Contradicts, "{name}");
        assert_eq!(result.verdict, verdict);
        assert!(says(&result, ORDER_NOT_SHOWN), "{name}");
    }
}

#[test]
fn probe_that_fails_whatever_the_fault_does() {
    let result = attached("stopped-hypothesis", "complete");
    assert_eq!(result.reading, Reading::Contradicts);
    assert!(says(&result, ORDER_NOT_SHOWN));
    assert!(says(&result, "after its precondition had passed"));
}

#[test]
fn hypothesis_probe_failed_and_nothing_was_deleted() {
    let result = attached("stopped-no-target", "complete");
    assert_eq!(result.reading, Reading::Inconclusive);
    assert!(says(&result, "Nothing was deleted"));
}

#[test]
fn precondition_failed() {
    let result = attached("stopped-precondition", "complete");
    assert_eq!(result.reading, Reading::Inconclusive);
    assert!(says(
        &result,
        "the target was not answering before the fault"
    ));
    assert!(says(&result, "Nothing was deleted"));
}

/// Seen on the harness cluster on 2026-12-30: two probes, the second precondition fails.
#[test]
fn a_precondition_failed_beside_one_that_passed() {
    let result = attached("stopped-second-precondition", "two-probes");
    assert_eq!(result.reading, Reading::Inconclusive);
    assert!(says(
        &result,
        "the target was not answering before the fault"
    ));
    assert!(says(&result, "Nothing was deleted"));
    let verdicts: Vec<_> = result.probes.iter().map(|p| p.verdict.as_str()).collect();
    assert_eq!(verdicts, ["Passed", "Failed", "N/A", "N/A"]);
}

#[test]
fn stopped_from_outside_and_errored() {
    let stopped = attached("stopped-outside", "complete");
    assert_eq!(stopped.reading, Reading::Inconclusive);
    assert!(says(&stopped, "stopped, and no probe had failed"));
    let error = attached("error", "complete");
    assert_eq!(error.reading, Reading::Inconclusive);
    assert!(says(&error, "ended with an error"));
}

/// Litmus keeps the verdict of the failed probe for a run that ended in an error: whatever it
/// says, the experiment did not go as planned.
#[test]
fn errored_run_with_the_verdict_of_a_failed_probe() {
    for (name, verdict) in [("stopped-error", "Stopped"), ("fail-error", "Fail")] {
        let result = attached(name, "complete");
        assert_eq!(result.reading, Reading::Inconclusive, "{name}");
        assert_eq!(result.verdict, verdict);
        assert!(says(&result, "ended with an error"), "{name}");
        let text = result.to_yaml().expect("YAML");
        assert!(text.contains("errorCode: CHAOS_INJECT_ERROR"), "{text}");
        for never in ["could not delete", "not-a-real-token", "10.0.0.1"] {
            assert!(!text.contains(never), "{never}: {text}");
        }
    }
}

/// Any content of `errorOutput` is an error of the experiment; an empty one is none. Of its text
/// only a code in the form of a code is kept.
#[test]
fn only_a_code_is_kept_of_an_error() {
    let of = |name: &str, error: Value| {
        let mut document = untrusted_yaml(&exported(name)).expect("YAML");
        document["status"]["experimentStatus"]["errorOutput"] = error;
        attach_text(&fixture("complete"), &document.to_string(), None).expect("a result")
    };
    let long = format!("A{}", "B".repeat(63));
    for (error, code) in [
        (json!({"errorCode": "A_1", "reason": "x"}), Some("A_1")),
        (json!({ "errorCode": long }), Some(long.as_str())),
        (json!({"errorCode": format!("{long}B")}), None),
        (json!({"errorCode": "the target recovered"}), None),
        (json!({"errorCode": "A\nB"}), None),
        (json!({"errorCode": "_A"}), None),
        (json!({"errorCode": 7}), None),
        (json!({"reason": "x"}), None),
        (json!({"else": ["x"]}), None),
        (json!("x"), None),
    ] {
        for name in ["pass", "stopped-hypothesis", "fail-hypothesis"] {
            let result = of(name, error.clone());
            assert_eq!(result.reading, Reading::Inconclusive, "{name} {error}");
            assert!(says(&result, "ended with an error"), "{name} {error}");
            let kept = result.error_output.expect("an error");
            assert_eq!(kept.error_code.as_deref(), code, "{error}");
            assert_eq!(kept.reason, None);
        }
    }
    for empty in [
        Value::Null,
        json!({}),
        json!({"errorCode": "", "reason": ""}),
        json!({ "errorCode": null }),
        json!(""),
    ] {
        let result = of("pass", empty.clone());
        assert_eq!(result.reading, Reading::Supports, "{empty}");
        assert_eq!(result.error_output, None, "{empty}");
    }
}

#[test]
fn combination_the_rule_does_not_name() {
    let passed = attached("fail-probes-passed", "complete");
    assert_eq!(passed.reading, Reading::Inconclusive);
    assert_eq!(passed.verdict, "Fail");
    let extra = attached("extra-probe", "complete");
    assert_eq!(extra.reading, Reading::Inconclusive);
    let added = extra.probes.last().expect("three probes");
    assert_eq!(added.name, "added-by-hand");
    assert_eq!(added.role, ProbeOutcomeRole::Unknown);
    assert_eq!(added.verdict, "Passed");
}

/// A run without a target deleted nothing, whatever else it says.
#[test]
fn a_run_that_deleted_nothing_is_inconclusive() {
    for (name, proposal, _) in ATTACHABLE {
        for targets in [Value::Null, json!([])] {
            let mut document = untrusted_yaml(&exported(name)).expect("YAML");
            document["status"]["history"]["targets"] = targets;
            let result = attach_text(&fixture(proposal), &document.to_string(), None);
            let result = result.expect("a result");
            assert_eq!(result.reading, Reading::Inconclusive, "{name}");
            assert!(says(&result, "Nothing was deleted"), "{name}");
        }
    }
}

/// Every verdict with every combination of two probe pairs: only the named ones are read.
#[test]
fn nothing_but_the_named_combinations_is_read() {
    let mut proposal = with_more_probes(fixture("complete"), &["second"]);
    proposal.title.push_str(" twice");
    let engine = format!(
        "{}-{}",
        proposal.id,
        &proposal.digest().expect("a digest")[..12]
    );
    let names = [
        ProbeRole::Precondition.litmus_name("hub-selector"),
        ProbeRole::Precondition.litmus_name("second"),
        ProbeRole::Hypothesis.litmus_name("hub-selector"),
        ProbeRole::Hypothesis.litmus_name("second"),
    ];
    let verdicts = ["Passed", "Failed", "N/A", "Unheard"];
    for run in ["Pass", "Fail", "Stopped", "Error", "Unheard"] {
        for case in 0..256_usize {
            let given = [0, 2, 4, 6].map(|shift| verdicts[case >> shift & 3]);
            let probes: Vec<Value> = names
                .iter()
                .zip(given)
                .map(|(name, verdict)| json!({"name": name, "status": {"verdict": verdict}}))
                .collect();
            let text = pass_with(&[
                ("/spec/engine", json!(engine)),
                ("/status/experimentStatus/verdict", json!(run)),
                ("/status/probeStatuses", json!(probes)),
            ]);
            let result = attach_text(&proposal, &text, None).expect("a result");
            let [pre_a, pre_b, hyp_a, hyp_b] = given;
            let known = run != "Unheard" && !given.contains(&"Unheard");
            let expected = if run == "Pass" && given == ["Passed"; 4] {
                Reading::Supports
            } else if known
                && matches!(run, "Fail" | "Stopped")
                && pre_a != "Failed"
                && pre_b != "Failed"
                && ((pre_a, hyp_a) == ("Passed", "Failed")
                    || (pre_b, hyp_b) == ("Passed", "Failed"))
            {
                Reading::Contradicts
            } else {
                Reading::Inconclusive
            };
            assert_eq!(result.reading, expected, "{run} {given:?}");
            // What is written is read back: no reading denies the file it is in.
            let text = result.to_yaml().expect("YAML");
            assert_eq!(ExperimentResult::from_yaml(&text), Ok(result));
        }
    }
}

/// A run that lost a probe, or gives one twice, supports nothing.
#[test]
fn a_run_without_the_probes_of_the_package_is_inconclusive() {
    let probe = |name| json!({"name": name, "status": {"verdict": "Passed"}});
    for probes in [
        Value::Null,
        json!([]),
        json!([probe("pre-hub-selector")]),
        json!([probe("hyp-hub-selector")]),
        json!([probe("pre-hub-selector"), probe("pre-hub-selector")]),
        json!([probe("pre-other"), probe("hyp-other")]),
    ] {
        let text = pass_with(&[("/status/probeStatuses", probes.clone())]);
        let result = attach_text(&fixture("complete"), &text, None).expect("a result");
        assert_eq!(result.reading, Reading::Inconclusive, "{probes}");
    }
}

// Unfinished and unknown runs

#[test]
fn run_not_finished() {
    let error = refused("awaited", "complete");
    assert!(error.contains("the run is not finished"), "{error}");
}

#[test]
fn unknown_verdict() {
    let result = attached("verdict-unknown", "complete");
    assert_eq!(result.verdict, "Skipped");
    assert_eq!(result.reading, Reading::Inconclusive);
}

#[test]
fn not_a_chaos_result() {
    let engine = golden("complete", common::ENGINE);
    let error = attach_text(&fixture("complete"), &engine, None).expect_err("an engine");
    assert!(
        error.to_string().contains("the file is not a ChaosResult"),
        "{error}"
    );
    for text in [
        "",
        "[]",
        "text",
        "kind: ChaosResult",
        "kind: List\nitems: []",
    ] {
        let error = attach_text(&fixture("complete"), text, None).expect_err(text);
        assert!(
            matches!(error, RunRefusal::AnotherKind { .. }),
            "{text}: {error}"
        );
    }
}

/// Untrusted input: a text that is too large, not YAML, or a bomb is refused, and nothing of it
/// is quoted.
#[test]
fn a_file_beyond_the_limits_is_refused() {
    let large = format!("{}#{}", exported("pass"), "x".repeat(262_144));
    let bomb = "a: &a [x, x]\nb: &b [*a, *a]\nc: [*b, *b]\n".to_owned() + &"d: &d {}\n".repeat(200);
    for text in [large.as_str(), "secret: [", &bomb, "a: 1\n---\na: 2\n"] {
        let error = attach_text(&fixture("complete"), text, None).expect_err("refused");
        assert!(matches!(error, RunRefusal::Unreadable { .. }), "{error}");
        assert!(!error.to_string().contains("secret"), "{error}");
    }
}

/// A field with another type than the one Litmus writes is refused by its path.
#[test]
fn a_field_that_holds_something_else_is_refused() {
    for (pointer, value) in [
        ("/metadata/uid", Value::Null),
        ("/metadata/labels/chaosUID", json!(1)),
        ("/spec/engine", json!(["a"])),
        ("/status/experimentStatus", json!("Pass")),
        ("/status/experimentStatus/verdict", json!(true)),
        ("/status/history/passedRuns", json!(1.5)),
        ("/status/history/passedRuns", json!(u64::MAX)),
        ("/status/history/targets", json!("all")),
        ("/status/probeStatuses/0/name", Value::Null),
        ("/status/probeStatuses/1/status/verdict", Value::Null),
    ] {
        let text = pass_with(&[(pointer, value)]);
        let error = attach_text(&fixture("complete"), &text, None).expect_err(pointer);
        let RunRefusal::NoValue { field, .. } = &error else {
            panic!("{pointer}: {error}");
        };
        let path = pointer.trim_start_matches('/').replace('/', ".");
        let path = path.replace(".0.", "[0].").replace(".1.", "[1].");
        assert!(field.starts_with(&path), "{pointer}: {field}");
    }
}

/// A JSON export gives the reading its YAML form gives.
#[test]
fn a_json_export_reads_like_a_yaml_one() {
    let text = pass_with(&[]);
    let file = ExportedFile {
        name: "pass.JSON",
        text: &text,
    };
    let result = result_of_run(&fixture("complete"), file, None).expect("a result");
    let yaml = attached("pass", "complete");
    assert_eq!(result.probes, yaml.probes);
    assert_eq!(result.reading, yaml.reading);
    let not_json = ExportedFile {
        name: "pass.json",
        text: "kind: ChaosResult",
    };
    result_of_run(&fixture("complete"), not_json, None).expect_err("YAML");
}

// Wording of results

#[test]
fn forbidden_words() {
    let mut texts: Vec<String> = ATTACHABLE
        .iter()
        .map(|(name, proposal, _)| attached(name, proposal).to_yaml().expect("YAML"))
        .collect();
    texts.push(refused("awaited", "complete"));
    texts.push(refused("other-engine", "complete"));
    texts.push(refused("pass", "complete-retitled"));
    texts.push(
        attach_text(&fixture("complete"), "a: 1", None)
            .expect_err("refused")
            .to_string(),
    );
    for text in texts {
        let text = text.to_lowercase();
        for never in [
            "prove",
            "proof",
            "confirm",
            "disprove",
            "redundan",
            "alternative",
            "fallback",
            "spof",
            "caused",
            "approv",
        ] {
            assert!(!text.contains(never), "{never}: {text}");
        }
    }
}

/// Every result says what its reading is, and that it was observed once.
#[test]
fn every_result_says_how_much_was_observed() {
    for (name, proposal, reading) in ATTACHABLE {
        let result = attached(name, proposal);
        assert!(says(&result, reading.name()), "{name}");
        assert!(says(&result, "observed once, in one environment"), "{name}");
    }
}

/// The same files give the same result.
#[test]
fn deterministic() {
    for (name, proposal, _) in ATTACHABLE {
        assert_eq!(attached(name, proposal), attached(name, proposal));
    }
}
