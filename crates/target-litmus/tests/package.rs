//! The package of a proposal and its README: the scenarios of the spec `litmus-export` about the
//! four files. What the command writes of them is tested in `target-cli`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde_json::Value as Json;
use serde_yaml_ng::Value;
use target_litmus::TOOL_VERSION;
use target_proposal::canonical_json::sha256_hex;
use target_proposal::{FaultScope, Proposal};

mod common;

use common::{
    ENGINE, EXPERIMENT, EXPORTABLE, PATHS, at, exportable, file, fixture, package, package_of,
    read, string, with_more_probes,
};

const FAULT_FILE_SHA256: &str = "f9c236981d17c1ad90a15031e9021b0748fa2b8f97697074eaed4e725f0a54f0";

fn manifest(name: &str) -> Json {
    serde_json::from_str(file(&package(name), "package.json")).expect("JSON")
}

fn readme_of(proposal: Proposal) -> String {
    file(&package_of(proposal), "README.md").to_owned()
}

fn readme() -> String {
    readme_of(fixture("complete"))
}

/// The commands of a README: the lines of its fenced blocks.
fn commands(readme: &str) -> Vec<&str> {
    let mut inside = false;
    let mut commands = Vec::new();
    for line in readme.lines() {
        if line.starts_with("```") {
            inside = !inside;
        } else if inside {
            commands.push(line);
        }
    }
    assert!(!inside, "a block is not closed");
    commands
}

#[test]
fn files_of_the_package() {
    let package = package("complete");
    let paths: Vec<&str> = package.files().iter().map(|file| file.path).collect();
    assert_eq!(paths, PATHS);

    let proposal = fixture("complete");
    let manifest = manifest("complete");
    for (field, value) in [
        ("apiVersion", "target.internal/v1alpha1"),
        ("kind", "LitmusPackage"),
        ("proposalId", &proposal.id),
        ("proposalDigest", &proposal.digest().expect("a digest")),
        ("toolVersion", TOOL_VERSION),
        ("litmusVersion", "3.33.0"),
        ("litmusMode", "operator"),
        ("environment", "kind-test"),
    ] {
        assert_eq!(manifest[field], value, "{field}");
    }
}

#[test]
fn hashes_match_the_files() {
    for name in EXPORTABLE {
        let package = package(name);
        let manifest = manifest(name);
        let listed = manifest["files"].as_array().expect("a list");
        let paths: Vec<&str> = listed
            .iter()
            .map(|entry| entry["path"].as_str().expect("a path"))
            .collect();
        assert_eq!(paths, ["README.md", ENGINE, EXPERIMENT]);
        for (path, entry) in paths.iter().zip(listed) {
            let hash = sha256_hex(file(&package, path).as_bytes());
            assert_eq!(entry["sha256"], hash.as_str(), "{name}: {path}");
        }
    }
}

#[test]
fn manifests_apart_from_the_package_documents() {
    let package = package("complete");
    for file in package.files() {
        let (directory, _) = file.path.rsplit_once('/').unwrap_or_default();
        assert!(["", "manifests"].contains(&directory), "{}", file.path);
        // A README is no YAML mapping.
        let kind = serde_yaml_ng::from_str::<Value>(&file.text)
            .ok()
            .and_then(|document| document.get("kind")?.as_str().map(ToOwned::to_owned));
        let expected = match file.path {
            ENGINE => Some("ChaosEngine"),
            EXPERIMENT => Some("ChaosExperiment"),
            "package.json" => Some("LitmusPackage"),
            _ => None,
        };
        assert_eq!(kind.as_deref(), expected, "{}", file.path);
        assert_eq!(
            directory == "manifests",
            kind.is_some_and(|k| k.starts_with("Chaos"))
        );
    }
}

