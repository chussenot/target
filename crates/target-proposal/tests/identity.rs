//! The scenarios of `experiment-proposal-contract` on the identity of a proposal:
//! "Deterministic proposal id" and "Digest of the whole document". That validation refuses an
//! id that does not follow from the origin is in `rules.rs`.

use serde_json::{Value, json};
use target_proposal::canonical_json::{sha256_hex, to_canonical_json};
use target_proposal::{FaultKind, HypothesisKind, LabelId, Proposal, proposal_id};

mod common;

use common::{COMPLETE, Rng, commented_and_reordered, complete, complete_value, with};

fn id_of(target_ref: &str) -> String {
    proposal_id(
        target_ref,
        LabelId::PotentialSpof,
        HypothesisKind::ReplicaTolerance,
        FaultKind::PodDelete,
    )
}

fn read(document: &Value) -> Proposal {
    Proposal::from_json(&document.to_string()).expect("a proposal")
}

fn digest(proposal: &Proposal) -> String {
    proposal.digest().expect("integers and text only")
}

/// The rule of RFC 1123 for one label of a name.
fn is_dns_label(text: &str) -> bool {
    let inner = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    (1..=63).contains(&text.len())
        && text.chars().all(inner)
        && !text.starts_with('-')
        && !text.ends_with('-')
}

// ---------------------------------------------------------------------------------------
// Deterministic proposal id
// ---------------------------------------------------------------------------------------

#[test]
fn id_of_the_complete_fixture() {
    let id = complete().expected_id();
    assert_eq!(id, complete().id);
    let hash = id
        .strip_prefix("tgt-hub-selector-")
        .expect("the slug of the target");
    assert_eq!(hash.len(), 10);
    assert!(
        hash.chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    );
    assert!(id.len() <= 35);
}

/// The key is canonical JSON of the four names as a document writes them.
#[test]
fn the_hash_is_taken_on_the_key_of_adr_0021() {
    // The second name holds characters that JSON escapes.
    for (target, slug) in [
        ("component:default/hub-selector", "hub-selector"),
        ("component:default/a\"b\\c\n\u{1f600}", "a-b-c"),
    ] {
        for label in [
            LabelId::FanInHub,
            LabelId::PotentialSpof,
            LabelId::SharedApi,
            LabelId::TransitPoint,
        ] {
            let key = to_canonical_json(&json!({
                "target": target,
                "label": label,
                "hypothesis": HypothesisKind::ReplicaTolerance,
                "fault": FaultKind::PodDelete,
            }))
            .expect("text only");
            assert_eq!(
                proposal_id(
                    target,
                    label,
                    HypothesisKind::ReplicaTolerance,
                    FaultKind::PodDelete
                ),
                format!("tgt-{slug}-{}", &sha256_hex(&key)[..10])
            );
        }
    }
}

/// The draft of the two snapshots is task 2.6: here, two documents that differ by all that a
/// snapshot, a configuration and a person change.
#[test]
fn same_id_on_another_snapshot() {
    let first = complete();
    let mut other = first.clone();
    other.origin.snapshot_id = "0".repeat(64);
    other.origin.dossier.snapshot_id = "0".repeat(64);
    other.origin.tool_version = "9.9.9".to_owned();
    other.origin.analysis.thresholds.potential_spof_floor = 4;
    other.origin.evidence = read(&with("/origin/evidence/value", json!(40)))
        .origin
        .evidence;
    other.workload.environment = Some("prd-eu".to_owned());
    assert_eq!(other.expected_id(), first.expected_id());
    assert_ne!(other.origin.snapshot_id, first.origin.snapshot_id);
    assert_ne!(digest(&other), digest(&first));
}

#[test]
fn the_target_and_the_label_change_the_id() {
    let mut ids = vec![
        id_of("component:default/hub-selector"),
        id_of("resource:default/hub-selector"),
        id_of("component:shop/hub-selector"),
    ];
    for label in [LabelId::FanInHub, LabelId::SharedApi, LabelId::TransitPoint] {
        ids.push(proposal_id(
            "component:default/hub-selector",
            label,
            HypothesisKind::ReplicaTolerance,
            FaultKind::PodDelete,
        ));
    }
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
}

#[test]
fn long_or_unusual_target_name() {
    // 60 characters each, and the same up to the fiftieth.
    let first = format!(
        "component:default/Order_Service__{}_AAAAA",
        "x_Y".repeat(13)
    );
    let second = format!(
        "component:default/Order_Service__{}_BBBBB",
        "x_Y".repeat(13)
    );
    for target in [&first, &second] {
        assert_eq!(target.len(), "component:default/".len() + 60);
        let id = id_of(target);
        assert!(is_dns_label(&id) && id.len() <= 35, "{id}");
    }
    assert_ne!(id_of(&first), id_of(&second));
    assert_eq!(id_of(&first)[..20], id_of(&second)[..20]);
}

