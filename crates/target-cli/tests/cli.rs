//! The binary, run as a user runs it.

use std::process::Command;

#[test]
fn version_prints_the_tool_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_target"))
        .arg("--version")
        .output()
        .expect("the binary runs");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("target {}\n", env!("CARGO_PKG_VERSION"))
    );
}
