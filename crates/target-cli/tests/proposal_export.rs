//! `target proposal export`: the scenarios of the spec `litmus-export` that speak of the
//! command, its exit status and what is on the disk afterwards. What the files hold is tested
//! in `target-litmus`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ENVIRONMENTS: &str = "TARGET_ALLOWED_ENVIRONMENTS";

const PATHS: [&str; 4] = [
    "README.md",
    "manifests/chaosengine.yaml",
    "manifests/chaosexperiment-pod-delete.yaml",
    "package.json",
];

fn set() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/proposals")
        .canonicalize()
        .expect("the set exists")
}

fn path_of(name: &str) -> PathBuf {
    let extension = if name == "complete-json" {
        "json"
    } else {
        "yaml"
    };
    set().join(format!("{name}.{extension}"))
}

/// The working directory of one test, removed at its end.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "target-export-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("a new directory");
        Self(path)
    }

    /// The command in this directory, on a machine with no data directory, no cluster
    /// configuration and no list of environments.
    fn command(&self, file: &Path) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_target"));
        command
            .args(["proposal", "export"])
            .arg(file)
            .current_dir(&self.0)
            .env_clear()
            .env("HOME", self.0.join("none"));
        command
    }

    /// Exports a file to `out`, for an exporter who allows `kind-test`.
    fn export(&self, file: &Path) -> Output {
        self.command(file)
            .args("--to litmus -o out --allow-environment kind-test".split(' '))
            .output()
            .expect("the binary runs")
    }

    /// Every file and directory below this one, by path, sorted, with the bytes of the files.
    fn tree(&self) -> BTreeMap<String, Option<Vec<u8>>> {
        tree(&self.0)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn tree(root: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(directory).expect("a directory") {
            let path = entry.expect("an entry").path();
            let name = path.strip_prefix(root).expect("below").to_str();
            let name = name.expect("UTF-8").to_owned();
            if path.is_dir() {
                found.insert(name, None);
                directories.push(path);
            } else {
                found.insert(name, Some(fs::read(path).expect("a file")));
            }
        }
    }
    found
}

/// The files of a tree, without its directories.
fn files(tree: &BTreeMap<String, Option<Vec<u8>>>) -> Vec<&str> {
    let files = tree.iter().filter(|(_, bytes)| bytes.is_some());
    files.map(|(path, _)| path.as_str()).collect()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("UTF-8")
}

/// The command failed with the status 1 and one line, and left nothing in its directory.
fn assert_failed(scratch: &Scratch, output: &Output, texts: &[&str]) {
    let error = stderr(output);
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(output.stdout.is_empty());
    assert!(
        error.starts_with("error: proposal export failed, no package was written: "),
        "{error}"
    );
    assert_eq!(error.lines().count(), 1, "{error}");
    for text in texts {
        assert!(error.contains(text), "{error}");
    }
    assert_eq!(scratch.tree(), BTreeMap::new(), "something was written");
}

/// The fixture is refused with a reason id and these texts, and nothing is written.
fn assert_refused(name: &str, id: &str, texts: &[&str]) {
    let scratch = Scratch::new();
    let output = scratch.export(&path_of(name));
    assert_failed(&scratch, &output, &[&format!("written: {id}: ")]);
    assert_failed(&scratch, &output, texts);
}

// ---------------------------------------------------------------------------------------
// Export command and input, package files
// ---------------------------------------------------------------------------------------

#[test]
fn export_of_the_complete_fixture() {
    let scratch = Scratch::new();
    let output = scratch.export(&path_of("complete"));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    assert!(text.starts_with("package: out\nengine:  tgt-hub-selector-97126965a5-"));
    assert!(
        text.contains("TARGET applied and started nothing."),
        "{text}"
    );

    let tree = scratch.tree();
    let expected: Vec<String> = ["out", "out/manifests"]
        .map(ToOwned::to_owned)
        .into_iter()
        .chain(PATHS.map(|path| format!("out/{path}")))
        .collect();
    let mut found: Vec<&String> = tree.keys().collect();
    found.sort();
    let mut expected: Vec<&String> = expected.iter().collect();
    expected.sort();
    assert_eq!(found, expected);
}

