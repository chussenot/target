//! The library behind the `target` binary: everything that touches the filesystem, the clock
//! or the network. `target-core` holds the model and the analysis and does none of that.
//! `main.rs` stays a thin shell over this crate, and the integration tests and the HTTP
//! service use it directly.

pub mod catalog;
pub mod cli;
pub mod draft;
pub mod ingest;
pub mod proposal;
pub mod render;
pub mod serve;
pub mod store;