#[test]
fn same_bytes_in_every_package() {
    for name in EXPORTABLE {
        let package = package(name);
        let text = file(&package, EXPERIMENT);
        assert_eq!(sha256_hex(text.as_bytes()), FAULT_FILE_SHA256, "{name}");
        let entry = manifest(name)["files"][2].clone();
        assert_eq!(entry["sha256"], FAULT_FILE_SHA256);
        // The source the vendored file is recorded with.
        let source = entry["source"].as_str().expect("a source");
        assert!(
            include_str!("../vendor/3.33.0/README.md").contains(&format!("<{source}>")),
            "{source}"
        );
    }
}

#[test]
fn no_namespace_in_the_fault_file() {
    let package = package("complete");
    let experiment = read(file(&package, EXPERIMENT));
    assert!(at(&experiment, "metadata").get("namespace").is_none());
    assert!(!file(&package, "package.json").contains("shop"));
    assert!(file(&package, "README.md").contains(&format!("-n shop -f {EXPERIMENT}")));
}

/// The kinds of the whole package, and no permission or credential in any file.
#[test]
fn service_account_referenced() {
    for name in EXPORTABLE {
        let package = package(name);
        let mut kinds = BTreeSet::new();
        for path in [ENGINE, EXPERIMENT] {
            // One document each.
            kinds.insert(string(&read(file(&package, path)), "kind").to_owned());
        }
        assert_eq!(
            kinds.into_iter().collect::<Vec<_>>(),
            ["ChaosEngine", "ChaosExperiment"]
        );
        for file in package.files() {
            let lower = file.text.to_lowercase();
            for never in [
                "kind: role",
                "kind: serviceaccount",
                "secret",
                "token",
                "password",
                "bearer",
            ] {
                assert!(!lower.contains(never), "{name}: {}: {never}", file.path);
            }
        }
    }
}

#[test]
fn permissions_as_text() {
    let readme = readme();
    assert!(readme.contains("What Litmus documents for pod deletion"));
    assert!(readme.contains("TARGET creates none of these permissions"));

    // The table is the list the vendored fault file publishes, in its order.
    let package = package("complete");
    let experiment = read(file(&package, EXPERIMENT));
    let words = |rule: &Value, field: &str| {
        let words = at(rule, field).as_sequence().expect("a list");
        let words: Vec<&str> = words
            .iter()
            .map(|word| word.as_str().expect("a word"))
            .collect();
        words.join(", ")
    };
    let published: Vec<String> = at(&experiment, "spec.definition.permissions")
        .as_sequence()
        .expect("a list")
        .iter()
        .map(|rule| {
            let group = match words(rule, "apiGroups") {
                group if group.is_empty() => "core".to_owned(),
                group => group,
            };
            format!(
                "| {group} | {} | {} |",
                words(rule, "resources"),
                words(rule, "verbs")
            )
        })
        .collect();
    assert_eq!(published.len(), 11);
    let table: Vec<&str> = readme
        .lines()
        .filter(|line| line.starts_with('|'))
        .skip(2)
        .collect();
    assert_eq!(table, published);
}

#[test]
fn the_images_are_those_of_the_vendored_files() {
    let readme = readme();
    let operator = include_str!("../vendor/3.33.0/litmus-operator-v3.33.0.yaml");
    let package = package("complete");
    for (image, source) in [
        ("chaos-operator", operator),
        ("chaos-runner", operator),
        ("go-runner", file(&package, EXPERIMENT)),
    ] {
        let image = format!("litmuschaos.docker.scarf.sh/litmuschaos/{image}:3.33.0");
        assert!(source.contains(&image), "{image}");
        assert!(readme.contains(&format!("`{image}`")), "{image}");
    }
}

#[test]
fn start_stop_and_export() {
    let engine = exportable(fixture("complete"))
        .engine_name()
        .expect("a name");
    let readme = readme();
    let commands = commands(&readme);
    for state in ["active", "stop"] {
        let command = format!(
            "kubectl patch chaosengine {engine} -n shop --type merge -p \
             '{{\"spec\":{{\"engineState\":\"{state}\"}}}}'"
        );
        assert_eq!(commands.iter().filter(|line| **line == command).count(), 1);
    }
    for command in [
        format!("kubectl get chaosresult {engine}-pod-delete -n shop -o yaml > chaosresult.yaml"),
        format!("kubectl get chaosengine {engine} -n shop -o yaml > chaosengine-after.yaml"),
    ] {
        assert!(commands.contains(&command.as_str()), "{command}");
    }
}

