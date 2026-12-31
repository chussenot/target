//! The document of a result as the contract reads and writes it: "Result document" of the spec
//! `execution-results`. How one is made from a run is tested in `target-litmus`.

use serde_json::{Value, json};
use target_proposal::{ExperimentResult, ResultReadError, RunTime};

const DIGEST: &str = "8d8cabb09eefe596ea97b1949207c0f76e3d0096e6ef1c5bae63047a8ce9373c";

fn document() -> Value {
    json!({
        "apiVersion": "target.internal/v1alpha1",
        "kind": "ResilienceExperimentResult",
        "proposalId": "tgt-hub-selector-97126965a5",
        "proposalDigest": DIGEST,
        "reading": "supports",
        "explanation": [
            "The outcome supports the hypothesis. It was observed once, in one environment.",
        ],
        "verdict": "Pass",
        "phase": "Completed",
        "time": {"kind": "chaosEngine", "at": "2026-12-30T21:45:22Z"},
        "workloads": [{"kind": "deployment", "name": "hub-selector"}],
        "probes": [
            {"name": "pre-a", "role": "precondition", "verdict": "Passed", "description": "x"},
            {"name": "hyp-a", "role": "hypothesis", "verdict": "Passed"},
        ],
        "counters": {"passedRuns": 1, "failedRuns": 0, "stoppedRuns": 0},
        "chaosResult": {
            "name": "n", "namespace": "s", "uid": "u", "chaosUid": "c", "jobName": "j",
        },
        "original": {"fileName": "pass.yaml", "sha256": DIGEST},
    })
}

fn with(pointer: &str, value: Value) -> Value {
    let mut document = document();
    let (parent, key) = pointer.rsplit_once('/').expect("a pointer");
    document.pointer_mut(parent).expect(pointer)[key] = value;
    document
}

/// The document of a run that ended with an error: no other reading goes with one.
fn errored() -> Value {
    let mut document = run("inconclusive", "Error", &[]);
    document["errorOutput"] = json!({"errorCode": "C", "reason": "r"});
    document
}

/// JSON is YAML: the reader takes the document as `serde_json` writes it.
fn read(document: &Value) -> Result<ExperimentResult, ResultReadError> {
    ExperimentResult::from_yaml(&document.to_string())
}

fn fields(document: &Value) -> Vec<String> {
    match read(document).expect_err("refused") {
        ResultReadError::Invalid(reasons) => reasons.into_iter().map(|r| r.field).collect(),
        error @ ResultReadError::Unreadable(_) => panic!("{error}"),
    }
}

#[test]
fn a_result_reads_back_as_written() {
    for document in [document(), errored()] {
        let result = read(&document).expect("a result");
        assert_eq!(serde_json::to_value(&result).expect("JSON"), document);
        let yaml = result.to_yaml().expect("YAML");
        assert_eq!(ExperimentResult::from_yaml(&yaml), Ok(result));
    }
}

#[test]
fn unknown_field_refused() {
    for pointer in [
        "/label",
        "/time/clock",
        "/probes/0/url",
        "/counters/runs",
        "/chaosResult/labels",
        "/original/content",
        "/workloads/0/chaosStatus",
    ] {
        let path = pointer[1..].replace("/0/", "[0]/").replace('/', ".");
        assert_eq!(fields(&with(pointer, json!("x"))), [path]);
    }
    let mut stack = errored();
    stack["errorOutput"]["stack"] = json!("x");
    assert_eq!(fields(&stack), ["errorOutput.stack"]);
    let mut without_time = with("/time", json!({"kind": "notKnown", "at": "x"}));
    assert_eq!(fields(&without_time), ["time.at"]);
    without_time["time"] = json!({"kind": "notKnown"});
    assert_eq!(
        read(&without_time).expect("a result").time,
        RunTime::NotKnown {}
    );
}

#[test]
fn a_value_that_is_not_of_the_document_is_refused() {
    for (pointer, value) in [
        ("/kind", json!("ResilienceExperimentProposal")),
        ("/apiVersion", json!("target.internal/v1")),
        ("/reading", json!("proves")),
        ("/proposalDigest", json!("8d8cabb09eef")),
        ("/proposalDigest", json!(DIGEST.to_uppercase())),
        ("/original/sha256", json!("")),
        ("/time/at", json!("2026-12-30")),
        ("/time/at", json!("2026-13-30T21:45:22Z")),
        ("/time/at", json!("2026-12-30T24:45:22Z")),
        ("/time/at", json!("2026-12-30T21:45:22+00:00")),
        ("/counters/passedRuns", json!(-1)),
        ("/errorOutput", Value::Null),
        ("/probes/0/role", json!("other")),
    ] {
        let path = pointer[1..].replace("/0/", "[0]/").replace('/', ".");
        assert_eq!(fields(&with(pointer, value)), [path]);
    }
    for field in ["proposalId", "reading", "time", "counters", "original"] {
        let mut document = document();
        document.as_object_mut().expect("a mapping").remove(field);
        assert!(fields(&document)[0].starts_with(field), "{field}");
    }
}

