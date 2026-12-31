//! `target completions <shell>`: the completion script of the whole command line, printed
//! on standard output for bash, zsh and fish.

use std::io::Write;
use std::process::{Command, Stdio};

const SHELLS: [&str; 3] = ["bash", "zsh", "fish"];
const COMMANDS: [&str; 15] = [
    "ingest",
    "coverage",
    "targets",
    "whatif",
    "dossier",
    "diff",
    "proposal",
    "validate",
    "export",
    "draft",
    "status",
    "result",
    "attach",
    "serve",
    "completions",
];

fn script(shell: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_target"))
        .args(["completions", shell])
        .output()
        .expect("the binary runs");
    assert!(output.status.success(), "completions {shell} fails");
    assert!(
        output.stderr.is_empty(),
        "completions {shell} writes to standard error"
    );
    String::from_utf8(output.stdout).expect("the script is UTF-8")
}

#[test]
fn every_shell_gets_a_script_that_names_every_command() {
    for shell in SHELLS {
        let script = script(shell);
        for command in COMMANDS {
            assert!(
                script.contains(command),
                "the {shell} script does not name {command}"
            );
        }
    }
}

/// An option of a subcommand and the values of an enumerated option are completed too.
#[test]
fn the_scripts_hold_the_options_and_their_values() {
    for shell in SHELLS {
        let script = script(shell);
        for word in [
            "--data-dir",
            "--recompute-betweenness",
            "--format",
            "json",
            "table",
            "md",
        ] {
            // fish declares a long option by its name alone: `-l data-dir`.
            let word = if shell == "fish" {
                word.trim_start_matches("--")
            } else {
                word
            };
            assert!(
                script.contains(word),
                "the {shell} script does not hold {word}"
            );
        }
    }
}

/// The shell is an argument, not an option: every script offers its three values. bash
/// and fish list them on one line; zsh describes each on a line of its own.
#[test]
fn the_scripts_complete_the_shell_argument_itself() {
    for shell in ["bash", "fish"] {
        let script = script(shell);
        let offered = script.lines().any(|line| line.contains("bash zsh fish"));
        assert!(
            offered,
            "the {shell} script does not offer bash, zsh and fish"
        );
    }
    let zsh = script("zsh");
    for value in ["bash\\:", "zsh\\:", "fish\\:"] {
        assert!(zsh.contains(value), "the zsh script does not offer {value}");
    }
}

#[test]
fn the_same_script_is_printed_twice() {
    for shell in SHELLS {
        assert_eq!(
            script(shell),
            script(shell),
            "the {shell} script changes between runs"
        );
    }
}

/// The script needs no snapshot, no data directory and no token.
#[test]
fn no_data_directory_is_read_or_created() {
    let directory = std::env::temp_dir().join(format!("target-completions-{}", std::process::id()));
    let output = Command::new(env!("CARGO_BIN_EXE_target"))
        .args(["completions", "bash"])
        .env("TARGET_DATA_DIR", &directory)
        .output()
        .expect("the binary runs");
    assert!(output.status.success());
    assert!(
        !directory.exists(),
        "completions created the data directory"
    );
}

#[test]
fn an_unknown_shell_is_refused_with_the_known_ones() {
    let output = Command::new(env!("CARGO_BIN_EXE_target"))
        .args(["completions", "tcsh"])
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8_lossy(&output.stderr);
    for shell in SHELLS {
        assert!(message.contains(shell), "the refusal does not name {shell}");
    }
}

/// Each script is read by its own shell without a syntax error. A shell that is not
/// installed is skipped: bash is always there, so the test never passes on nothing.
#[test]
fn each_script_parses_in_its_shell() {
    let mut parsed = 0;
    for (shell, flag) in [("bash", "-n"), ("zsh", "-n"), ("fish", "--no-execute")] {
        let Ok(mut child) = Command::new(shell)
            .arg(flag)
            .arg("/dev/stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
        else {
            continue;
        };
        child
            .stdin
            .take()
            .expect("standard input is piped")
            .write_all(script(shell).as_bytes())
            .expect("the shell reads the script");
        let output = child.wait_with_output().expect("the shell ends");
        assert!(
            output.status.success(),
            "{shell} refuses its script: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        parsed += 1;
    }
    assert!(parsed >= 1, "no shell was found, not even bash");
}
