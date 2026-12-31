//! The reader of a proposals directory: the scenarios of "Stored proposals directory" of
//! `experiment-proposal-contract`. The command and the routes that use it are tested on their own.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use target_cli::proposal::directory::{
    MAX_CONTENT_BYTES, MAX_FILES, MAX_LEFT_LISTED, StoredProposals, read_directory,
};
use target_proposal::{Completeness, Reading};

const ID: &str = "tgt-hub-selector-97126965a5";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn stored(name: &str) -> PathBuf {
    fixtures().join("directories").join(name)
}

fn read(directory: &Path) -> StoredProposals {
    read_directory(directory).expect("the directory is read")
}

/// A directory of one test, removed at its end.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "target-directory-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("a new directory");
        Self(path)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).expect("written");
    }

    /// A copy of a proposal of the set, under a name.
    fn proposal(&self, name: &str, source: &str) {
        let source = fixtures().join("proposals").join(source);
        fs::copy(source, self.0.join(name)).expect("copied");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The one reason a file was not read.
fn reason<'a>(found: &'a StoredProposals, file: &str) -> &'a str {
    let unread = found.unread.iter().find(|unread| unread.file == file);
    let reasons = &unread.unwrap_or_else(|| panic!("{file} is listed")).reasons;
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    &reasons[0].message
}

fn files_of(found: &StoredProposals) -> Vec<&str> {
    found.proposals.iter().map(|p| p.file.as_str()).collect()
}

/// Every file of a directory with its bytes and the time it was changed.
fn state(directory: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    fs::read_dir(directory)
        .expect("the directory")
        .map(|entry| {
            let path = entry.expect("an entry").path();
            let modified = fs::metadata(&path).and_then(|metadata| metadata.modified());
            let bytes = fs::read(&path).expect("a file");
            (path, (bytes, modified.expect("a time")))
        })
        .collect()
}

#[test]
fn directory_with_a_broken_file() {
    let found = read(&stored("stored"));
    let files: Vec<_> = found
        .proposals
        .iter()
        .map(|p| (p.file.as_str(), p.completeness == Completeness::Complete))
        .collect();
    assert_eq!(files.len(), 2);
    assert!(files.contains(&("complete.yaml", true)));
    assert!(files.contains(&("one-inferred.yaml", false)));
    assert!(found.proposals.is_sorted_by_key(|p| p.proposal.id.clone()));
    assert!(found.duplicates.is_empty());

    assert_eq!(found.unread.len(), 1);
    assert!(reason(&found, "broken.yaml").contains("not valid YAML"));

    let complete = &found.proposals[usize::from(files[0].0 != "complete.yaml")];
    assert_eq!(complete.proposal.id, ID);
    let results: Vec<_> = found
        .results
        .iter()
        .map(|stored| {
            let result = &stored.result;
            assert_eq!(result.proposal_id, ID);
            (result.reading, result.proposal_digest == complete.digest)
        })
        .collect();
    assert_eq!(
        results,
        // In the order of the file names, which follow from the content.
        [(Reading::Contradicts, false), (Reading::Supports, true)]
    );
}

#[test]
fn two_files_one_id() {
    let found = read(&stored("stored-duplicate"));
    assert!(found.proposals.is_empty());
    assert_eq!(found.duplicates.len(), 1);
    assert_eq!(found.duplicates[0].id, ID);
    assert_eq!(
        found.duplicates[0].files,
        ["complete-retitled.yaml", "complete.yaml"]
    );
    assert!(found.unread.is_empty());
}

#[test]
fn oversized_file() {
    let scratch = Scratch::new();
    scratch.proposal("complete.yaml", "complete.yaml");
    // Not YAML either: a file that was parsed would say so.
    scratch.write("large.yaml", &"[".repeat(300_000));
    scratch.write(&format!("{ID}.0.result.yaml"), &"[".repeat(300_000));
    let found = read(&scratch.0);
    assert_eq!(files_of(&found), ["complete.yaml"]);
    assert_eq!(found.unread.len(), 2);
    for unread in &found.unread {
        let reason = reason(&found, &unread.file);
        assert!(reason.contains("300000 bytes"), "{reason}");
    }
}

