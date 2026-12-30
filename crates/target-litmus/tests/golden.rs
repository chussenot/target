//! The golden packages: "Deterministic export and golden packages" of the spec `litmus-export`,
//! and what no file of a package may say.
//!
//! `fixtures/proposals/<name>/golden/` holds the package of each exportable fixture. The test
//! `golden_package` compares bytes and never writes by itself. After a change of the package
//! that is meant, or of the version of the tool, which every package holds:
//!
//! ```sh
//! TARGET_UPDATE_GOLDEN=1 cargo test -p target-litmus --test golden golden_package
//! ```
//!
//! then read the diff: it is what somebody will apply.

use std::fs;

mod common;

use common::{EXPORTABLE, GOLDEN, PATHS, golden, golden_directory, package};

const UPDATE_GOLDEN: &str = "TARGET_UPDATE_GOLDEN";

#[test]
fn golden_package() {
    let update = std::env::var_os(UPDATE_GOLDEN).is_some_and(|value| value == "1");
    let mut differing = Vec::new();
    for name in GOLDEN {
        for file in package(name).files() {
            let path = golden_directory(name).join(file.path);
            if update {
                fs::create_dir_all(path.parent().expect("a directory")).expect("created");
                fs::write(&path, &file.text).expect("the golden file is written");
            } else if golden(name, file.path) != file.text {
                differing.push(path.display().to_string());
            }
        }
    }
    assert!(
        differing.is_empty(),
        "these files differ from their golden package: {differing:#?}\nIf the change is meant, \
         write them again with {UPDATE_GOLDEN}=1 and read the diff."
    );
    // The other form of the same document.
    assert_eq!(package("complete-json"), package("complete"));
}

/// No file is left from another layout.
#[test]
fn four_files_in_each_directory() {
    for name in GOLDEN {
        let root = golden_directory(name);
        let mut paths = Vec::new();
        for prefix in ["", "manifests/"] {
            for entry in fs::read_dir(root.join(prefix)).expect("a directory") {
                let entry = entry.expect("an entry");
                if entry.file_type().expect("a type").is_file() {
                    let file = entry.file_name().into_string().expect("UTF-8");
                    paths.push(format!("{prefix}{file}"));
                }
            }
        }
        paths.sort();
        assert_eq!(paths, PATHS, "{name}");
    }
}

#[test]
fn two_exports() {
    for name in EXPORTABLE {
        assert_eq!(package(name), package(name), "{name}");
    }
}

#[test]
fn nothing_says_the_owner_agreed() {
    // The two sentences that say there is none.
    let absences = [
        "Litmus 3.33.0 has no opt-in of the workload:",
        "TARGET records no approval. The proposal declares that an approval is required.",
    ];
    for name in GOLDEN {
        for path in PATHS {
            let mut text = golden(name, path);
            for absence in absences {
                assert_eq!(
                    text.matches(absence).count(),
                    usize::from(path == "README.md")
                );
                text = text.replace(absence, "");
            }
            let lower = text.to_lowercase();
            for never in [
                "agree",
                "opt-in",
                "opted",
                "approv",
                "consent",
                "annotationcheck",
                "authori",
            ] {
                assert!(!lower.contains(never), "{name}: {path}: {never}");
            }
        }
    }
}

/// The wording rules of every output, and the scenarios that search every golden file.
#[test]
fn the_words_the_specs_forbid_are_in_no_golden_file() {
    for name in GOLDEN {
        for path in PATHS {
            let text = golden(name, path);
            let lower = text.to_lowercase();
            for never in [
                "redundan",
                "alternative",
                "fallback",
                "fall back",
                "proven",
                "proves",
                "proved",
                "secret",
                "token",
                "headers",
                "spof",
            ] {
                assert!(!lower.contains(never), "{name}: {path}: {never}");
            }
            assert!(!text.contains('\u{1b}') && !text.contains('\r'));
            assert!(text.ends_with('\n') && !text.ends_with("\n\n"), "{path}");
        }
    }
}