/// `package.json` names the id and the digest `target proposal validate` prints.
#[test]
fn files_of_the_package() {
    let scratch = Scratch::new();
    scratch.export(&path_of("complete"));
    let read = |bytes: &[u8]| -> serde_json::Value { serde_json::from_slice(bytes).expect("JSON") };
    let manifest = read(&fs::read(scratch.0.join("out/package.json")).expect("written"));
    let output = Command::new(env!("CARGO_BIN_EXE_target"))
        .args(["proposal", "validate", "--format", "json"])
        .arg(path_of("complete"))
        .output()
        .expect("the binary runs");
    let report = read(&output.stdout);
    assert_eq!(manifest["proposalId"], report["id"]);
    assert_eq!(manifest["proposalDigest"], report["digest"]);
    assert_eq!(manifest["toolVersion"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn golden_package() {
    for (name, golden) in [
        ("complete", "complete"),
        ("complete-json", "complete"),
        ("complete-retitled", "complete-retitled"),
        ("markup-title", "markup-title"),
    ] {
        let scratch = Scratch::new();
        let output = scratch.export(&path_of(name));
        assert!(output.status.success(), "{}", stderr(&output));
        let exported = tree(&scratch.0.join("out"));
        assert_eq!(files(&exported), PATHS);
        let golden = tree(&set().join(golden).join("golden"));
        assert!(
            exported == golden,
            "{name} differs from its golden package: see crates/target-litmus/tests/golden.rs"
        );
    }
}

#[test]
fn two_exports() {
    let [first, second] = [(); 2].map(|()| {
        let scratch = Scratch::new();
        scratch.export(&path_of("complete"));
        scratch.tree()
    });
    assert_eq!(files(&first).len(), 4);
    assert_eq!(first, second);
}

#[test]
fn a_command_line_that_cannot_be_read() {
    for options in [
        // Another platform.
        "--to chaos-mesh -o out",
        "--to Litmus -o out",
        "-o out",
        "--to litmus",
        "--to litmus -o out --engine-state active",
        "--to litmus -o out --force",
    ] {
        let scratch = Scratch::new();
        let output = scratch
            .command(&path_of("complete"))
            .args(options.split(' '))
            .args(["--allow-environment", "kind-test"])
            .output()
            .expect("the binary runs");
        assert_eq!(output.status.code(), Some(2), "{options}");
        assert_eq!(scratch.tree(), BTreeMap::new(), "{options}");
    }
}

/// The options are these and no other: none sets the state of the engine, a forced
/// termination, the sequence, the ramp time, the randomness, the termination order or the
/// clean-up policy. The fields of the contract are the other half, tested in `target-litmus`.
#[test]
fn no_way_to_export_an_active_engine() {
    use clap::CommandFactory as _;
    let cli = target_cli::cli::Cli::command();
    let export = cli
        .find_subcommand("proposal")
        .and_then(|proposal| proposal.find_subcommand("export"))
        .expect("the command");
    let mut options: Vec<&str> = export.get_opts().filter_map(clap::Arg::get_long).collect();
    options.sort_unstable();
    assert_eq!(options, ["allow-environment", "output", "to"]);
    assert_eq!(export.get_positionals().count(), 1);
}

// ---------------------------------------------------------------------------------------
// The output directory
// ---------------------------------------------------------------------------------------

#[test]
fn output_directory_in_use() {
    let scratch = Scratch::new();
    fs::create_dir(scratch.0.join("out")).expect("created");
    fs::write(scratch.0.join("out/package.json"), "mine").expect("written");
    let before = scratch.tree();
    let output = scratch.export(&path_of("complete"));
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("out: is not empty"),
        "{}",
        stderr(&output)
    );
    assert_eq!(scratch.tree(), before);

    // A second export does not replace the first.
    let scratch = Scratch::new();
    assert!(scratch.export(&path_of("complete")).status.success());
    let before = scratch.tree();
    let output = scratch.export(&path_of("complete-retitled"));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(scratch.tree(), before);
}

#[test]
fn an_empty_output_directory_is_used() {
    let scratch = Scratch::new();
    fs::create_dir(scratch.0.join("out")).expect("created");
    let output = scratch.export(&path_of("complete"));
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(scratch.tree().len(), 6);
}

#[cfg(unix)]
#[test]
fn a_link_to_an_empty_directory_stays_a_link() {
    let scratch = Scratch::new();
    fs::create_dir(scratch.0.join("real")).expect("created");
    std::os::unix::fs::symlink("real", scratch.0.join("out")).expect("linked");
    let output = scratch.export(&path_of("complete"));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(scratch.0.join("out").is_symlink());
    assert_eq!(files(&tree(&scratch.0.join("real"))), PATHS);
}

#[test]
fn an_output_directory_that_cannot_be_used() {
    let scratch = Scratch::new();
    for (directory, why) in [
        (".", "is the working directory"),
        ("none/out", "is in a directory that does not exist"),
    ] {
        let output = scratch
            .command(&path_of("complete"))
            .args(["--to", "litmus", "--allow-environment", "kind-test", "-o"])
            .arg(directory)
            .output()
            .expect("the binary runs");
        assert_failed(&scratch, &output, &[why]);
    }
    fs::write(scratch.0.join("out"), "mine").expect("written");
    let output = scratch.export(&path_of("complete"));
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("out: is not a directory"));
    assert_eq!(scratch.tree()["out"].as_deref(), Some(&b"mine"[..]));
}

/// The process is ended by the system in the middle of a file, as by a power cut or a signal:
/// no directory has the name of the package, and the next export works.
#[cfg(unix)]
#[test]
fn an_interrupted_export_leaves_no_partial_package() {
    use std::os::unix::process::ExitStatusExt as _;
    const SIGXFSZ: i32 = 25;
    let scratch = Scratch::new();
    // Files of at most 2 or 4 KiB, by shell: less than the README, the first file written.
    let output = Command::new("sh")
        .args(["-c", "ulimit -c 0; ulimit -f 4; exec \"$@\"", "sh"])
        .arg(env!("CARGO_BIN_EXE_target"))
        .args(["proposal", "export"])
        .arg(path_of("complete"))
        .args("--to litmus -o out --allow-environment kind-test".split(' '))
        .current_dir(&scratch.0)
        .output()
        .expect("the shell runs");
    assert_eq!(output.status.signal(), Some(SIGXFSZ), "{output:?}");
    assert!(!scratch.0.join("out").exists());
    let left = scratch.tree();
    assert!(
        left.keys().all(|path| path.starts_with(".out.partial-")) && !left.is_empty(),
        "{:?}",
        left.keys()
    );

    assert!(scratch.export(&path_of("complete")).status.success());
    assert_eq!(files(&tree(&scratch.0.join("out"))), PATHS);
}

// ---------------------------------------------------------------------------------------
// Typed export refusals that write nothing
// ---------------------------------------------------------------------------------------

#[test]
fn incomplete_proposal() {
    assert_refused(
        "draft-as-generated",
        "incomplete",
        &[
            "`workload.environment`",
            "`workload.kind`",
            "`workload.serviceAccount`",
            "`validation.probes[0].url`",
        ],
    );
}

#[test]
fn one_inferred_field() {
    assert_refused("one-inferred", "incomplete", &["`workload.selector`"]);

    let text = fs::read_to_string(path_of("one-inferred")).expect("the fixture");
    let mut proposal = target_proposal::Proposal::from_yaml(&text).expect("valid");
    proposal.workload.selector = Some("app=hub-name".to_owned());
    for entry in &mut proposal.resolution {
        if entry.field == "workload.selector" {
            entry.source = target_proposal::Source::Supplied;
        }
    }
    let scratch = Scratch::new();
    let file = scratch.0.join("completed.yaml");
    fs::write(&file, proposal.to_yaml().expect("YAML")).expect("written");
    let output = scratch.export(&file);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(files(&tree(&scratch.0.join("out"))), PATHS);
}

#[test]
fn unsupported_fault() {
    assert_refused("fault-unknown", "unsupported-fault", &["`network-latency`"]);
}

#[test]
fn unsupported_parameter() {
    for (name, texts) in [
        ("selector-multi", ["match either requirement"]),
        ("selector-set-based", ["set-based"]),
        ("selector-not-equal", ["`key=value` only"]),
        ("selector-double-equal", ["`key=value` only"]),
        ("selector-empty-value", ["`key=value` only"]),
        ("kind-statefulset", ["`deployment` only"]),
        ("kind-daemonset", ["`deployment` only"]),
    ] {
        assert_refused(name, "unsupported-parameter", &texts);
    }
}

#[test]
fn version_mismatch() {
    assert_refused(
        "litmus-other-version",
        "litmus-version-mismatch",
        &["3.32.0", "3.33.0"],
    );
}

#[test]
fn invalid_file() {
    assert_refused(
        "invalid/unknown-field",
        "invalid",
        &["`workload.replicas` is not a field"],
    );
}

/// A file that gives no document: `invalid` when it was read, and no reason id when it was not.
#[test]
fn a_file_that_is_not_a_document() {
    let scratch = Scratch::new();
    let inputs = Scratch::new();
    for (name, bytes, why) in [
        ("open.yaml", &b"id: ["[..], "written: invalid: "),
        ("large.yaml", &[b'#'; 262_145], "written: invalid: "),
        ("bytes.yaml", &[0xff, 0xfe], "not UTF-8"),
    ] {
        let file = inputs.0.join(name);
        fs::write(&file, bytes).expect("written");
        assert_failed(&scratch, &scratch.export(&file), &[why]);
    }
    let none = inputs.0.join("none.yaml");
    assert_failed(&scratch, &scratch.export(&none), &["cannot be read"]);
}

/// Every file of the set is a package or a refusal that writes nothing and prints no secret.
#[test]
fn every_file_of_the_set() {
    let mut exported = Vec::new();
    for directory in [set(), set().join("invalid")] {
        for entry in fs::read_dir(directory).expect("the set") {
            let path = entry.expect("an entry").path();
            if !path
                .extension()
                .is_some_and(|kind| kind == "yaml" || kind == "json")
            {
                continue;
            }
            let scratch = Scratch::new();
            let output = scratch.export(&path);
            if output.status.success() {
                let name = path.file_stem().and_then(|name| name.to_str());
                exported.push(name.expect("UTF-8").to_owned());
            } else {
                assert_failed(&scratch, &output, &[]);
                let error = stderr(&output);
                assert!(!error.contains("not-a-real-token") && !error.contains("://"));
            }
        }
    }
    exported.sort();
    assert_eq!(
        exported,
        [
            "complete",
            "complete-json",
            "complete-retitled",
            "markup-title",
            "two-probes"
        ]
    );
}

// ---------------------------------------------------------------------------------------
// Two environment allow-lists
// ---------------------------------------------------------------------------------------

/// Exports `complete` with these flags and this value of the variable.
fn with_lists(flags: &[&str], variable: Option<&str>) -> (Scratch, Output) {
    let scratch = Scratch::new();
    let mut command = scratch.command(&path_of("complete"));
    command.args(["--to", "litmus", "-o", "out"]);
    for name in flags {
        command.args(["--allow-environment", name]);
    }
    if let Some(value) = variable {
        command.env(ENVIRONMENTS, value);
    }
    let output = command.output().expect("the binary runs");
    (scratch, output)
}

#[test]
fn default_list_is_empty() {
    for variable in [None, Some(""), Some(",")] {
        let (scratch, output) = with_lists(&[], variable);
        assert_failed(
            &scratch,
            &output,
            &["environment-not-allowed: ", "`kind-test`", "is empty"],
        );
    }
}

#[test]
fn environment_off_the_list() {
    for (flags, variable) in [
        (&["staging"][..], None),
        (&[], Some("staging")),
        // The flag replaces the variable.
        (&["staging"], Some("kind-test")),
        // A flag is one name, and no space is taken off a name.
        (&["staging,kind-test"], None),
        (&[], Some("staging, kind-test")),
        (&[], Some("KIND-TEST")),
    ] {
        let (scratch, output) = with_lists(flags, variable);
        assert_failed(
            &scratch,
            &output,
            &["environment-not-allowed: ", "`kind-test`", "does not hold"],
        );
    }
}

#[test]
fn environment_on_the_list() {
    for (flags, variable) in [
        (&["kind-test"][..], None),
        (&["staging", "kind-test"], None),
        (&["kind-test"], Some("staging")),
        (&[], Some("kind-test")),
        (&[], Some("staging,kind-test")),
    ] {
        let (scratch, output) = with_lists(flags, variable);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(files(&tree(&scratch.0.join("out"))), PATHS);
    }
}
