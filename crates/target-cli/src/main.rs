//! The `target` binary. Everything is in the library: see `target_cli::cli`.

use std::process::ExitCode;

fn main() -> ExitCode {
    target_cli::cli::main()
}