#[test]
fn warnings() {
    let readme = readme();
    for sentence in [
        "Litmus 3.33.0 has no opt-in of the workload: any pod the selector matches, in a \
         namespace where the service account may delete pods, can be deleted.",
        "replaces a `pod-delete` ChaosExperiment already in that namespace",
        "set to `active` waits for a `pod-delete` ChaosExperiment in that namespace starts that \
         engine",
        "The number of replicas is not known to TARGET. With one replica, \"one pod\" is every \
         pod.",
        "TARGET records no approval.",
        "Applying does not start this experiment",
    ] {
        assert!(readme.contains(sentence), "{sentence}");
    }
}

/// Where a text stands in the README, which holds it once.
fn place(readme: &str, text: &str) -> usize {
    assert_eq!(readme.matches(text).count(), 1, "{text}");
    readme.find(text).expect("it is there")
}

const OF_THE_PACKAGE: &str = "-l target.internal/proposal-id=tgt-hub-selector-97126965a5,\
                              target.internal/proposal-digest=8d8cabb09eef";

#[test]
fn log_followed_to_a_file() {
    let readme = readme();
    let list = place(
        &readme,
        &format!("\nkubectl get pods -n shop {OF_THE_PACKAGE}\n"),
    );
    let follow = place(
        &readme,
        &format!(
            "\nkubectl logs -n shop {OF_THE_PACKAGE} --tail=-1 --timestamps -f > experiment.log\n"
        ),
    );
    assert!(place(&readme, "\"engineState\":\"active\"") < list);
    assert!(list < follow);
    assert!(follow < place(&readme, "> chaosresult.yaml\n"));
    assert!(readme.contains("the pod of the experiment is deleted, and its log with it"));

    // The engine carries the two labels, and Litmus gives them to the pods of the experiment.
    let package = package("complete");
    let engine = read(file(&package, ENGINE));
    let labels = at(&engine, "metadata.labels");
    let label = |name: &str| labels.get(name).and_then(Value::as_str).expect("a label");
    assert_eq!(
        format!(
            "-l target.internal/proposal-id={},target.internal/proposal-digest={}",
            label("target.internal/proposal-id"),
            label("target.internal/proposal-digest")
        ),
        OF_THE_PACKAGE
    );
}

#[test]
fn ended_or_never_started() {
    let readme = readme();
    let status = "kubectl get chaosengine tgt-hub-selector-97126965a5-8d8cabb09eef -n shop \
                  -o jsonpath='{.status.engineStatus} {.status.experiments[0].verdict}{\"\\n\"}'";
    assert!(commands(&readme).contains(&status));
    for sentence in [
        "The run has ended when it prints `completed` or `stopped` followed by a verdict other \
         than `Awaited`",
        "Still an empty line a minute after the start",
        "no operator of Litmus acts on `shop`",
        "`initialized` and no pod of the experiment",
        "`no matches for kind`",
    ] {
        assert!(readme.contains(sentence), "{sentence}");
    }
}

#[test]
fn clean_up_after_the_export() {
    let readme = readme();
    let engine = "tgt-hub-selector-97126965a5-8d8cabb09eef";
    let deletes: Vec<&str> = commands(&readme)
        .into_iter()
        .filter(|command| command.starts_with("kubectl delete"))
        .collect();
    assert_eq!(
        deletes,
        [
            &format!("kubectl delete chaosengine {engine} -n shop"),
            &format!("kubectl delete chaosresult {engine}-pod-delete -n shop"),
            "kubectl delete chaosexperiment pod-delete -n shop",
        ]
    );
    let first = place(&readme, "kubectl delete chaosengine ");
    assert!(place(&readme, "> chaosengine-after.yaml\n") < first);
    assert!(place(&readme, "target result attach") < first);
    assert!(place(&readme, "Delete nothing before the export") < first);
    let shared = place(&readme, "\nkubectl get chaosengines -n shop\n");
    assert!(first < shared && shared < place(&readme, "kubectl delete chaosexperiment"));
    assert!(readme.contains("may serve other engines of `shop`"));
    for file in [
        "chaosresult.yaml",
        "chaosengine-after.yaml",
        "experiment.log",
    ] {
        assert!(readme.contains(&format!("`{file}`")), "{file}");
    }
}