/// The half of the scenario the reader answers for: the command and the service have theirs.
#[test]
fn directory_left_as_it_was() {
    for name in ["stored", "stored-duplicate"] {
        let before = state(&stored(name));
        let first = read(&stored(name));
        assert_eq!(first, read(&stored(name)));
        assert_eq!(state(&stored(name)), before);
    }
}

/// The reader opens no file for writing: nothing in its source can.
#[test]
fn the_reader_has_no_way_to_write() {
    let source = include_str!("../src/proposal/directory.rs");
    for never in [
        "write(",
        "create",
        "OpenOptions",
        "remove",
        "rename",
        "set_",
        "copy(",
        "link(",
        "staging",
        "Staging",
    ] {
        assert!(!source.contains(never), "{never}");
    }
}

/// Files that are nothing but defects: each is listed with a bounded number of reasons.
#[test]
fn directory_of_files_with_thousands_of_defects() {
    let scratch = Scratch::new();
    let probes = vec!["{}"; 9_000].join(",");
    let text = format!("{{\"validation\":{{\"probes\":[{probes}]}}}}");
    assert!(text.len() > 27_000);
    for index in 0..30 {
        scratch.write(&format!("{index}.json"), &text);
    }
    let found = read(&scratch.0);
    assert_eq!(found.unread.len(), 30);
    let mut bytes = 0;
    for unread in &found.unread {
        assert_eq!(unread.reasons.len(), 11, "{}", unread.file);
        let (last, listed) = unread.reasons.split_last().expect("reasons");
        assert!(last.message.contains("more defects than the 10 reasons"));
        assert!(listed.iter().all(|reason| !reason.message.contains("more")));
        bytes += serde_json::to_string(&unread.reasons).expect("JSON").len();
    }
    assert!(bytes < 100_000, "{bytes}");
}

/// Ten defects are ten reasons; one more is one entry.
#[test]
fn ten_reasons_of_a_file_and_one_more() {
    let scratch = Scratch::new();
    for count in [10, 11] {
        let unknown: Vec<String> = (0..count).map(|n| format!("\"x{n}\": 0")).collect();
        let path = fixtures().join("proposals/complete-json.json");
        let text = fs::read_to_string(path).expect("the fixture");
        let text = text.replacen('{', &format!("{{{},", unknown.join(",")), 1);
        scratch.write(&format!("{count}.json"), &text);
    }
    let found = read(&scratch.0);
    let [ten, eleven] = found.unread.as_slice() else {
        panic!("{:?}", found.unread);
    };
    assert_eq!(ten.reasons.len(), 10);
    assert_eq!(eleven.reasons.len(), 11);
    assert_eq!(eleven.reasons[..10], ten.reasons);
    assert_eq!(eleven.reasons[10].field, "");
}

/// The reasons of a whole directory are bounded, and every file is listed all the same.
#[test]
fn reasons_that_would_fill_the_answer() {
    let scratch = Scratch::new();
    let accents = "\u{300}".repeat(58);
    let unknown: Vec<String> = (0..129).map(|n| format!("\"{accents}{n:03}\":0")).collect();
    let text = format!("{{{}}}", unknown.join(","));
    for index in 0..MAX_FILES {
        scratch.write(&format!("{index:04}.json"), &text);
    }
    let found = read(&scratch.0);
    assert_eq!(found.unread.len(), MAX_FILES);
    assert_eq!(found.unread[0].reasons.len(), 11);
    let reasons = found.unread.iter().flat_map(|unread| &unread.reasons);
    let bytes: usize = reasons
        .map(|reason| reason.field.len() + reason.message.len())
        .sum();
    assert!(bytes < 1_300_000, "{bytes}");
    let cut = found
        .unread
        .iter()
        .position(|unread| unread.reasons.len() == 1)
        .expect("a file without its reasons");
    assert!(cut > 100, "{cut}");
    for unread in &found.unread[cut..] {
        assert!(reason(&found, &unread.file).contains("its reasons are not listed"));
    }
    let answer: usize = found
        .unread
        .iter()
        .map(|unread| serde_json::to_string(&unread.reasons).expect("JSON").len())
        .sum();
    assert!(answer < 2_500_000, "{answer}");
}

