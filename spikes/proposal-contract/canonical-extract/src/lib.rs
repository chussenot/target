//! Extra question: does `target-core::canonical_json` stand alone?
//!
//! The module is compiled here from the production files, unchanged, by path: no copy. If
//! this crate builds and the module's own tests pass, the module needs serde, serde_json and
//! thiserror and nothing else of target-core.

#[path = "../../../../crates/target-core/src/canonical_json/mod.rs"]
pub mod canonical_json;

use sha2::{Digest, Sha256};

/// `target_core::model::sha256_hex`, copied: 9 lines, private there today.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}
