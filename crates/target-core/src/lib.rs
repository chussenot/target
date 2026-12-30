//! TARGET's model and analysis.
//!
//! This crate does no IO, runs no async code and never reads the clock: the same input gives
//! the same output, byte for byte. Reading catalogs and files, serving HTTP and telling the
//! time belong to `target-cli`. `clippy.toml` in this crate enforces the boundary.

/// The version of the tool, recorded in every snapshot's metadata and printed in every output.
pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod analysis;
pub mod apidef;
pub mod config;
pub mod coverage;
pub mod diff;
pub mod document;
pub mod dossier;
pub mod dto;
pub mod graph;
pub mod metrics;
pub mod model;
pub mod normalize;
pub mod projection;
pub mod proposal;
pub mod targets;
pub mod whatif;

/// Canonical JSON and SHA-256: what a snapshot id is made of. The contract crate owns them,
/// since a proposal's digest needs them without the graph
/// (`docs/explanation/decisions/0018-contract-and-adapter-crates.md`). A change there can move
/// every snapshot id: the known-answer tests of [`model`] and the fixtures hold it.
pub use target_proposal::canonical_json;
