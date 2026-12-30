//! The probes of an exported engine: the scenarios of "Probe pair per proposal probe" of the
//! spec `litmus-export`.

use serde_yaml_ng::Value;
use target_litmus::ProbeRole;

mod common;

use common::{EXPORTABLE, at, engine, engine_of, fixture, read, string, with_more_probes};

const PROBES: &str = "spec.experiments.0.spec.probe";

fn probes(engine: &Value) -> &Vec<Value> {
    at(engine, PROBES).as_sequence().expect("a list")
}

#[test]
fn probes_of_the_complete_fixture() {
    let text = engine("complete");
    let engine = read(&text);
    let probes = probes(&engine);
    assert_eq!(probes.len(), 2);
    for (probe, (name, mode)) in probes.iter().zip([
        ("pre-hub-selector", "SOT"),
        ("hyp-hub-selector", "Continuous"),
    ]) {
        assert_eq!(string(probe, "name"), name);
        assert_eq!(string(probe, "mode"), mode);
        assert_eq!(
            at(probe, "runProperties.stopOnFailure").as_bool(),
            Some(true)
        );
        let inputs = at(probe, "httpProbe/inputs");
        assert_eq!(
            string(inputs, "url"),
            "http://hub-selector.shop.svc.cluster.local:8080/health"
        );
        assert_eq!(string(inputs, "method.get.responseCode"), "200");
        assert_eq!(string(inputs, "method.get.criteria"), "==");
        assert_eq!(at(inputs, "insecureSkipVerify").as_bool(), Some(false));
        assert_eq!(string(probe, "runProperties.probeTimeout"), "2s");
        assert_eq!(string(probe, "runProperties.interval"), "2s");
        assert_eq!(at(probe, "runProperties.attempt").as_u64(), Some(3));
    }
    // Only a continuous probe is checked again and again.
    assert_eq!(
        string(&probes[1], "runProperties.probePollingInterval"),
        "2s"
    );
    assert_eq!(text.matches("probePollingInterval").count(), 1);
    assert_eq!(text.matches("responseCode: \"200\"\n").count(), 2);
}

#[test]
fn nothing_but_http_get() {
    for name in EXPORTABLE {
        let text = engine(name);
        for probe in probes(&read(&text)) {
            assert_eq!(string(probe, "type"), "httpProbe");
            let method = at(probe, "httpProbe/inputs.method").as_mapping();
            let methods: Vec<_> = method.expect("a mapping").keys().collect();
            assert_eq!(methods, [&Value::from("get")]);
        }
        let lower = text.to_lowercase();
        for never in ["headers", "secret", "token", "cmdprobe", "command"] {
            assert!(!lower.contains(never), "{name}: {never}");
        }
    }
}

#[test]
fn every_precondition_is_before_any_hypothesis_probe() {
    let proposal = with_more_probes(fixture("complete"), &["pre-b", "c"]);
    let engine = read(&engine_of(proposal));
    let names: Vec<&str> = probes(&engine)
        .iter()
        .map(|probe| string(probe, "name"))
        .collect();
    assert_eq!(
        names,
        [
            "pre-hub-selector",
            "pre-pre-b",
            "pre-c",
            "hyp-hub-selector",
            "hyp-pre-b",
            "hyp-c",
        ]
    );
}

#[test]
fn the_role_of_a_probe_reads_back_from_its_name() {
    let proposal = with_more_probes(fixture("complete"), &["pre-b"]);
    let engine = read(&engine_of(proposal));
    for probe in probes(&engine) {
        let (role, of) = ProbeRole::read(string(probe, "name")).expect("a role");
        assert!(["hub-selector", "pre-b"].contains(&of));
        let mode = match role {
            ProbeRole::Precondition => "SOT",
            ProbeRole::Hypothesis => "Continuous",
        };
        assert_eq!(string(probe, "mode"), mode);
    }
}

/// Each probe keeps its own URL, status and timings, and an HTTPS certificate is verified.
#[test]
fn a_pair_is_of_one_probe() {
    let mut proposal = with_more_probes(fixture("complete"), &["b"]);
    let second = &mut proposal.validation.probes[1];
    second.url = Some("https://hub-selector.shop.svc/ready".to_owned());
    second.expected_status = 204;
    second.timeout_seconds = 5;
    second.interval_seconds = 7;
    second.attempts = 1;
    let engine = read(&engine_of(proposal));
    for index in [1, 3] {
        let probe = &probes(&engine)[index];
        let inputs = at(probe, "httpProbe/inputs");
        assert_eq!(string(inputs, "url"), "https://hub-selector.shop.svc/ready");
        assert_eq!(string(inputs, "method.get.responseCode"), "204");
        assert_eq!(at(inputs, "insecureSkipVerify").as_bool(), Some(false));
        assert_eq!(string(probe, "runProperties.probeTimeout"), "5s");
        assert_eq!(string(probe, "runProperties.interval"), "7s");
        assert_eq!(at(probe, "runProperties.attempt").as_u64(), Some(1));
    }
}
