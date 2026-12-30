//! What the tests of this crate share: the fixtures of the set `proposals`, and the manifests
//! read back by a YAML reader that shares no code with the writer.

// Each test binary uses its own part of this module.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use serde_yaml_ng::Value;
use target_litmus::{ExportConfiguration, Exportable, Package};
use target_proposal::{Proposal, ReadError};

/// The fixtures the export takes.
pub const EXPORTABLE: [&str; 5] = [
    "complete",
    "complete-json",
    "complete-retitled",
    "markup-title",
    "two-probes",
];

/// The fixtures that have a golden package of their own. `complete-json` is `complete` in
/// another form, and is held to its package.
pub const GOLDEN: [&str; 3] = ["complete", "complete-retitled", "markup-title"];

pub const ENGINE: &str = "manifests/chaosengine.yaml";
pub const EXPERIMENT: &str = "manifests/chaosexperiment-pod-delete.yaml";
/// The paths of a package, sorted.
pub const PATHS: [&str; 4] = ["README.md", ENGINE, EXPERIMENT, "package.json"];

/// The directory of the golden package of a fixture.
pub fn golden_directory(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/proposals")
        .join(name)
        .join("golden")
}

/// A file of the golden package of a fixture.
pub fn golden(name: &str, path: &str) -> String {
    let path = golden_directory(name).join(path);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The package of a fixture.
pub fn package(name: &str) -> Package {
    package_of(fixture(name))
}

pub fn package_of(proposal: Proposal) -> Package {
    exportable(proposal).package().expect("a package")
}

/// A file of a package.
pub fn file<'a>(package: &'a Package, path: &str) -> &'a str {
    let file = package.files().iter().find(|file| file.path == path);
    &file.unwrap_or_else(|| panic!("no {path}")).text
}

pub fn read_fixture(name: &str) -> Result<Proposal, ReadError> {
    let extension = if name == "complete-json" {
        "json"
    } else {
        "yaml"
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/proposals")
        .join(format!("{name}.{extension}"));
    let text = fs::read_to_string(path).unwrap_or_else(|error| panic!("{name}: {error}"));
    if extension == "json" {
        Proposal::from_json(&text)
    } else {
        Proposal::from_yaml(&text)
    }
}

pub fn fixture(name: &str) -> Proposal {
    read_fixture(name).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The export configuration that allows these environments.
pub fn allowing(environments: &[&str]) -> ExportConfiguration {
    ExportConfiguration {
        allowed_environments: environments.iter().map(ToString::to_string).collect(),
    }
}

/// The proposal as the export takes it, allowed for its own environment.
pub fn exportable(proposal: Proposal) -> Exportable {
    let complete = proposal.into_complete().expect("a complete proposal");
    let configuration = allowing(&[&complete.workload().environment]);
    Exportable::new(complete, &configuration).expect("a proposal the export takes")
}

/// The proposal with probes added: copies of its first one under these names, each with the
/// resolution entry its URL needs.
pub fn with_more_probes(mut proposal: Proposal, names: &[&str]) -> Proposal {
    let entry = proposal
        .resolution
        .iter()
        .find(|entry| entry.field == "validation.probes[0].url")
        .expect("the entry of the first probe")
        .clone();
    for name in names {
        let mut entry = entry.clone();
        entry.field = format!(
            "validation.probes[{}].url",
            proposal.validation.probes.len()
        );
        proposal.resolution.push(entry);
        let mut probe = proposal.validation.probes[0].clone();
        (*name).clone_into(&mut probe.name);
        proposal.validation.probes.push(probe);
    }
    proposal
}

/// The text of the engine of a proposal.
pub fn engine_of(proposal: Proposal) -> String {
    exportable(proposal).chaos_engine().expect("an engine")
}

/// The text of the engine of a fixture.
pub fn engine(name: &str) -> String {
    engine_of(fixture(name))
}

pub fn read(yaml: &str) -> Value {
    serde_yaml_ng::from_str(yaml).unwrap_or_else(|error| panic!("{error}\n{yaml}"))
}

/// The value at a path such as `spec.experiments.0.name`.
pub fn at<'a>(document: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(document, |value, step| {
        step.parse::<usize>()
            .map_or_else(|_| value.get(step), |index| value.get(index))
            .unwrap_or_else(|| panic!("no {path}"))
    })
}

/// The string at a path: a number or a boolean there fails.
pub fn string<'a>(document: &'a Value, path: &str) -> &'a str {
    at(document, path)
        .as_str()
        .unwrap_or_else(|| panic!("{path} is not a string"))
}

/// The text of a file of the set `litmus`.
pub fn exported(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/litmus")
        .join(format!("{name}.yaml"));
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{name}: {error}"))
}
