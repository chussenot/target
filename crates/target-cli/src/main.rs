//! The `target` binary.

use clap::Parser;

/// Backstage topology and structural resilience intelligence. Read-only: TARGET reads a
/// catalog and writes only its own snapshot files.
#[derive(Debug, Parser)]
#[command(name = "target", version = target_core::TOOL_VERSION, about)]
struct Cli {}

fn main() {
    Cli::parse();
}
