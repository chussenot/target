//! Development support for TARGET's tests and benchmark. Nothing here is linked into the
//! `target` binary: `target-cli` names this crate under `[dev-dependencies]` only.
//!
//! [`generated_large`] is the seeded generator of the `generated-large` fixture
//! (`fixtures/README.md`, brief §11).

pub mod generated_large;
