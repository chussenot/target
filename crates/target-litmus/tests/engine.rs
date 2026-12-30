//! The `ChaosEngine` an export writes: the scenarios of the spec `litmus-export` about the
//! engine itself. Quotes are asserted on the text, and on what a second YAML reader reads.

use std::collections::BTreeMap;

use serde_yaml_ng::Value;
use target_litmus::{Exportable, LITMUS_VERSION, Refusal, TOOL_VERSION};
use target_proposal::{FaultScope, Proposal, WorkloadKind};

mod common;

use common::{EXPORTABLE, at, engine, engine_of, exportable, fixture, read, string};

/// The environment of the fault, by name. Each value must be a string.
fn tunables(engine: &Value) -> BTreeMap<&str, &str> {
    let env = at(engine, "spec.experiments.0.spec.components.env")
        .as_sequence()
        .expect("a list");
    let by_name: BTreeMap<&str, &str> = env
        .iter()
        .map(|variable| (string(variable, "name"), string(variable, "value")))
        .collect();
    assert_eq!(by_name.len(), env.len(), "a tunable is written twice");
    by_name
}

fn refusal(name: &str) -> Refusal {
    let complete = fixture(name).into_complete().expect("complete");
    Exportable::new(complete).expect_err(name)
}

/// Refused with `unsupported-parameter`, with these texts in the reason.
fn assert_unsupported(name: &str, texts: &[&str]) {
    let refusal = refusal(name);
    assert_eq!(refusal.id(), "unsupported-parameter", "{name}");
    let words = refusal.to_string();
    for text in texts {
        assert!(words.contains(text), "{name}: {words}");
    }
}

#[test]
fn stopped_engine() {
    for name in EXPORTABLE {
        let engine = engine(name);
        assert_eq!(engine.matches("engineState:").count(), 1);
        assert!(engine.contains("\n  engineState: stop\n"), "{name}");
        assert_eq!(string(&read(&engine), "spec.engineState"), "stop");
    }
}

#[test]
fn coordinates_of_the_complete_fixture() {
    let engine = read(&engine("complete"));
    assert_eq!(string(&engine, "spec.appinfo.appns"), "shop");
    assert_eq!(string(&engine, "spec.appinfo.applabel"), "app=hub-selector");
    assert_eq!(string(&engine, "spec.appinfo.appkind"), "deployment");
    assert_eq!(string(&engine, "metadata.namespace"), "shop");
}

#[test]
fn selector_with_two_requirements() {
    assert_unsupported(
        "selector-multi",
        &["Litmus would select the pods that match either requirement"],
    );
}

#[test]
fn set_based_selector() {
    assert_unsupported("selector-set-based", &["set-based"]);
}

#[test]
fn inequality_double_equals_and_empty_value() {
    for (name, form) in [
        ("selector-not-equal", "`key!=value`"),
        ("selector-double-equal", "`key==value`"),
        ("selector-empty-value", "an empty value, `key=`"),
    ] {
        assert_unsupported(name, &[form, "takes `key=value` only"]);
    }
}

#[test]
fn kind_the_export_does_not_take() {
    for (name, kind) in [
        ("kind-statefulset", "`statefulset`"),
        ("kind-daemonset", "`daemonset`"),
    ] {
        assert_unsupported(name, &[kind, "takes `deployment` only"]);
    }
}

#[test]
fn every_unsupported_parameter_is_named_at_once() {
    let mut proposal = fixture("selector-multi");
    proposal.workload.kind = Some(WorkloadKind::DaemonSet);
    let complete = proposal.into_complete().expect("complete");
    let words = Exportable::new(complete)
        .expect_err("two reasons")
        .to_string();
    assert!(words.contains("`workload.kind`") && words.contains("`workload.selector`"));
}

#[test]
fn tunables_of_the_complete_fixture() {
    let text = engine("complete");
    let engine = read(&text);
    let expected = BTreeMap::from([
        ("TOTAL_CHAOS_DURATION", "30"),
        ("CHAOS_INTERVAL", "10"),
        ("FORCE", "false"),
        ("PODS_AFFECTED_PERC", "0"),
        ("SEQUENCE", "parallel"),
        ("RAMP_TIME", "0"),
        ("RANDOMNESS", "false"),
        ("POD_TERMINATION_ORDER", "random"),
        ("DEFAULT_HEALTH_CHECK", "true"),
    ]);
    assert_eq!(tunables(&engine), expected);
    for (name, value) in expected {
        let lines = format!("- name: {name}\n          value: \"{value}\"\n");
        assert!(text.contains(&lines), "{name}: {text}");
    }

    assert!(text.contains("\n  jobCleanUpPolicy: retain\n"));
    let timeouts = at(
        &engine,
        "spec.experiments.0.spec.components.statusCheckTimeouts",
    );
    assert_eq!(at(timeouts, "delay").as_u64(), Some(2));
    assert_eq!(at(timeouts, "timeout").as_u64(), Some(180));
}