#[test]
fn address_of_the_guide() {
    let address =
        "https://chussenot.github.io/target/how-to/prepare-a-namespace-for-an-experiment/";
    let readme = readme();
    assert!(readme.contains(&format!("<{address}>")));
    // The page is there, on the site the address names.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let site = fs::read_to_string(root.join("mkdocs.yml")).expect("mkdocs.yml");
    assert!(site.contains("site_url: https://chussenot.github.io/target/\n"));
    assert!(site.contains("how-to/prepare-a-namespace-for-an-experiment.md"));
}

/// The account the guide has the owner of a namespace create: that of the harness, word for
/// word, with the permissions of the vendored fault file and no other.
#[test]
fn the_guide_and_the_harness_give_the_published_permissions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let account = fs::read_to_string(root.join("scripts/litmus/service-account.yaml"))
        .expect("the file of the harness");
    let account = &account[account.find("apiVersion:").expect("a document")..];
    let guide =
        fs::read_to_string(root.join("docs/how-to/prepare-a-namespace-for-an-experiment.md"))
            .expect("the guide")
            .lines()
            .map(|line| line.strip_prefix("   ").unwrap_or(line).to_owned() + "\n")
            .collect::<String>();
    assert!(guide.contains(account), "the guide does not hold {account}");

    let role = account.split("---\n").nth(1).expect("the Role");
    let package = package("complete");
    let experiment = read(file(&package, EXPERIMENT));
    assert_eq!(
        at(&read(role), "rules"),
        at(&experiment, "spec.definition.permissions")
    );
}

#[test]
fn count_the_pods_before_the_start() {
    let readme = readme();
    let command = "kubectl get pods -n shop -l app=hub-selector";
    assert_eq!(
        commands(&readme)
            .iter()
            .filter(|line| **line == command)
            .count(),
        1
    );
    let sentence = "With fewer than two ready, do not start: the run would test the restart of \
                    one pod.";
    let at = |text: &str| readme.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(at(command) < at(sentence));
    assert!(at(sentence) < at("kubectl patch chaosengine"));
    assert!(readme.contains("TARGET did not count them"));
}

/// What the document declares is said as declared, and only when it is.
#[test]
fn an_approval_is_declared_and_never_recorded() {
    let declared = "The proposal declares that an approval is required.";
    assert!(readme().contains(declared));
    let mut proposal = fixture("complete");
    proposal.safety.approval_required = false;
    let readme = readme_of(proposal);
    assert!(!readme.contains(declared));
    assert!(readme.contains("TARGET records no approval."));
}

#[test]
fn environment_and_cluster_at_the_top() {
    let readme = readme();
    let first: Vec<&str> = readme.lines().take(3).collect();
    let first = first.join("\n");
    assert!(first.contains("`kind-test`"), "{first}");
    assert!(
        first.contains("TARGET cannot tell which cluster this is applied to."),
        "{first}"
    );
}

#[test]
fn selector_that_spans_workloads() {
    let readme = readme();
    for sentence in [
        "Every pod of kind `deployment` carrying `app=hub-selector` in `shop` can be picked.",
        "This can be the pods of more than one workload",
        "Litmus picks among all of them",
        "The reading of a result assumes the deleted pod serves the probe URL.",
    ] {
        assert!(readme.contains(sentence), "{sentence}");
    }
}

