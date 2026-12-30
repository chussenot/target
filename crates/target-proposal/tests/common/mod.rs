//! What the tests of this crate share: `complete`, documents that differ from it, and random
//! numbers for the property tests.

// Each test binary uses its own part of this module.
#![allow(dead_code)]

use serde_json::Value;
use target_proposal::Proposal;

/// The proposal the design of the change calls `complete`, in the form the YAML writer gives
/// it.
pub const COMPLETE: &str = include_str!("../documents/complete.yaml");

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
