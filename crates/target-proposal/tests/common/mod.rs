//! What the tests of this crate share: `complete`, documents that differ from it, and random
//! numbers for the property tests.

// Each test binary uses its own part of this module.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use target_proposal::{Proposal, ReadError};

/// The fixture `complete` of the set `proposals`, in the form the YAML writer gives
/// it.
pub const COMPLETE: &str = include_str!("../../../../fixtures/proposals/complete.yaml");

/// The files of the set `proposals`, by name: `complete`, `invalid/unknown-field`. Sorted.
/// They are read here, in the tests: the crate itself does no IO.
pub fn fixture_names() -> Vec<String> {
    let root = fixtures_dir();
    let mut names = Vec::new();
    for directory in [root.clone(), root.join("invalid")] {
        for entry in fs::read_dir(directory).expect("the set exists") {
            let path = entry.expect("a readable entry").path();
            if path.is_dir() || path.extension().is_some_and(|kind| kind == "md") {
                continue;
            }
            let name = path.strip_prefix(&root).expect("below the set");
            names.push(name.with_extension("").to_string_lossy().into_owned());
        }
    }
    names.sort();
    names
}

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/proposals")
}

fn fixture_path(name: &str) -> PathBuf {
    let extension = if name == "complete-json" {
        "json"
    } else {
        "yaml"
    };
    fixtures_dir().join(format!("{name}.{extension}"))
}

pub fn fixture_text(name: &str) -> String {
    fs::read_to_string(fixture_path(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// A fixture as the reader of its form reads it.
pub fn read_fixture(name: &str) -> Result<Proposal, ReadError> {
    let text = fixture_text(name);
    if name == "complete-json" {
        Proposal::from_json(&text)
    } else {
        Proposal::from_yaml(&text)
    }
}

/// A fixture that has the shape of a proposal, valid or not.
pub fn fixture(name: &str) -> Proposal {
    read_fixture(name).unwrap_or_else(|error| panic!("{name}: {error}"))
}

pub fn complete() -> Proposal {
    Proposal::from_yaml(COMPLETE).expect("the document is a proposal")
}

pub fn complete_value() -> Value {
    serde_json::to_value(complete()).expect("a proposal is JSON")
}

/// `complete` with the value at `pointer` set, or added.
pub fn with(pointer: &str, value: Value) -> Value {
    let mut document = complete_value();
    let (parent, key) = pointer.rsplit_once('/').expect("a pointer");
    document
        .pointer_mut(parent)
        .and_then(Value::as_object_mut)
        .expect("a mapping of the document")
        .insert(key.to_owned(), value);
    document
}

/// The documents that together hold every field and every variant of the contract.
pub fn every_shape() -> Vec<Value> {
    let sample = json!({"total": 1, "sample": ["component:default/a"]});
    let mut full = with("/fault/scope", json!({"kind": "percent", "percent": 50}));
    full["team"] = json!("shop");
    full["origin"]["evidence"] = json!({
        "kind": "rank", "metric": "direct fan-in", "value": 6, "floor": 5, "topPercent": 5,
        "topRank": 1, "rank": 1, "population": 20, "ids": sample,
    });
    full["resolution"][3] = json!({
        "field": "workload.selector", "source": "inferred", "rule": "backstage-kubernetes/entity-name",
        "evidence": {
            "annotation": {"key": "k", "text": "t"},
            "reasoning": ["The entity declares no selector."],
            "pathCandidates": ["/health"],
        },
        "suggestion": "backstage.io/kubernetes-id=hub-selector",
    });
    full["workload"]
        .as_object_mut()
        .expect("a mapping")
        .remove("selector");
    let transit = with(
        "/origin/evidence",
        json!({
            "kind": "transit", "betweenness": "0.0123", "beforeNormalization": "16.0",
            "floor": 5, "topPercent": 5, "topRank": 1, "rank": 1, "population": 20,
            "fanIn": 4, "fanOut": 4,
        }),
    );
    let sharing = with(
        "/origin/evidence",
        json!({
            "kind": "sharing", "systems": sample, "owners": sample, "ids": sample,
            "provisionEdgeId": "e1",
        }),
    );
    vec![complete_value(), full, transit, sharing]
}

/// Every path of a document, as the reader writes it, with the JSON pointer to it.
fn paths(value: &Value, path: &str, pointer: &str, out: &mut Vec<(String, String)>) {
    out.push((path.to_owned(), pointer.to_owned()));
    match value {
        Value::Object(members) => {
            for (key, member) in members {
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                paths(member, &path, &format!("{pointer}/{key}"), out);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                paths(
                    item,
                    &format!("{path}[{index}]"),
                    &format!("{pointer}/{index}"),
                    out,
                );
            }
        }
        _ => {}
    }
}

pub fn paths_of(document: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    paths(document, "", "", &mut out);
    out
}

/// `COMPLETE` with its sections in the reverse order, a comment on every line and a value in
/// another quoting style.
pub fn commented_and_reordered() -> String {
    let mut sections: Vec<String> = Vec::new();
    for line in COMPLETE.lines() {
        if !line.starts_with([' ', '-']) {
            sections.push(String::new());
        }
        let section = sections
            .last_mut()
            .expect("the first line starts a section");
        section.push_str(line);
        section.push_str(" # a comment\n");
    }
    sections.reverse();
    let shuffled = sections.concat().replace("kind-test #", "'kind-test' #");
    assert_ne!(shuffled, COMPLETE);
    shuffled
}

/// SplitMix64, as the property tests of `target-core`: a fixed sequence per seed, and no
/// property-testing crate.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `bound`, which is small.
    pub fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % (bound as u64)).expect("below a usize")
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.below(last + 1));
        }
    }
}