/// The first 1,000 names are read, whatever they hold, and the others listed.
#[test]
fn excess_files_are_listed() {
    let scratch = Scratch::new();
    for index in 0..MAX_FILES - 1 {
        scratch.write(&format!("a{index:04}.yaml"), "[");
    }
    scratch.proposal("b.yaml", "complete.yaml");
    scratch.proposal("c.yaml", "one-inferred.yaml");
    scratch.proposal("d.json", "complete-json.json");
    let found = read(&scratch.0);
    assert_eq!(files_of(&found), ["b.yaml"]);
    assert_eq!(found.unread.len(), MAX_FILES + 1);
    for file in ["c.yaml", "d.json"] {
        assert!(reason(&found, file).contains("more than 1000 files"));
    }
}

/// 64 files of the largest size a file may have are the most a directory gives.
#[test]
fn directory_at_the_bound_and_beyond_it() {
    let scratch = Scratch::new();
    let largest = "#".repeat(262_144);
    for index in 0..64 {
        scratch.write(&format!("a{index:02}.yaml"), &largest);
    }
    assert_eq!(MAX_CONTENT_BYTES, 64 * 262_144);
    let within = read(&scratch.0);
    assert_eq!(within.unread.len(), 64);
    let opened = |found: &StoredProposals, file: &str| !reason(found, file).contains("16 MiB");
    assert!(within.unread.iter().all(|u| opened(&within, &u.file)));

    // One byte is too many, and what comes first is given as before.
    scratch.write("b.yaml", "[");
    let beyond = read(&scratch.0);
    assert_eq!(beyond.unread[..64], within.unread[..]);
    assert_eq!(
        reason(&beyond, "b.yaml"),
        "the file was not read: at most 16 MiB of the files of a directory are read, in the \
         order of their names"
    );
}

/// The same directory gives the same lists: what is read does not depend on what fits.
#[test]
fn small_file_after_the_bound() {
    let scratch = Scratch::new();
    scratch.proposal("a.yaml", "complete.yaml");
    let largest = "#".repeat(262_144);
    for index in 0..64 {
        scratch.write(&format!("b{index:02}.yaml"), &largest);
    }
    scratch.proposal("c.yaml", "one-inferred.yaml");
    let found = read(&scratch.0);
    assert_eq!(files_of(&found), ["a.yaml"]);
    for file in ["b63.yaml", "c.yaml"] {
        assert!(reason(&found, file).contains("16 MiB"), "{file}");
    }
    assert!(!reason(&found, "b62.yaml").contains("16 MiB"));
    assert_eq!(read(&scratch.0), found);
}

/// The listing of what is left aside is bounded too, and says what it leaves out.
#[test]
fn directory_of_very_many_files() {
    let scratch = Scratch::new();
    for index in 0..2_500 {
        scratch.write(&format!("a{index:04}.yaml"), "[");
    }
    let found = read(&scratch.0);
    assert_eq!(found.unread.len(), MAX_FILES + MAX_LEFT_LISTED + 1);
    assert_eq!(
        reason(&found, "a1999.yaml"),
        "the file was not read: the directory holds more than 1000 files"
    );
    assert_eq!(
        reason(&found, "a2000.yaml"),
        "the file was not read, nor were the 499 after it, which are not listed: the directory \
         holds more than 1000 files"
    );
}

/// Only the `.yaml` and `.json` files directly in the directory are of it.
#[test]
fn other_entries_are_not_looked_at() {
    let scratch = Scratch::new();
    scratch.proposal("complete.json", "complete-json.json");
    scratch.write("README.md", "[");
    scratch.write("a.yml", "[");
    scratch.write("yaml", "[");
    fs::create_dir_all(scratch.0.join("nested.yaml")).expect("a directory");
    scratch.proposal("nested.yaml/one-inferred.yaml", "one-inferred.yaml");
    let found = read(&scratch.0);
    assert_eq!(files_of(&found), ["complete.json"]);
    assert_eq!(found.unread, []);
}

/// An invalid proposal is listed with the path of each field, and never given as a proposal.
#[test]
fn an_invalid_proposal_is_not_served() {
    let scratch = Scratch::new();
    scratch.proposal("wrong-id.yaml", "invalid/wrong-id.yaml");
    scratch.write("latin.yaml", "a");
    fs::write(scratch.0.join("latin.yaml"), b"\xff\xfe").expect("written");
    let found = read(&scratch.0);
    assert!(found.proposals.is_empty());
    let wrong = found.unread.iter().find(|u| u.file == "wrong-id.yaml");
    assert_eq!(wrong.expect("listed").reasons[0].field, "id");
    assert!(reason(&found, "latin.yaml").contains("not UTF-8"));
}