/// The workloads are text somebody else wrote, and are shown: they have a form and an end.
#[test]
fn a_workload_that_is_no_workload_is_refused() {
    let of = |kind: &str, name: &str| json!([{"kind": kind, "name": name}]);
    let long = "a".repeat(64);
    for kind in ["", "a b", "a-b", "<b>", "é", &long] {
        assert_eq!(
            fields(&with("/workloads", of(kind, "a"))),
            ["workloads[0].kind"]
        );
    }
    for name in ["", "A", "a b", "-a", "http://a", "a\nb"] {
        assert_eq!(
            fields(&with("/workloads", of("a", name))),
            ["workloads[0].name"]
        );
    }
    let many = |count: usize| {
        with(
            "/workloads",
            json!(vec![json!({"kind": "a", "name": "b"}); count]),
        )
    };
    assert_eq!(read(&many(20)).expect("a result").workloads().len(), 20);
    assert_eq!(fields(&many(21)), ["workloads"]);
}

#[test]
fn a_result_without_workloads_reads() {
    let mut document = document();
    document
        .as_object_mut()
        .expect("a mapping")
        .remove("workloads");
    let result = read(&document).expect("a result");
    assert_eq!(result.workloads(), []);
    assert!(!result.to_yaml().expect("YAML").contains("workloads"));
}

const WHY: &str = "Every probe passed, from before the first deletion to the end of the run.";

/// The document with this reading, verdict and probes, each a name, a role and a verdict.
fn run(reading: &str, verdict: &str, probes: &[(&str, &str, &str)]) -> Value {
    let outcome = match reading {
        "inconclusive" => "is inconclusive for".to_owned(),
        reading => reading.to_owned(),
    };
    let mut document = document();
    document["reading"] = json!(reading);
    document["verdict"] = json!(verdict);
    document["explanation"] = json!([format!(
        "The outcome {outcome} the hypothesis. It was observed once, in one environment."
    )]);
    document["probes"] = probes
        .iter()
        .map(|(name, role, verdict)| json!({"name": name, "role": role, "verdict": verdict}))
        .collect();
    document
}

#[test]
fn reading_that_its_own_probes_deny() {
    let pre = |verdict| ("pre-a", "precondition", verdict);
    let hyp = |verdict| ("hyp-a", "hypothesis", verdict);
    let other = ("hyp-b", "hypothesis", "Failed");
    let added = |verdict| ("b", "unknown", verdict);
    let both = [pre("Passed"), hyp("Passed")];
    let failed = [pre("Passed"), hyp("Failed")];

    read(&run("supports", "Pass", &both)).expect("a result");
    for (verdict, probes) in [
        ("Fail", &both[..]),
        ("Stopped", &both),
        ("Error", &both),
        ("Pass", &failed),
        ("Pass", &[pre("Passed"), hyp("N/A")]),
        ("Pass", &[pre("Passed")]),
        ("Pass", &[pre("Passed"), hyp("Passed"), added("Passed")]),
        ("Pass", &[]),
    ] {
        let document = run("supports", verdict, probes);
        assert_eq!(fields(&document), ["reading"], "{verdict} {probes:?}");
    }

    for verdict in ["Fail", "Stopped"] {
        read(&run("contradicts", verdict, &failed)).expect("a result");
    }
    for (verdict, probes) in [
        ("Pass", &failed[..]),
        ("Error", &failed),
        ("Stopped", &both),
        ("Stopped", &[pre("N/A"), hyp("Failed")]),
        ("Stopped", &[pre("Failed"), hyp("Failed")]),
        ("Stopped", &[hyp("Failed")]),
        // The precondition that passed is of another probe.
        ("Stopped", &[pre("Passed"), hyp("Passed"), other]),
        ("Fail", &[pre("Passed"), hyp("Failed"), added("Passed")]),
        ("Fail", &[]),
    ] {
        let document = run("contradicts", verdict, probes);
        assert_eq!(fields(&document), ["reading"], "{verdict} {probes:?}");
    }

    // An error of the run leaves nothing to read, whatever is beside it.
    for (reading, verdict, probes) in [
        ("supports", "Pass", &both),
        ("contradicts", "Stopped", &failed),
        ("contradicts", "Fail", &failed),
    ] {
        for error in [json!({}), json!({"errorCode": "C"})] {
            let mut document = run(reading, verdict, probes);
            document["errorOutput"] = error;
            assert_eq!(fields(&document), ["reading"], "{reading} {verdict}");
            document = run("inconclusive", verdict, probes);
            document["errorOutput"] = json!({"errorCode": "C"});
            read(&document).expect("a result");
        }
    }

    // Nothing makes an inconclusive one impossible.
    for verdict in ["Pass", "Fail", "Stopped", "Error", "Skipped"] {
        for probes in [&both[..], &failed, &[]] {
            read(&run("inconclusive", verdict, probes)).expect("a result");
        }
    }
}

