//! The Litmus adapter: turns a complete proposal into a package of files that somebody else
//! applies (`docs/explanation/architecture.md` §12.6). Nothing of it is built yet.
//!
//! It depends on the contract, `target-proposal`, and on nothing else of TARGET, nor on a
//! Kubernetes or Litmus client library
//! (`docs/explanation/decisions/0018-contract-and-adapter-crates.md`): `scripts/crate-deps.sh`
//! and `deny.toml` hold it. It does no IO, runs no async code and never reads the clock.

// Nothing reads the contract yet, and the dependency is the point of the crate.
use target_proposal as _;
