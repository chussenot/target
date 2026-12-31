//! The path of the how-tos "Complete a draft and store it"
//! (`docs/how-to/complete-a-draft-and-store-it.md`) and "Export a proposal and hand over the
//! package" (`docs/how-to/export-a-proposal.md`): a draft made by `target-core`, completed by a
//! person, is one `target-litmus` exports. The two crates do not know each other, so nothing else holds
//! the version of Litmus one writes to the version the other exports for.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use target_core::proposal::LITMUS_VERSION;

/// The working directory of the test, removed at its end.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("target-handover-{}", std::process::id()));
        fs::create_dir(&path).expect("a new directory");
        Self(path)
    }

    /// Runs a command that must succeed, and gives its standard output.
    fn target(&self, arguments: &[&str]) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_target"))
            .args(arguments)
            .current_dir(&self.0)
            .env_clear()
            .output()
            .expect("the binary runs");
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{arguments:?}: {error}");
        String::from_utf8(output.stdout).expect("UTF-8")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The text with `old` replaced, which must be there as many times as said.
fn edited(text: &str, old: &str, new: &str, times: usize) -> String {
    assert_eq!(text.matches(old).count(), times, "{old:?} in:\n{text}");
    text.replace(old, new)
}

/// What a person writes in the draft of `hub-selector`, as the how-to says it.
fn completed(draft: &str) -> String {
    let text = edited(
        draft,
        "workload:\n  namespace: shop\n  selector: app=hub-selector\n",
        "workload:\n  environment: kind-test\n  namespace: shop\n  kind: deployment\n  \
         selector: app=hub-selector\n  serviceAccount: litmus-runner\n",
        1,
    );
    let text = edited(
        &text,
        "    method: GET\n",
        "    method: GET\n    url: http://hub-selector.shop.svc.cluster.local:8080/health\n",
        1,
    );
    let text = edited(
        &text,
        "  allowedEnvironments: []\n",
        "  allowedEnvironments:\n  - kind-test\n",
        1,
    );
    edited(&text, "  source: missing\n", "  source: supplied\n", 4)
}

#[test]
fn a_draft_completed_by_a_person_validates_and_exports() {
    let scratch = Scratch::new();
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage/workload-hints/entities.yaml");
    let catalog = catalog.to_str().expect("UTF-8");
    scratch.target(&["ingest", "--from-file", catalog]);

    let draft = scratch.target(&["proposal", "draft", "component:default/hub-selector"]);
    fs::write(scratch.0.join("hub-selector.yaml"), completed(&draft)).expect("written");

    let report = scratch.target(&["proposal", "validate", "hub-selector.yaml"]);
    assert!(report.starts_with("valid, complete\n"), "{report}");

    scratch.target(&[
        "proposal",
        "export",
        "hub-selector.yaml",
        "--to",
        "litmus",
        "--allow-environment",
        "kind-test",
        "--output",
        "hub-selector-package",
    ]);
    let manifest = scratch.0.join("hub-selector-package/package.json");
    let manifest = fs::read(manifest).expect("the package");
    let manifest: serde_json::Value = serde_json::from_slice(&manifest).expect("JSON");
    assert_eq!(manifest["litmusVersion"], LITMUS_VERSION);
    assert_eq!(manifest["environment"], "kind-test");
}