/// The lines are shown as those of TARGET.
#[test]
fn line_target_does_not_write() {
    let outcome = document()["explanation"][0].clone();
    let with_lines = |lines: Value| with("/explanation", lines);
    read(&with_lines(json!([outcome, WHY]))).expect("a result");
    for line in ["Approved for production.", "", &format!("{WHY} ")] {
        let document = with_lines(json!([outcome, WHY, line]));
        assert_eq!(fields(&document), ["explanation[2]"]);
        let error = read(&document).expect_err("refused").to_string();
        assert!(!error.contains("Approved"), "{error}");
    }
    // The first line says the reading, and no other does.
    let another =
        "The outcome contradicts the hypothesis. It was observed once, in one environment.";
    assert_eq!(fields(&with_lines(json!([]))), ["explanation"]);
    assert_eq!(fields(&with_lines(json!([WHY]))), ["explanation[0]"]);
    assert_eq!(fields(&with_lines(json!([another]))), ["explanation[0]"]);
    assert_eq!(
        fields(&with_lines(json!([outcome, another]))),
        ["explanation[1]"]
    );
    // A file of nothing else gets no more reasons than any other.
    let many = with_lines(json!(vec!["x"; 5_000]));
    assert_eq!(fields(&many).len(), 101);
}

#[test]
fn a_text_that_is_no_document_is_refused() {
    for text in ["[", "a: 1\n---\nb: 2\n", &" ".repeat(262_145)] {
        let error = ExperimentResult::from_yaml(text).expect_err("refused");
        assert!(matches!(error, ResultReadError::Unreadable(_)), "{error}");
    }
}

/// The name is the id and the start of the SHA-256 of the canonical JSON: the form and the
/// comments of the file do not count, any value does.
#[test]
fn the_file_name_follows_from_the_content() {
    let result = read(&document()).expect("a result");
    let name = result.file_name().expect("a name");
    let hash = name
        .strip_prefix("tgt-hub-selector-97126965a5.")
        .and_then(|rest| rest.strip_suffix(".result.yaml"))
        .expect("the id and the suffix");
    assert_eq!(hash.len(), 12);
    assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
    let commented = format!("# a note\n{}", result.to_yaml().expect("YAML"));
    let commented = ExperimentResult::from_yaml(&commented).expect("a result");
    assert_eq!(commented.file_name().expect("a name"), name);
    let other = read(&with("/phase", json!("Skipped"))).expect("a result");
    assert_ne!(other.file_name().expect("a name"), name);
}

/// Text of an untrusted file: it reads back as it was, whatever it holds.
#[test]
fn hostile_text_reads_back() {
    for text in [
        "",
        " a ",
        "a\nb\n",
        "a\r\nb",
        "\u{1b}[31m",
        "- a: b # c",
        "'\"",
        "yes",
        "~",
        "30",
        "\t",
        "<script>alert(1)</script>",
        "a\n\n  b\n ",
        "\u{2028}",
        "é…",
        "|",
        "&a *a",
        "---\n...\n",
    ] {
        for pointer in ["/phase", "/probes/0/description", "/errorOutput/reason"] {
            let document = if pointer == "/errorOutput/reason" {
                errored()
            } else {
                document()
            };
            let mut result = read(&document).expect("a result");
            match pointer {
                "/phase" => text.clone_into(&mut result.phase),
                "/errorOutput/reason" => {
                    result.error_output.as_mut().expect("an error").reason = Some(text.to_owned());
                }
                _ => result.probes[0].description = Some(text.to_owned()),
            }
            let yaml = result.to_yaml().expect("YAML");
            assert_eq!(
                ExperimentResult::from_yaml(&yaml).as_ref(),
                Ok(&result),
                "{text:?} at {pointer}:\n{yaml}"
            );
        }
    }
}

/// A line belongs to the readings TARGET writes it for: beside another it would be a false word.
#[test]
fn line_of_another_reading() {
    use target_proposal::explanation as line;
    let probes = [
        ("pre-a", "precondition", "Passed"),
        ("hyp-a", "hypothesis", "Failed"),
    ];
    let passed = [probes[0], ("hyp-a", "hypothesis", "Passed")];
    let documents = [
        run("supports", "Pass", &passed),
        run("contradicts", "Fail", &probes),
        run("inconclusive", "Stopped", &probes),
    ];
    let lines = [
        (line::EVERY_PROBE_PASSED, [true, false, false]),
        (line::PODS_NOT_SHOWN, [true, false, false]),
        (line::HYPOTHESIS_FAILED, [false, true, false]),
        (line::ORDER_NOT_SHOWN, [false, true, false]),
        (line::WORKLOADS_TO_CHECK, [true, true, true]),
        (line::MORE_WORKLOADS, [true, true, true]),
        (line::NOTHING_DELETED, [false, false, true]),
        (line::ENDED_WITH_AN_ERROR, [false, false, true]),
        (line::PRECONDITION_FAILED, [false, false, true]),
        (line::NO_COMBINATION, [false, false, true]),
    ];
    for (text, taken) in lines {
        for (document, taken) in documents.iter().zip(taken) {
            let mut document = document.clone();
            let explanation = document["explanation"].as_array_mut().expect("a list");
            explanation.push(json!(text));
            if taken {
                read(&document).expect(text);
            } else {
                assert_eq!(fields(&document), ["explanation[1]"], "{text}");
            }
        }
    }
}