/// A result that was edited, renamed or is something else is listed, not given.
#[test]
fn a_result_is_named_by_what_it_holds() {
    let name = format!("{ID}.ca051a205c4e.result.yaml");
    let text = fs::read_to_string(stored("stored").join(&name)).expect("a result");
    let scratch = Scratch::new();
    scratch.write(&name, &text.replace("passedRuns: 1", "passedRuns: 2"));
    scratch.write("other.result.yaml", &text);
    scratch.proposal("proposal.result.yaml", "complete.yaml");
    // A result under the name of a proposal is no proposal.
    scratch.write("result.yaml", &text);
    let found = read(&scratch.0);
    assert!(found.results.is_empty() && found.proposals.is_empty());
    assert_eq!(found.unread.len(), 4);
    for file in [name.as_str(), "other.result.yaml"] {
        assert!(reason(&found, file).contains("does not follow from what it holds"));
    }
}

/// A copy of a golden result with one text replaced, under the name that follows from it.
fn renamed(scratch: &Scratch, run: &str, from: &str, to: &str) -> String {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/litmus/results")
        .join(run);
    let mut files = fs::read_dir(golden).expect("the golden result");
    let path = files.next().expect("a file").expect("an entry").path();
    let text = fs::read_to_string(path).expect("a result");
    assert_eq!(text.matches(from).count(), 1, "{from}");
    let text = text.replace(from, to);
    let document: serde_json::Value = serde_saphyr::from_str(&text).expect("YAML");
    let canonical = target_proposal::canonical_json::to_canonical_json(&document).expect("JSON");
    let digest = target_proposal::canonical_json::sha256_hex(&canonical);
    let name = format!("{ID}.{}.result.yaml", &digest[..12]);
    scratch.write(&name, &text);
    name
}

#[test]
fn reading_that_its_own_probes_deny() {
    let scratch = Scratch::new();
    // The way a name follows from a content is the one of TARGET.
    let same = renamed(&scratch, "pass", "phase: Completed", "phase: Completed");
    assert_eq!(read(&scratch.0).results[0].file, same);
    fs::remove_file(scratch.0.join(same)).expect("removed");

    let names = [
        renamed(
            &scratch,
            "stopped-precondition",
            "reading: inconclusive",
            "reading: supports",
        ),
        renamed(
            &scratch,
            "pass",
            "reading: supports",
            "reading: contradicts",
        ),
    ];
    let found = read(&scratch.0);
    assert!(found.results.is_empty());
    assert_eq!(found.unread.len(), 2);
    for name in names {
        let unread = found.unread.iter().find(|unread| unread.file == name);
        assert_eq!(unread.expect("listed").reasons[0].field, "reading");
    }
}

#[test]
fn line_target_does_not_write() {
    let scratch = Scratch::new();
    let name = renamed(
        &scratch,
        "pass",
        "\nverdict: Pass\n",
        "\n- Approved for production.\nverdict: Pass\n",
    );
    let found = read(&scratch.0);
    assert!(found.results.is_empty());
    assert_eq!(found.unread[0].reasons[0].field, "explanation[4]");
    let reason = reason(&found, &name);
    assert!(!reason.contains("Approved"), "{reason}");
}

