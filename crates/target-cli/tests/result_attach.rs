//! `target result attach`: the scenarios of the spec `execution-results` that speak of the
//! command, its exit status and what is on the disk afterwards. What a result holds is tested in
//! `target-litmus`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;

/// The files that give a result, with the proposal it is of.
const ATTACHABLE: [(&str, &str); 14] = [
    ("error", "complete"),
    ("extra-probe", "complete"),
    ("fail-error", "complete"),
    ("fail-hypothesis", "complete"),
    ("fail-probes-passed", "complete"),
    ("pass", "complete"),
    ("stopped-error", "complete"),
    ("stopped-hypothesis", "complete"),
    ("stopped-hypothesis-retitled", "complete-retitled"),
    ("stopped-no-target", "complete"),
    ("stopped-outside", "complete"),
    ("stopped-precondition", "complete"),
    ("stopped-second-precondition", "two-probes"),
    ("verdict-unknown", "complete"),
];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .canonicalize()
        .expect("the fixtures exist")
}

fn exported(name: &str) -> PathBuf {
    fixtures().join("litmus").join(format!("{name}.yaml"))
}

/// A proposals directory of one test, removed at its end.
struct Scratch(PathBuf);

impl Scratch {
    /// A directory that holds these proposals.
    fn with(proposals: &[&str]) -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "target-attach-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("a new directory");
        for name in proposals {
            let file = format!("{name}.yaml");
            fs::copy(fixtures().join("proposals").join(&file), path.join(&file)).expect("copied");
        }
        Self(path)
    }

    /// `target result attach <proposal> --from <file>`, on a machine with no data directory and
    /// no cluster configuration.
    fn command(&self, proposal: &str, from: &Path) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_target"));
        command
            .args(["result", "attach"])
            .arg(format!("{proposal}.yaml"))
            .arg("--from")
            .arg(from)
            .current_dir(&self.0)
            .env_clear()
            .env("HOME", self.0.join("none"));
        command
    }

    fn attach(&self, proposal: &str, name: &str) -> Output {
        run(&mut self.command(proposal, &exported(name)))
    }

    /// Every entry of the directory with its bytes.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        fs::read_dir(&self.0)
            .expect("the directory")
            .map(|entry| {
                let path = entry.expect("an entry").path();
                let name = path.file_name().expect("a name").to_string_lossy();
                (name.into_owned(), fs::read(&path).expect("a file"))
            })
            .collect()
    }

    /// The names of the result files.
    fn results(&self) -> Vec<String> {
        let files = self.files().into_keys();
        files
            .filter(|name| name.ends_with(".result.yaml"))
            .collect()
    }

    fn modified(&self) -> BTreeMap<String, SystemTime> {
        self.files()
            .into_keys()
            .map(|name| {
                let metadata = fs::metadata(self.0.join(&name)).expect("a file");
                (name, metadata.modified().expect("a time"))
            })
            .collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(command: &mut Command) -> Output {
    command.output().expect("the binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("UTF-8")
}

fn assert_attached(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    assert_eq!(stderr(output), "");
}

/// The command failed with the status 1 and one line, and the directory is what it was.
fn assert_refused(output: &Output, texts: &[&str]) {
    let error = stderr(output);
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert_eq!(stdout(output), "");
    assert!(
        error.starts_with("error: result attach failed, nothing was written: "),
        "{error}"
    );
    assert_eq!(error.lines().count(), 1, "{error}");
    for text in texts {
        assert!(error.contains(text), "{text}: {error}");
    }
}

// Result attach command

#[test]
fn attach_a_passed_run() {
    let scratch = Scratch::with(&["complete"]);
    let before = scratch.files();
    let modified = scratch.modified();
    let output = scratch.attach("complete", "pass");
    assert_attached(&output);
    let after = scratch.files();
    assert_eq!(after.len(), 2);
    assert_eq!(after["complete.yaml"], before["complete.yaml"]);
    assert_eq!(
        scratch.modified()["complete.yaml"],
        modified["complete.yaml"]
    );
    let text = stdout(&output);
    assert!(text.starts_with("attached: "), "{text}");
    assert!(text.contains(&scratch.results()[0]), "{text}");
    assert!(text.contains("reading: supports\n"), "{text}");
    assert!(text.contains("time of the run: not known\n"), "{text}");
    assert!(text.contains("observed once, in one environment"), "{text}");
    let workload = "Litmus selected: deployment hub-selector\n";
    assert!(text.contains(workload), "{text}");
    assert!(text.contains("A person has to check"), "{text}");
}

#[test]
fn attach_twice() {
    let scratch = Scratch::with(&["complete"]);
    assert_attached(&scratch.attach("complete", "pass"));
    let before = (scratch.files(), scratch.modified());
    let output = scratch.attach("complete", "pass");
    assert_attached(&output);
    assert!(stdout(&output).starts_with("already attached: "));
    assert_eq!((scratch.files(), scratch.modified()), before);
}

/// The command holds to the golden files, name and bytes, and writes one file.
#[test]
fn golden_results() {
    for (name, proposal) in ATTACHABLE {
        let scratch = Scratch::with(&[proposal]);
        assert_attached(&scratch.attach(proposal, name));
        let golden = fs::read_dir(fixtures().join("litmus/results").join(name))
            .expect("golden")
            .map(|entry| entry.expect("an entry").path())
            .collect::<Vec<_>>();
        let [golden] = golden.as_slice() else {
            panic!("{name} has one golden file");
        };
        let file = golden.file_name().and_then(|name| name.to_str());
        let file = file.expect("UTF-8");
        assert_eq!(scratch.results(), [file], "{name}");
        assert!(
            scratch.files()[file] == fs::read(golden).expect("golden"),
            "{name} differs from its golden file: see crates/target-litmus/tests/run.rs"
        );
        assert_eq!(scratch.files().len(), 2, "{name}");
    }
}

/// The result stands beside the proposal, wherever the command runs.
#[test]
fn the_result_is_beside_the_proposal() {
    let scratch = Scratch::with(&["complete"]);
    let elsewhere = Scratch::with(&[]);
    let proposal = scratch.0.join("complete");
    let proposal = proposal.to_str().expect("UTF-8");
    assert_attached(&elsewhere.attach(proposal, "pass"));
    assert_eq!(scratch.results().len(), 1);
    assert!(elsewhere.files().is_empty());
}

/// A file with the name of the result that holds something else is never replaced.
#[test]
fn a_file_that_has_the_name_is_kept() {
    let scratch = Scratch::with(&["complete"]);
    assert_attached(&scratch.attach("complete", "pass"));
    let path = scratch.0.join(&scratch.results()[0]);
    fs::write(&path, "mine").expect("written");
    let before = scratch.files();
    let output = scratch.attach("complete", "pass");
    assert_refused(&output, &["left as it is"]);
    assert_eq!(scratch.files(), before);

    // A link that leads nowhere has the name too.
    #[cfg(unix)]
    {
        fs::remove_file(&path).expect("removed");
        std::os::unix::fs::symlink("nowhere", &path).expect("a link");
        assert_refused(&scratch.attach("complete", "pass"), &["left as it is"]);
        assert!(!scratch.0.join("nowhere").exists());
        fs::remove_file(&path).expect("removed");
    }
}

/// Every refusal: the status is 1, one line says why, and the directory is what it was.
#[test]
fn a_refusal_writes_nothing() {
    let engine = fixtures().join("proposals/complete/golden/manifests/chaosengine.yaml");
    let binding = "tgt-hub-selector-97126965a5-8d8cabb09eef";
    for (proposal, from, texts) in [
        (
            "complete",
            exported("other-engine"),
            &[
                "another proposal",
                "tgt-hub-name-a041c74ddf-e1090d9c8626",
                binding,
            ][..],
        ),
        (
            "complete-retitled",
            exported("pass"),
            &["another version of this proposal", binding, "5dbba65157f5"],
        ),
        (
            "complete",
            exported("awaited"),
            &["the run is not finished"],
        ),
        ("complete", engine, &["the file is not a ChaosResult"]),
        (
            "complete",
            exported("absent"),
            &["absent.yaml", "cannot be read"],
        ),
        ("broken", exported("pass"), &["the proposal: "]),
        ("absent", exported("pass"), &["the proposal: "]),
        ("wrong-id", exported("pass"), &["the proposal: ", "`id`"]),
    ] {
        let scratch = Scratch::with(&["complete", "complete-retitled"]);
        fs::write(scratch.0.join("broken.yaml"), "a: [").expect("written");
        fs::copy(
            fixtures().join("proposals/invalid/wrong-id.yaml"),
            scratch.0.join("wrong-id.yaml"),
        )
        .expect("copied");
        let before = scratch.files();
        assert_refused(&run(&mut scratch.command(proposal, &from)), texts);
        assert_eq!(scratch.files(), before);
    }
}

#[test]
fn result_of_another_proposal() {
    let scratch = Scratch::with(&["complete"]);
    let output = scratch.attach("complete", "other-engine");
    assert_refused(&output, &["another proposal"]);
    assert_eq!(scratch.files().len(), 1);
}

#[test]
fn stopped_result_without_labels() {
    let scratch = Scratch::with(&["complete"]);
    assert_attached(&scratch.attach("complete", "stopped-outside"));
    assert_eq!(scratch.results().len(), 1);
}

/// A file too large is refused before it is parsed, whichever of the three it is.
#[test]
fn a_file_that_is_too_large_is_refused() {
    let scratch = Scratch::with(&["complete"]);
    let large = scratch.0.join("large.yaml");
    fs::write(&large, "#".repeat(300_000)).expect("written");
    let texts = &["300000 bytes"];
    assert_refused(&run(&mut scratch.command("complete", &large)), texts);
    assert_refused(&scratch.attach("large", "pass"), texts);
    let mut command = scratch.command("complete", &exported("pass"));
    assert_refused(&run(command.arg("--engine").arg(&large)), texts);
    assert!(scratch.results().is_empty());
}

/// A result nobody could read back is not written.
#[test]
fn a_result_too_large_to_be_read_is_refused() {
    let scratch = Scratch::with(&["complete"]);
    // Two bytes each in a JSON file, more in the result, where the YAML writer escapes them.
    let text = fs::read_to_string(exported("pass")).expect("a file");
    let mut document = target_proposal::untrusted_yaml(&text).expect("YAML");
    document["status"]["probeStatuses"][0]["status"]["description"] =
        "\u{9b}".repeat(110_000).into();
    let from = scratch.0.join("long.json");
    fs::write(&from, document.to_string()).expect("written");
    let output = run(&mut scratch.command("complete", &from));
    assert_refused(&output, &["the result would have"]);
    assert!(scratch.results().is_empty());
}

// Time of the run from the engine or not known

#[test]
fn with_the_engine_file() {
    let scratch = Scratch::with(&["complete"]);
    let mut command = scratch.command("complete", &exported("pass"));
    let output = run(command.arg("--engine").arg(exported("engine-complete")));
    assert_attached(&output);
    assert!(
        stdout(&output).contains("time of the run: 2026-12-30T21:45:22Z, from the ChaosEngine\n")
    );
    let text = scratch.files()[&scratch.results()[0]].clone();
    let text = String::from_utf8(text).expect("UTF-8");
    assert!(
        text.contains("time:\n  kind: chaosEngine\n  at: \"2026-12-30T21:45:22Z\"\n"),
        "{text}"
    );
}

/// Two days are two runs of the command: it has no clock to read. The files of the directory
/// are given another date between the two.
#[test]
fn without_the_engine_file() {
    let first = Scratch::with(&["complete"]);
    let second = Scratch::with(&["complete"]);
    let old = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    fs::File::open(second.0.join("complete.yaml"))
        .and_then(|file| file.set_modified(old))
        .expect("another date");
    for scratch in [&first, &second] {
        let output = scratch.attach("complete", "pass");
        assert_attached(&output);
        assert!(stdout(&output).contains("not known"));
    }
    assert_eq!(first.files(), second.files());
}

/// The sources of the command read no clock, no environment and no network.
#[test]
fn no_clock_is_read() {
    let sources = [
        include_str!("../src/proposal/attach.rs"),
        include_str!("../src/proposal/staging.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("code"),
        include_str!("../../target-litmus/src/run/mod.rs"),
        include_str!("../../target-litmus/src/run/exported.rs"),
        include_str!("../../target-litmus/src/run/reading.rs"),
        include_str!("../../target-proposal/src/result.rs"),
    ];
    for source in sources {
        for never in [
            "SystemTime",
            "Instant",
            "Clock",
            "std::env",
            "std::net",
            "reqwest",
        ] {
            assert!(!source.contains(never), "{never}");
        }
    }
}

// Deterministic attachment

#[test]
fn two_machines() {
    let first = Scratch::with(&["complete"]);
    let second = Scratch::with(&["complete"]);
    assert_attached(&first.attach("complete", "stopped-hypothesis"));
    let mut elsewhere = second.command("complete", &exported("stopped-hypothesis"));
    elsewhere.env("TZ", "Pacific/Auckland").env("LANG", "fr_FR");
    assert_attached(&run(&mut elsewhere));
    assert_eq!(first.results().len(), 1);
    assert_eq!(first.files(), second.files());
}

#[test]
fn two_runs_of_one_proposal() {
    let scratch = Scratch::with(&["complete"]);
    assert_attached(&scratch.attach("complete", "stopped-precondition"));
    let first = scratch.files();
    assert_attached(&scratch.attach("complete", "pass"));
    let both = scratch.files();
    assert_eq!(scratch.results().len(), 2);
    for (name, bytes) in first {
        assert_eq!(both[&name], bytes, "{name}");
    }
}

// Wording of results

#[test]
fn forbidden_words() {
    let mut texts = Vec::new();
    for (name, proposal) in ATTACHABLE {
        let scratch = Scratch::with(&[proposal]);
        texts.push(stdout(&scratch.attach(proposal, name)));
    }
    let scratch = Scratch::with(&["complete", "complete-retitled"]);
    for (name, proposal) in [
        ("awaited", "complete"),
        ("other-engine", "complete"),
        ("pass", "complete-retitled"),
    ] {
        texts.push(stderr(&scratch.attach(proposal, name)));
    }
    let help = Command::new(env!("CARGO_BIN_EXE_target"))
        .args(["result", "attach", "--help"])
        .output()
        .expect("the binary runs");
    texts.push(stdout(&help));
    for text in texts {
        let lower = text.to_lowercase();
        for never in [
            "prove",
            "proof",
            "confirm",
            "redundan",
            "alternative",
            "fallback",
            "spof",
            "approv",
        ] {
            assert!(!lower.contains(never), "{never}: {text}");
        }
        assert!(!text.contains("://"), "{text}");
    }
}
