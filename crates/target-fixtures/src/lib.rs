//! Development support for TARGET's tests and benchmark. Nothing here is linked into the
//! `target` binary: `target-cli` names this crate under `[dev-dependencies]` only.
//!
//! [`generated_large`] is the seeded generator of the `generated-large` fixture
//! (`fixtures/README.md`, brief §11). [`generated_dense`] is the harder catalog of the
//! benchmark: as many entities, every declaration a dependency, and one large cycle.

pub mod generated_dense;
pub mod generated_large;