#[test]
fn budget_named_in_the_readme() {
    let readme = readme();
    assert!(readme.contains(
        "A PodDisruptionBudget on the workload does not hold back a deletion by the fault"
    ));
    // Said once, and nowhere else.
    for file in package("complete").files() {
        let budgets = file.text.to_lowercase().matches("budget").count();
        assert_eq!(
            budgets,
            if file.path == "README.md" { 2 } else { 0 },
            "{}",
            file.path
        );
    }
}

#[test]
fn apply_commands_name_the_file_and_the_namespace() {
    let readme = readme();
    let applied: Vec<&str> = readme
        .lines()
        .filter(|line| line.contains("kubectl apply"))
        .collect();
    assert_eq!(
        applied,
        [
            "kubectl apply -n shop -f manifests/chaosexperiment-pod-delete.yaml",
            "kubectl apply -n shop -f manifests/chaosengine.yaml",
        ]
    );
    for sentence in [
        "names no namespace. Applied without `-n`, it goes to the namespace of the current \
         context and replaces a `pod-delete` ChaosExperiment there.",
        "The root of this package is not a GitOps source",
    ] {
        assert!(readme.contains(sentence), "{sentence}");
    }
}

/// Every command but the one that reads the context names the namespace.
#[test]
fn every_command_names_the_namespace() {
    let readme = readme();
    let commands = commands(&readme);
    assert_eq!(commands.len(), 17);
    for command in commands {
        assert!(
            command.contains(" -n shop") || command == "kubectl config current-context",
            "{command}"
        );
    }
}

#[test]
fn a_run_is_said_in_the_words_of_its_fault() {
    let mut proposal = fixture("complete");
    proposal.fault.scope = FaultScope::Percent { percent: 50 };
    proposal.fault.duration_seconds = 35;
    let text = readme_of(proposal);
    assert!(text.contains("deletes 50 percent of the pods it can pick"));
    assert!(
        text.contains("for 35 s with 10 s between two rounds: at most 4 rounds."),
        "{text}"
    );

    let mut proposal = fixture("complete");
    proposal.fault.duration_seconds = 10;
    assert!(readme_of(proposal).contains("at most 1 round."));
    assert!(readme().contains("deletes one pod in each round, for 30 s"));
}

#[test]
fn every_probe_is_listed() {
    let readme = readme_of(with_more_probes(fixture("complete"), &["b", "c"]));
    for name in ["hub-selector", "b", "c"] {
        let line = format!(
            "- `{name}`: `GET` `http://hub-selector.shop.svc.cluster.local:8080/health`, \
             expected status 200\n"
        );
        assert!(readme.contains(&line), "{name}");
    }
}

/// A text of the proposal changes no command, adds no line and is a code span wherever it is.
#[test]
fn a_text_of_the_proposal_stays_a_text() {
    let expected = readme();
    let hostile =
        "x`\n```sh\nkubectl delete ns shop\n```\n# H\n<script>[a](javascript:b)| \u{1b}[2J";
    let mut proposal = fixture("complete");
    hostile.clone_into(&mut proposal.title);
    proposal.workload.environment = Some(hostile.to_owned());
    proposal.safety.allowed_environments = vec![hostile.to_owned()];
    // The account is a name or the export refuses it: `service_account_that_is_no_name`.
    hostile.clone_into(&mut proposal.validation.probes[0].name);
    let written = readme_of(proposal);

    let span = "````x`\\n```sh\\nkubectl delete ns shop\\n```\\n# H\\n<script>[a](javascript:b)| \
                \\u{1b}[2J````";
    let (written, expected): (Vec<_>, Vec<_>) =
        (written.lines().collect(), expected.lines().collect());
    assert_eq!(written.len(), expected.len());
    let mut changed = 0;
    for (new, old) in written.iter().zip(expected) {
        // The digest, and so the name of the engine, are of another document.
        if *new != old && !new.contains("tgt-hub-selector-") && !new.starts_with("- Digest") {
            assert_eq!(new.matches(span).count(), 1, "{new}");
            assert!(!new.replacen(span, "", 1).contains("kubectl"), "{new}");
            changed += 1;
        }
    }
    assert_eq!(changed, 3);
}