#[test]
fn a_name_with_nothing_to_keep_gives_an_id_without_a_slug() {
    for target in ["component:default/___", "component:default/ÉÉ", "", "/"] {
        let id = id_of(target);
        assert_eq!(id.len(), "tgt-".len() + 10, "{id}");
        assert!(is_dns_label(&id), "{id}");
    }
}

#[test]
fn a_slug_is_trimmed_after_the_cut() {
    let id = id_of("component:default/-aaaaaaaaaaaaaaaaaaa-bbb");
    assert!(id.starts_with("tgt-aaaaaaaaaaaaaaaaaaa-"), "{id}");
    assert_eq!(id.len(), "tgt-".len() + 19 + "-".len() + 10);
}

#[test]
fn the_id_is_a_dns_label_for_any_target_ref() {
    let alphabet: Vec<char> = "abcxyz019-_.:/ ABZ~@{\"\\\n\u{0}\u{e9}\u{1f600}"
        .chars()
        .collect();
    for seed in 0..5_000 {
        let mut rng = Rng(seed);
        let length = rng.below(80);
        let mut target: String = (0..length)
            .map(|_| alphabet[rng.below(alphabet.len())])
            .collect();
        if rng.below(2) == 0 {
            target.insert_str(0, "component:default/");
        }
        let id = id_of(&target);
        assert!(
            is_dns_label(&id) && id.len() <= 35 && id.starts_with("tgt-"),
            "seed {seed}: {target:?} gives {id}"
        );
        assert_eq!(id, id_of(&target), "seed {seed}");
    }
}

// ---------------------------------------------------------------------------------------
// Digest of the whole document
// ---------------------------------------------------------------------------------------

#[test]
fn a_change_of_title_is_a_new_version() {
    let retitled = read(&with("/title", json!("another title")));
    assert_eq!(retitled.expected_id(), complete().expected_id());
    assert_ne!(digest(&retitled), digest(&complete()));
}

#[test]
fn digest_printed_not_stored() {
    let digest = digest(&complete());
    assert_eq!(digest.len(), 64);
    assert!(
        digest
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    );
    assert!(!COMPLETE.contains(&digest) && !COMPLETE.contains("digest"));
    assert!(Proposal::from_json(&with("/digest", json!(digest)).to_string()).is_err());
}

/// Every value of the document, the id and the resolution included, is part of the version.
#[test]
fn any_change_of_a_text_is_another_digest() {
    fn texts(value: &Value, pointer: &str, out: &mut Vec<String>) {
        match value {
            Value::Object(members) => {
                for (key, member) in members {
                    texts(member, &format!("{pointer}/{key}"), out);
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    texts(item, &format!("{pointer}/{index}"), out);
                }
            }
            Value::String(_) => out.push(pointer.to_owned()),
            _ => {}
        }
    }
    let mut pointers = Vec::new();
    texts(&complete_value(), "", &mut pointers);
    let mut changed = 0;
    for pointer in pointers {
        let mut document = complete_value();
        *document.pointer_mut(&pointer).expect("the path exists") = json!("changed");
        // A name of a closed list cannot be changed to this one.
        if let Ok(proposal) = Proposal::from_json(&document.to_string()) {
            changed += 1;
            assert_ne!(digest(&proposal), digest(&complete()), "{pointer}");
        }
    }
    assert!(changed > 40, "{changed}");
}

#[test]
fn comments_key_order_and_form_never_change_the_digest() {
    let expected = digest(&complete());
    let reordered = Proposal::from_yaml(&commented_and_reordered()).expect("a proposal");
    assert_eq!(digest(&reordered), expected);
    for seed in 0..200 {
        let mut rng = Rng(seed);
        let json = shuffled(&complete_value(), &mut rng);
        let from_json = Proposal::from_json(&json).expect("a proposal");
        assert_eq!(digest(&from_json), expected, "seed {seed}");
        // JSON of one line is YAML too, and any reader of YAML takes a comment after it.
        let from_yaml =
            Proposal::from_yaml(&format!("# a comment\n{json} # another\n")).expect("a proposal");
        assert_eq!(digest(&from_yaml), expected, "seed {seed}");
    }
}

/// The JSON text of a value, the members of every object in a random order.
fn shuffled(value: &Value, rng: &mut Rng) -> String {
    match value {
        Value::Object(members) => {
            let mut members: Vec<(&String, &Value)> = members.iter().collect();
            rng.shuffle(&mut members);
            let members: Vec<String> = members
                .into_iter()
                .map(|(key, member)| format!("{}: {}", json!(key), shuffled(member, rng)))
                .collect();
            format!("{{{}}}", members.join(", "))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(|item| shuffled(item, rng)).collect();
            format!("[{}]", items.join(", "))
        }
        other => other.to_string(),
    }
}
