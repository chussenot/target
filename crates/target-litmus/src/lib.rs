//! The Litmus adapter: turns a complete proposal into the files somebody else applies
//! (`docs/explanation/architecture.md` §12.6): it judges whether a proposal can be exported, and
//! renders the package in memory. Writing the files is `target-cli`'s.
//!
//! It depends on the contract, `target-proposal`, and on nothing else of TARGET, nor on a
//! Kubernetes or Litmus client library
//! (`docs/explanation/decisions/0018-contract-and-adapter-crates.md`): `scripts/crate-deps.sh`
//! and `deny.toml` hold it. It does no IO, runs no async code and never reads the clock or the
//! environment.
//!
//! [`Exportable`] is the only way to a manifest, and refusing is how one is not made: what
//! renders cannot be reached by a proposal the export does not take.

mod engine;
mod exportable;
mod package;
mod probe_role;
mod refusal;
mod selector;

pub use engine::RenderError;
pub use exportable::{ExportConfiguration, Exportable};
pub use package::{Package, PackageFile};
pub use probe_role::ProbeRole;
pub use refusal::{Refusal, UnsupportedParameter};
pub use selector::SelectorForm;

/// The version of Litmus a package is for.
pub const LITMUS_VERSION: &str = "3.33.0";

/// The version of TARGET, as a package names it.
pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");