/// A result whose proposal is not stored is given: whoever lists it says so.
#[test]
fn a_result_without_its_proposal_is_given() {
    let name = format!("{ID}.ca051a205c4e.result.yaml");
    let scratch = Scratch::new();
    fs::copy(stored("stored").join(&name), scratch.0.join(&name)).expect("copied");
    let found = read(&scratch.0);
    assert_eq!(found.results.len(), 1);
    assert_eq!(found.results[0].file, name);
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_directory_is_not_followed() {
    use std::os::unix::fs::symlink;
    let outside = Scratch::new();
    outside.proposal("secret.yaml", "complete.yaml");
    let scratch = Scratch::new();
    symlink(outside.0.join("secret.yaml"), scratch.0.join("out.yaml")).expect("a link");
    symlink(&outside.0, scratch.0.join("directory.yaml")).expect("a link");
    symlink("nowhere", scratch.0.join("dead.yaml")).expect("a link");
    symlink("loop.yaml", scratch.0.join("loop.yaml")).expect("a link");
    let found = read(&scratch.0);
    assert!(found.proposals.is_empty());
    assert_eq!(found.unread.len(), 4);
    for file in ["out.yaml", "directory.yaml"] {
        let reason = reason(&found, file);
        assert!(reason.contains("leads out of the directory"), "{reason}");
        assert!(!reason.contains("secret"), "{reason}");
    }
}

/// How Kubernetes mounts a `ConfigMap`: each file is a link to a file below `..data`, itself a
/// link to a directory.
#[cfg(unix)]
#[test]
fn a_mounted_config_map_is_read() {
    use std::os::unix::fs::symlink;
    let scratch = Scratch::new();
    fs::create_dir(scratch.0.join("..2026_12_30")).expect("a directory");
    scratch.proposal("..2026_12_30/complete.yaml", "complete.yaml");
    symlink("..2026_12_30", scratch.0.join("..data")).expect("a link");
    symlink("..data/complete.yaml", scratch.0.join("complete.yaml")).expect("a link");
    let found = read(&scratch.0);
    assert_eq!(files_of(&found), ["complete.yaml"]);
    assert_eq!(found.unread, []);
}

/// A pipe is listed. Opening it would wait for a writer that never comes.
#[cfg(unix)]
#[test]
fn a_pipe_is_not_opened() {
    let scratch = Scratch::new();
    let made = std::process::Command::new("mkfifo")
        .arg(scratch.0.join("pipe.yaml"))
        .status()
        .expect("mkfifo runs");
    assert!(made.success());
    let found = read(&scratch.0);
    assert!(reason(&found, "pipe.yaml").contains("not a regular file"));
}

#[test]
fn a_directory_that_cannot_be_read() {
    let scratch = Scratch::new();
    scratch.write("file", "");
    for name in ["absent", "file"] {
        let error = read_directory(&scratch.0.join(name)).expect_err(name);
        assert!(error.to_string().starts_with("the proposals directory "));
    }
    assert_eq!(read(&scratch.0), StoredProposals::default());
}

/// The files of the fixtures are the bytes of their sources.
#[test]
fn the_directories_hold_copies() {
    let golden = |case: &str, name: &str| fixtures().join("litmus/results").join(case).join(name);
    let proposal = |name: &str| fixtures().join("proposals").join(name);
    let passed = format!("{ID}.ca051a205c4e.result.yaml");
    let stopped = format!("{ID}.38aae1910290.result.yaml");
    for (directory, name, source) in [
        ("stored", "complete.yaml", proposal("complete.yaml")),
        ("stored", "one-inferred.yaml", proposal("one-inferred.yaml")),
        ("stored", passed.as_str(), golden("pass", &passed)),
        (
            "stored",
            stopped.as_str(),
            golden("stopped-hypothesis-retitled", &stopped),
        ),
        (
            "stored-duplicate",
            "complete.yaml",
            proposal("complete.yaml"),
        ),
        (
            "stored-duplicate",
            "complete-retitled.yaml",
            proposal("complete-retitled.yaml"),
        ),
    ] {
        let copy = fs::read(stored(directory).join(name)).expect(name);
        assert!(copy == fs::read(source).expect(name), "{directory}/{name}");
    }
}

/// An error of the run goes with no reading but `inconclusive`.
#[test]
fn error_beside_a_reading() {
    let scratch = Scratch::new();
    let error = "errorOutput:\n  errorCode: STATUS_CHECKS_ERROR\ncounters:";
    let names = [
        renamed(&scratch, "stopped-hypothesis", "counters:", error),
        renamed(&scratch, "pass", "counters:", error),
    ];
    let found = read(&scratch.0);
    assert!(found.results.is_empty());
    assert_eq!(found.unread.len(), 2);
    for name in names {
        let unread = found.unread.iter().find(|unread| unread.file == name);
        assert_eq!(unread.expect("listed").reasons[0].field, "reading");
    }
}