#[test]
fn a_share_of_the_pods_is_the_percent() {
    let mut proposal = fixture("complete");
    proposal.fault.scope = FaultScope::Percent { percent: 50 };
    let engine = read(&engine_of(proposal));
    assert_eq!(tunables(&engine)["PODS_AFFECTED_PERC"], "50");
}

/// Every string of the engine that is not one of the closed words of the manifest is between
/// double quotes in the text, and a string for the second reader.
#[test]
fn strings_stay_strings_for_another_reader() {
    // Texts a reader of YAML 1.1 or 1.2 takes for something else when they have no quotes.
    for hostile in ["30", "1e3", "0x1F", "yes", "null", "~", "a: b", "# a", "\n"] {
        let mut proposal = fixture("complete");
        proposal.workload.service_account = Some(hostile.to_owned());
        proposal.workload.environment = Some(hostile.to_owned());
        proposal.safety.allowed_environments = vec![hostile.to_owned()];
        let text = engine_of(proposal);
        let engine = read(&text);
        assert_eq!(string(&engine, "spec.chaosServiceAccount"), hostile);
        let environment = at(&engine, "metadata.annotations")
            .get("target.internal/environment")
            .and_then(Value::as_str);
        assert_eq!(environment, Some(hostile));
        assert_eq!(tunables(&engine).len(), 9);
    }
    for name in EXPORTABLE {
        for line in engine(name).lines() {
            let Some((_, value)) = line.split_once(": ") else {
                continue;
            };
            let closed = [
                "litmuschaos.io/v1alpha1",
                "ChaosEngine",
                "stop",
                "deployment",
                "retain",
                "pod-delete",
            ];
            let quoted = value.starts_with('"') && value.ends_with('"');
            let number = ["delay", "timeout"]
                .iter()
                .any(|field| line.trim_start().starts_with(&format!("{field}: ")));
            let tunable = line.trim_start().starts_with("- name: ")
                && value.chars().all(|c| c.is_ascii_uppercase() || c == '_');
            assert!(
                quoted || number || tunable || closed.contains(&value),
                "{name}: {line}"
            );
        }
    }
}

#[test]
fn fields_never_written() {
    for name in EXPORTABLE {
        let engine = engine(name);
        for never in [
            "TARGET_PODS",
            "NODE_LABEL",
            "annotationCheck",
            "labelMatchMode",
            "initialDelaySeconds",
            "sloProbe",
            "evaluationTimeout",
        ] {
            assert!(!engine.contains(never), "{name}: {never}");
        }
    }
}

#[test]
fn never_a_forced_deletion() {
    for name in EXPORTABLE {
        let text = engine(name);
        assert_eq!(text.matches("name: FORCE\n").count(), 1);
        assert!(text.contains("name: FORCE\n          value: \"false\"\n"));
        assert_eq!(tunables(&read(&text))["FORCE"], "false");
    }
}

#[test]
fn service_account_referenced() {
    let text = engine("complete");
    let engine = read(&text);
    assert_eq!(string(&engine, "spec.chaosServiceAccount"), "litmus-runner");
    assert_eq!(string(&engine, "kind"), "ChaosEngine");
    assert_eq!(string(&engine, "apiVersion"), "litmuschaos.io/v1alpha1");
    // One document, and no resource beside the engine.
    assert_eq!(text.matches("\nkind: ").count(), 1);
    assert!(!text.contains("---"));
}

#[test]
fn name_of_the_engine() {
    let mut names = Vec::new();
    for name in ["complete", "complete-retitled"] {
        let proposal = fixture(name);
        let digest = proposal.digest().expect("a digest");
        let expected = format!("{}-{}", proposal.id, &digest[..12]);
        assert!(expected.len() <= 48);
        assert_eq!(string(&read(&engine(name)), "metadata.name"), expected);
        assert_eq!(
            exportable(proposal).engine_name().expect("a name"),
            expected
        );
        names.push(expected);
    }
    assert!(
        names
            .iter()
            .all(|name| name.starts_with("tgt-hub-selector-97126965a5-"))
    );
    assert_ne!(names[0], names[1]);
}

