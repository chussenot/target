//! The id of a proposal, which names the question it asks, and its digest, which is its
//! version (`docs/explanation/decisions/0021-lifecycle-computed-id-and-digest.md`).

use crate::canonical_json::{CanonicalJsonError, sha256_hex, to_canonical_json, write_string};
use crate::contract::{FaultKind, HypothesisKind, LabelId, Proposal};

/// The most characters of the target's name an id holds.
const MAX_SLUG: usize = 20;

/// The hexadecimal characters of the hash an id holds.
const HASH_CHARACTERS: usize = 10;

/// The id of the question "does this target, which carries this label, stand this fault as the
/// hypothesis says": `tgt-<slug of the target's name>-<10 hexadecimal characters>`.
///
/// It is a DNS-1123 label of at most 35 characters, whatever the ref, and follows from the
/// four values alone: no snapshot, threshold, evidence or environment changes it.
#[must_use]
pub fn proposal_id(
    target_ref: &str,
    label: LabelId,
    hypothesis: HypothesisKind,
    fault: FaultKind,
) -> String {
    // The canonical JSON of the four values: the keys are in the order it asks for.
    let members = [
        ("fault", fault_name(fault)),
        ("hypothesis", hypothesis_name(hypothesis)),
        ("label", label_name(label)),
        ("target", target_ref),
    ];
    let mut key = Vec::new();
    for (index, (name, value)) in members.into_iter().enumerate() {
        key.push(if index == 0 { b'{' } else { b',' });
        write_string(name, &mut key);
        key.push(b':');
        write_string(value, &mut key);
    }
    key.push(b'}');

    let mut hash = sha256_hex(&key);
    hash.truncate(HASH_CHARACTERS);
    match slug(target_ref) {
        slug if slug.is_empty() => format!("tgt-{hash}"),
        slug => format!("tgt-{slug}-{hash}"),
    }
}

/// The name of a ref as a DNS label shows it: every character outside `[a-z0-9]` is a `-`, a
/// run of them is one, and at most [`MAX_SLUG`] characters are kept, with no `-` at an end.
fn slug(target_ref: &str) -> String {
    let name = target_ref
        .rsplit_once('/')
        .map_or(target_ref, |(_, name)| name);
    let mut slug = String::new();
    for character in name.chars() {
        if character.is_ascii_lowercase() || character.is_ascii_digit() {
            slug.push(character);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    // One byte to a character: the cut is never inside one.
    slug.truncate(MAX_SLUG);
    slug.trim_matches('-').to_owned()
}

/// The names of the contract, as a document writes them.
const fn label_name(label: LabelId) -> &'static str {
    match label {
        LabelId::FanInHub => "fan-in-hub",
        LabelId::PotentialSpof => "potential-spof",
        LabelId::SharedApi => "shared-api",
        LabelId::TransitPoint => "transit-point",
    }
}

const fn hypothesis_name(hypothesis: HypothesisKind) -> &'static str {
    match hypothesis {
        HypothesisKind::ReplicaTolerance => "replica-tolerance",
    }
}

const fn fault_name(fault: FaultKind) -> &'static str {
    match fault {
        FaultKind::PodDelete => "pod-delete",
    }
}

impl Proposal {
    /// The id that follows from the origin, the hypothesis and the fault of the proposal: what
    /// [`Proposal::id`] must be.
    #[must_use]
    pub fn expected_id(&self) -> String {
        proposal_id(
            &self.origin.target_ref,
            self.origin.label_id,
            self.hypothesis.kind,
            self.fault.kind,
        )
    }

    /// The version of the proposal: the SHA-256, in lower-case hexadecimal, of the canonical
    /// JSON of the whole document. The document never holds it.
    ///
    /// # Errors
    ///
    /// Fails when a count is beyond 2^53 - 1, which no proposal that was read holds.
    pub fn digest(&self) -> Result<String, CanonicalJsonError> {
        Ok(sha256_hex(&to_canonical_json(self)?))
    }
}