#[test]
fn the_longest_name_holds_48_characters() {
    let mut proposal = fixture("complete");
    proposal.origin.target_ref = format!("component:default/{}", "a".repeat(200));
    proposal.id = proposal.expected_id();
    let name = exportable(proposal).engine_name().expect("a name");
    assert_eq!(name.len(), 48);
}

#[test]
fn refs_travel_as_annotations() {
    let mut proposal = fixture("complete");
    let digest = proposal.digest().expect("a digest");
    let snapshot = proposal.origin.snapshot_id.clone();
    let engine = read(&engine("complete"));
    let texts = |path: &str| -> BTreeMap<String, String> {
        serde_yaml_ng::from_value(at(&engine, path).clone()).expect("a map of strings")
    };
    let annotations = texts("metadata.annotations");
    let named = |name: &str| annotations[&format!("target.internal/{name}")].as_str();
    assert_eq!(named("target-ref"), "component:default/hub-selector");
    assert_eq!(named("observed-refs"), "component:default/hub-selector");
    assert_eq!(named("snapshot-id"), snapshot);
    assert_eq!(named("digest"), digest);

    let labels = texts("metadata.labels");
    assert_eq!(
        labels,
        BTreeMap::from([
            ("proposal-id", proposal.id.as_str()),
            ("proposal-digest", &digest[..12]),
            ("tool-version", TOOL_VERSION),
            ("litmus-version", LITMUS_VERSION),
        ])
        .into_iter()
        .map(|(name, value)| (format!("target.internal/{name}"), value.to_owned()))
        .collect()
    );
    for value in labels.values() {
        assert!(value.len() <= 63 && !value.contains(':'), "{value}");
    }

    // Two probes that observe two entities, one of them twice: each ref once, sorted.
    let probe = proposal.validation.probes[0].clone();
    for (name, observes) in [("b", "component:default/a"), ("c", "component:default/a")] {
        let mut probe = probe.clone();
        probe.name = name.to_owned();
        probe.observes = observes.to_owned();
        proposal.validation.probes.push(probe);
    }
    supply_probe_urls(&mut proposal);
    let engine = read(&engine_of(proposal));
    let observed = at(&engine, "metadata.annotations").get("target.internal/observed-refs");
    assert_eq!(
        observed.and_then(Value::as_str),
        Some("component:default/a,component:default/hub-selector")
    );
}

/// Gives every probe the resolution entry a supplied URL needs.
fn supply_probe_urls(proposal: &mut Proposal) {
    let entry = proposal
        .resolution
        .iter()
        .find(|entry| entry.field == "validation.probes[0].url")
        .expect("the entry of the first probe")
        .clone();
    for index in 1..proposal.validation.probes.len() {
        let mut entry = entry.clone();
        entry.field = format!("validation.probes[{index}].url");
        proposal.resolution.push(entry);
    }
}

#[test]
fn environment_named_in_the_engine() {
    let engine = read(&engine("complete"));
    let environment = at(&engine, "metadata.annotations").get("target.internal/environment");
    assert_eq!(environment.and_then(Value::as_str), Some("kind-test"));
}

#[test]
fn the_same_proposal_gives_the_same_engine() {
    assert_eq!(engine("complete"), engine("complete"));
    assert_eq!(engine("complete"), engine("complete-json"));
}

/// `complete` with one more field, in a section of the document or at its root, is refused: the
/// contract is closed, so what it has no field for cannot be asked. The options of the command
/// line are the other half, tested with the command.
fn assert_no_field(names: &[&str]) {
    let complete = fixture("complete").to_yaml().expect("YAML");
    for name in names {
        for section in ["", "workload:\n  ", "fault:\n  ", "safety:\n  "] {
            let text = if section.is_empty() {
                format!("{name}: active\n{complete}")
            } else {
                complete.replacen(
                    &format!("\n{section}"),
                    &format!("\n{section}{name}: active\n  "),
                    1,
                )
            };
            assert_ne!(text, complete);
            let refusal = Proposal::from_yaml(&text).expect_err(name).to_string();
            assert!(refusal.contains(name), "{refusal}");
        }
    }
}

#[test]
fn no_way_to_export_an_active_engine() {
    assert_no_field(&["engineState", "state", "active"]);
}

#[test]
fn fixed_tunables_cannot_be_set() {
    assert_no_field(&[
        "forced",
        "force",
        "termination",
        "sequence",
        "rampTime",
        "randomness",
        "terminationOrder",
        "jobCleanUpPolicy",
    ]);
}
