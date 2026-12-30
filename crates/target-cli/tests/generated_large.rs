//! `generated-large`: the invariants of brief §11 and the scenarios of spec
//! `graph-analytics` that name the generated catalog. Values are never asserted here, only
//! invariants: the catalog comes from a seeded generator (`crates/target-fixtures`,
//! `fixtures/README.md`).
//!
//! | Test | Holds |
//! |---|---|
//! | `blast_radius_contains_the_direct_dependents` | scenario "Blast radius contains the direct dependents" |
//! | `removal_never_enlarges_an_exposure` | scenario "Removal never enlarges an exposure" |
//! | `two_runs_different_thread_counts` | scenario "Two runs, different thread counts" |
//! | `ownership_and_containment_create_no_path` | brief §11: an ownership or containment edge never changes a D or U result |
//! | `ingestion_is_idempotent` | brief §11: ingestion is idempotent |
//! | `every_output_is_byte_identical_across_runs_and_thread_counts` | brief §11: output is byte-identical across runs, for `coverage`, `targets`, `dossier`, `whatif` and `diff` |
//! | `the_snapshot_holds_what_the_generator_planted` | the generator makes the shape it documents, and its YAML and its values are one catalog |
//! | `the_dense_catalog_is_counted_as_its_traversals_count_it` | `generated-dense`, the harder catalog of the benchmark: every dependency declaration is an edge of D, one large cycle, and what the analysis holds of every blast radius and exposure is what one traversal per node gives, on any number of threads |
//!
//! The tests run at 2,000 entities, which keeps `mise run check` fast. The same checks at the
//! full size (10,000 entities, 40,000 relations) are `full_size`, behind `--ignored`:
//!
//! ```sh
//! cargo test --release -p target-cli --test generated_large -- --ignored
//! ```
//!
//! The scenarios of specs `http-api` and `topology-visualization` that name
//! `generated-large` belong to the beads of the service and of the explorer.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use serde_json::Value;
use target_cli::store::{Selector, SnapshotStore};
use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::metrics::betweenness::Betweenness;
use target_core::metrics::structure::Structure;
use target_core::model::{Content, EdgeClass, Snapshot};
use target_core::normalize::normalize;
use target_core::projection::{DropReason, NodeIx, Projection};
use target_core::whatif::{Removal, WhatIfRequest};
use target_fixtures::generated_large::{Generated, Spec, generate};

/// The size the tests of `mise run check` run at.
const TEST_ENTITIES: usize = 2_000;

const FORMATS: [&str; 3] = ["table", "json", "md"];

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// A generated catalog, ingested by the binary from its entity file.
struct Catalog {
    generated: Generated,
    data_dir: PathBuf,
    /// The directory that holds the `entities.yaml` of the catalog.
    source: PathBuf,
    /// The id of its snapshot.
    id: String,
    /// The id of the snapshot of the same catalog with a few more declarations: the other
    /// side of a diff.
    later: String,
}

/// The binary, with none of the variables it reads set.
fn target() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_target"));
    command
        .env_remove("TARGET_CATALOG_TOKEN")
        .env_remove("TARGET_CATALOG_URL")
        .env_remove("TARGET_DATA_DIR");
    command
}

/// The standard output of a run that must succeed and say nothing on standard error.
fn stdout(command: &mut Command) -> String {
    let output = command.output().expect("the binary runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    assert_eq!(stderr, "");
    String::from_utf8(output.stdout).expect("standard output is UTF-8")
}

/// Writes the catalog of `spec` under `directory` and gives the directory to ingest.
fn write(directory: &Path, spec: &Spec) -> (Generated, PathBuf) {
    let generated = generate(spec).expect("the catalog is generated");
    fs::create_dir_all(directory).expect("the directory is created");
    fs::write(directory.join("entities.yaml"), generated.to_yaml()).expect("the file is written");
    (generated, directory.to_path_buf())
}

/// `target ingest --from-file`: the outcome report.
fn ingest(data_dir: &Path, source: &Path) -> String {
    stdout(
        target()
            .arg("ingest")
            .arg("--from-file")
            .arg(source)
            .arg("--data-dir")
            .arg(data_dir),
    )
}

/// The snapshot id of an outcome report: its first line is `snapshot <id>`.
fn snapshot_id(report: &str) -> String {
    report
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("snapshot "))
        .expect("the report starts with the snapshot id")
        .to_owned()
}

impl Catalog {
    /// Generates and ingests the catalog of `entities` entities in a directory of its own
    /// under Cargo's temporary directory, emptied first.
    fn make(entities: usize) -> Self {
        let root =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("generated-large-{entities}"));
        // Left by an earlier run, if at all.
        let _ = fs::remove_dir_all(&root);
        let data_dir = root.join("data");
        let spec = Spec::sized(entities);
        let (generated, source) = write(&root.join("catalog"), &spec);
        let (_, later_source) = write(
            &root.join("later"),
            &Spec {
                relations: spec.relations + 40,
                ..spec
            },
        );
        let later = snapshot_id(&ingest(&data_dir, &later_source));
        let id = snapshot_id(&ingest(&data_dir, &source));
        assert_ne!(id, later);
        Self {
            generated,
            data_dir,
            source,
            id,
            later,
        }
    }

    fn snapshot(&self) -> Snapshot {
        SnapshotStore::open(&self.data_dir)
            .select(&Selector::parse(&self.id))
            .expect("the snapshot is stored")
            .snapshot
    }

    /// `target <command> --data-dir <dir> <arguments>`.
    fn run(&self, command: &str, arguments: &[&str]) -> String {
        stdout(
            target()
                .arg(command)
                .arg("--data-dir")
                .arg(&self.data_dir)
                .args(arguments),
        )
    }
}

/// The catalog of [`TEST_ENTITIES`] entities, generated and ingested once for every test.
fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::make(TEST_ENTITIES))
}

fn analyse(content: &Content) -> Analysis {
    Analysis::compute(content, &AnalysisConfig::default()).expect("the content has a projection")
}

fn unmasked(projection: &Projection) -> Vec<NodeIx> {
    projection
        .node_indices()
        .filter(|&ix| !projection.is_masked(ix))
        .collect()
}

fn ids(projection: &Projection, nodes: &[NodeIx]) -> BTreeSet<String> {
    nodes
        .iter()
        .map(|&ix| projection.node(ix).id.clone())
        .collect()
}

// ---------------------------------------------------------------------------------------
// The checks, at any size
// ---------------------------------------------------------------------------------------

/// Spec `graph-analytics`, scenario "Blast radius contains the direct dependents".
fn check_blast_radius(catalog: &Catalog) {
    let snapshot = catalog.snapshot();
    let analysis = analyse(&snapshot.content);
    let projection = analysis.projection();
    let mut reach = analysis.reach();
    let targets = unmasked(projection);
    assert!(targets.len() > catalog.generated.spec.entities / 2);

    // (dependent, required): once from the blast radii, once from the exposures.
    let (mut from_blast, mut from_exposure) = (Vec::new(), Vec::new());
    for &v in &targets {
        let blast = reach.blast_radius(v).expect("an unmasked node");
        let fan_in = reach.fan_in(v).expect("an unmasked node");
        for dependent in fan_in.direct.iter().chain(&fan_in.via_excluded) {
            assert!(
                blast.nodes.binary_search(dependent).is_ok(),
                "{} is a direct dependent of {} and is not in its blast radius",
                projection.node(*dependent).id,
                projection.node(v).id
            );
        }
        // What the analysis holds is the count of this set.
        let held = analysis.node(v).expect("a target");
        assert_eq!(held.blast_radius, blast.nodes.len());
        from_blast.extend(blast.nodes.iter().map(|&u| (u, v)));
        let exposure = reach.exposure(v).expect("an unmasked node");
        assert_eq!(held.exposure, exposure.nodes.len());
        from_exposure.extend(exposure.nodes.iter().map(|&required| (v, required)));
    }
    from_blast.sort_unstable();
    from_exposure.sort_unstable();
    assert!(!from_blast.is_empty());
    assert!(
        from_blast == from_exposure,
        "u is in the blast radius of v exactly when v is in the exposure of u"
    );
}

/// The removals the exposure check tries: what the generator planted, and nodes and edges
/// spread over the whole projection.
fn removals(catalog: &Catalog, projection: &Projection) -> Vec<WhatIfRequest> {
    let planted = &catalog.generated.planted;
    let mut nodes: Vec<String> = [
        planted.shared.first(),
        planted.cycles.first().and_then(|cycle| cycle.first()),
        planted.libraries.first(),
        planted.multi_provider_apis.first(),
        planted.self_consumers.first(),
    ]
    .into_iter()
    .flatten()
    .cloned()
    .collect();
    let step = (projection.node_count() / 5).max(1);
    nodes.extend(
        projection
            .node_indices()
            .step_by(step)
            .map(|ix| projection.node(ix).id.clone()),
    );
    let step = (projection.edges().len() / 6).max(1);
    let edges: Vec<String> = projection
        .edges()
        .iter()
        .step_by(step)
        .map(|edge| edge.id.clone())
        .collect();

    let mut requests: Vec<WhatIfRequest> = nodes
        .iter()
        .map(|node| WhatIfRequest {
            remove: vec![node.clone()],
            ..WhatIfRequest::default()
        })
        .collect();
    requests.extend(edges.iter().map(|edge| WhatIfRequest {
        remove_edges: vec![edge.clone()],
        ..WhatIfRequest::default()
    }));
    // Several at once: the planted nodes together, and every sampled edge.
    nodes.truncate(5);
    nodes.sort();
    nodes.dedup();
    requests.push(WhatIfRequest {
        remove: nodes,
        ..WhatIfRequest::default()
    });
    requests.push(WhatIfRequest {
        remove_edges: edges,
        ..WhatIfRequest::default()
    });
    requests
}

/// Spec `graph-analytics`, scenario "Removal never enlarges an exposure".
fn check_removals(catalog: &Catalog) {
    let snapshot = catalog.snapshot();
    let analysis = analyse(&snapshot.content);
    let whole = analysis.projection();
    let mut before = analysis.reach();
    let exposures: Vec<Option<BTreeSet<String>>> = whole
        .node_indices()
        .map(|ix| {
            before
                .transitive_requirements(ix)
                .map(|nodes| ids(whole, &nodes))
        })
        .collect();

    let requests = removals(catalog, whole);
    assert!(requests.len() > 10);
    let mut shrunk = 0;
    for request in &requests {
        let removal = Removal::resolve(&snapshot.content, whole, request)
            .unwrap_or_else(|error| panic!("{request:?}: {error}"));
        let reduced = removal.reduced(&snapshot.content, &analysis, None);
        let part = reduced.projection();
        assert_eq!(
            part.node_count(),
            whole.node_count() - removal.nodes().len()
        );
        let mut after = reduced.reach();
        for ix in part.node_indices() {
            let id = &part.node(ix).id;
            let was = whole.index_of(id).expect("a node of the whole graph");
            assert_eq!(part.is_masked(ix), whole.is_masked(was));
            let Some(exposure) = after.transitive_requirements(ix) else {
                continue;
            };
            let exposure = ids(part, &exposure);
            let exposure_before = exposures[was.0].as_ref().expect("unmasked before");
            assert!(
                exposure.is_subset(exposure_before),
                "the exposure of {id} grew with {request:?}"
            );
            shrunk += usize::from(exposure.len() < exposure_before.len());
        }
    }
    assert!(shrunk > 0, "no removal reduced any exposure");
}

/// Brief §11: an ownership or containment edge never changes a D or U result. Spec
/// `graph-analytics`, scenario "Ownership and containment create no path".
fn check_attribute_edges(catalog: &Catalog) {
    let content = catalog.snapshot().content;
    let mut stripped = content.clone();
    stripped
        .edges
        .retain(|edge| !matches!(edge.class, EdgeClass::Containment | EdgeClass::Ownership));
    let attribute_edges = content.edges.len() - stripped.edges.len();
    assert!(attribute_edges > catalog.generated.spec.entities);

    let config = AnalysisConfig::default();
    let with = Projection::build(&content, &config).expect("a projection");
    let without = Projection::build(&stripped, &config).expect("a projection");
    assert!(with.nodes() == without.nodes(), "nodes");
    assert!(with.edges() == without.edges(), "D");
    assert!(with.pairs() == without.pairs(), "D-simple");
    assert!(with.links() == without.links(), "U");
    assert_eq!(
        with.dropped_for(DropReason::Containment).count()
            + with.dropped_for(DropReason::Ownership).count(),
        attribute_edges
    );

    // Every metric that reads the graph alone is the same: depth, cycles, islands,
    // articulation points, bridges, betweenness, and the size of every reach.
    assert!(Structure::compute(&with) == Structure::compute(&without));
    assert!(Betweenness::compute(&with) == Betweenness::compute(&without));
    let (analysed_with, analysed_without) = (analyse(&content), analyse(&stripped));
    let structure = analysed_with.structure();
    for ix in unmasked(&with) {
        let (a, b) = (
            analysed_with.node(ix).expect("a target"),
            analysed_without.node(ix).expect("a target"),
        );
        assert_eq!(
            (&a.fan_in, &a.fan_out, a.blast_radius, a.exposure, a.depth),
            (&b.fan_in, &b.fan_out, b.blast_radius, b.exposure, b.depth),
            "{}",
            with.node(ix).id
        );
    }

    // No path through an owner or a system: the members of a satellite system share their
    // system and mostly their owner with nothing else, and stay an island of their own.
    let planted = &catalog.generated.planted;
    assert!(planted.satellite_systems.len() >= 2);
    for system in &planted.satellite_systems {
        let system_ref = format!("system:default/{system}");
        let members: Vec<NodeIx> = content
            .nodes
            .iter()
            .filter(|node| node.system.as_deref() == Some(system_ref.as_str()))
            .filter_map(|node| with.index_of(&node.id))
            .collect();
        assert!(!members.is_empty(), "{system} has members");
        let islands: BTreeSet<usize> = members
            .iter()
            .filter_map(|&ix| structure.island_of(ix))
            .collect();
        for island in islands {
            for &member in &structure.islands()[island].members {
                let node = content
                    .nodes
                    .iter()
                    .find(|node| node.id == with.node(member).id)
                    .expect("a node of the content");
                assert!(
                    node.system.is_none() || node.system.as_deref() == Some(system_ref.as_str()),
                    "{} is joined to the satellite {system}",
                    node.id
                );
            }
        }
    }
}

/// The ref of the first row of `target targets`: the greatest blast radius.
fn first_target(catalog: &Catalog) -> String {
    let document: Value = serde_json::from_str(&catalog.run(
        "targets",
        &[
            "--snapshot",
            &catalog.id,
            "--format",
            "json",
            "--list-limit",
            "5",
        ],
    ))
    .expect("the output is JSON");
    document
        .pointer("/data/targets/0/ref")
        .and_then(Value::as_str)
        .expect("the document has a first target")
        .to_owned()
}

/// Spec `graph-analytics`, scenario "Two runs, different thread counts".
fn check_thread_counts(catalog: &Catalog) {
    let run = |threads: &str| {
        catalog.run(
            "targets",
            &[
                "--snapshot",
                &catalog.id,
                "--format",
                "json",
                "--threads",
                threads,
            ],
        )
    };
    let (one, several) = (run("1"), run("4"));
    assert!(one == several, "the two outputs differ");

    // Betweenness values included: the document holds some that are not zero.
    let document: Value = serde_json::from_str(&one).expect("the output is JSON");
    let targets = document
        .pointer("/data/targets")
        .and_then(Value::as_array)
        .expect("the document lists targets");
    let transit = targets
        .iter()
        .filter(|target| {
            target
                .pointer("/betweenness/value")
                .and_then(Value::as_f64)
                .is_some_and(|value| value > 0.0)
        })
        .count();
    assert!(
        transit > targets.len() / 20,
        "{transit} of {}",
        targets.len()
    );
}

/// Brief §11: output is byte-identical across runs. Every analysis command, in every
/// format, twice, and on one thread and on several where the command takes threads.
fn check_every_output(catalog: &Catalog) {
    let target_ref = first_target(catalog);
    let cycle_member = catalog.generated.planted.cycles[0][0].clone();
    let snapshot = catalog.snapshot();
    let projection =
        Projection::build(&snapshot.content, &AnalysisConfig::default()).expect("a projection");
    let edge = projection
        .edges()
        .first()
        .map(|edge| edge.id.replace(' ', ","))
        .expect("D has an edge");

    let on_snapshot = ["--snapshot", catalog.id.as_str()];
    let threaded: [(&str, Vec<&str>); 5] = [
        ("targets", on_snapshot.to_vec()),
        (
            "dossier",
            [&[target_ref.as_str()], &on_snapshot[..]].concat(),
        ),
        (
            "whatif",
            [&["--remove", target_ref.as_str()], &on_snapshot[..]].concat(),
        ),
        (
            "whatif",
            [
                &["--remove", cycle_member.as_str(), "--recompute-betweenness"],
                &on_snapshot[..],
            ]
            .concat(),
        ),
        (
            "whatif",
            [&["--remove-edge", edge.as_str()], &on_snapshot[..]].concat(),
        ),
    ];
    // Every pair of runs whose outputs must be the same bytes.
    let mut pairs: Vec<(&str, Vec<&str>, Vec<&str>)> = Vec::new();
    for format in FORMATS {
        for (command, arguments) in &threaded {
            let with = |threads: &'static str| {
                let mut all = arguments.clone();
                all.extend(["--format", format, "--threads", threads]);
                all
            };
            pairs.push((command, with("1"), with("1")));
            pairs.push((command, with("1"), with("4")));
        }
        let coverage = vec!["--snapshot", catalog.id.as_str(), "--format", format];
        pairs.push(("coverage", coverage.clone(), coverage));
        let diff = vec![
            catalog.id.as_str(),
            catalog.later.as_str(),
            "--format",
            format,
        ];
        pairs.push(("diff", diff.clone(), diff));
    }
    // The runs are independent processes: a few at a time.
    let workers = std::thread::available_parallelism().map_or(2, usize::from);
    for batch in pairs.chunks(workers) {
        std::thread::scope(|scope| {
            for (command, first, second) in batch {
                scope.spawn(move || {
                    let (one, other) = (catalog.run(command, first), catalog.run(command, second));
                    assert!(!one.is_empty(), "{command} {first:?}");
                    assert!(
                        one == other,
                        "{command}: `{first:?}` and `{second:?}` give different bytes"
                    );
                });
            }
        });
    }

    // The diff of the two snapshots is not empty: the later one declares more.
    let report: Value = serde_json::from_str(
        &catalog.run("diff", &[&catalog.id, &catalog.later, "--format", "json"]),
    )
    .expect("the output is JSON");
    let added = report
        .pointer("/data/edges/added")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    assert!(added > 0, "the later snapshot adds edges");
}

/// Brief §11: ingestion is idempotent.
fn check_idempotent_ingest(catalog: &Catalog) {
    let data_dir = catalog.data_dir.with_file_name("data-idempotent");
    let first = ingest(&data_dir, &catalog.source);
    let second = ingest(&data_dir, &catalog.source);
    assert_eq!(snapshot_id(&first), catalog.id);
    assert_eq!(snapshot_id(&second), catalog.id);
    assert!(first.contains("status: stored"), "{first}");
    assert!(second.contains("status: already stored"), "{second}");
    // But for the status line, the two reports are the same.
    let without_status = |report: &str| -> Vec<String> {
        report
            .lines()
            .filter(|line| !line.starts_with("status: "))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(without_status(&first), without_status(&second));
    let stored: Vec<PathBuf> = fs::read_dir(data_dir.join("snapshots"))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(stored.len(), 1, "{stored:?}");
}

/// The snapshot holds the shape the generator documents, and the YAML the binary ingested
/// is the catalog the generator gives as values.
fn check_planted(catalog: &Catalog) {
    let generated = &catalog.generated;
    let planted = &generated.planted;
    let snapshot = catalog.snapshot();
    let content = &snapshot.content;
    assert_eq!(content.nodes.len(), generated.spec.entities);

    let refs: BTreeSet<String> = generated.entities.iter().map(|e| e.entity_ref()).collect();
    let from_values = normalize(&generated.values(), &refs);
    assert!(
        from_values.content == *content,
        "the YAML and the values differ"
    );

    let analysis = analyse(content);
    let projection = analysis.projection();
    let structure = analysis.structure();

    let masked: BTreeSet<String> = projection
        .masked()
        .map(|ix| projection.node(ix).id.clone())
        .collect();
    assert_eq!(masked, planted.libraries.iter().cloned().collect());

    let mut cycles: Vec<Vec<String>> = structure
        .cycles()
        .iter()
        .map(|cycle| ids(projection, &cycle.members).into_iter().collect())
        .collect();
    cycles.sort();
    assert_eq!(cycles, planted.cycles, "the cycles are the planted ones");

    // A sole provider that consumes its API leaves no cycle behind (ADR 0014): the
    // declaration is known by its finding.
    let self_consumers: BTreeSet<String> = content
        .findings
        .iter()
        .filter(|finding| finding.kind == "self-consumption")
        .map(|finding| finding.subject.clone())
        .collect();
    assert_eq!(
        self_consumers,
        planted.self_consumers.iter().cloned().collect()
    );

    let multi: BTreeSet<String> = unmasked(projection)
        .into_iter()
        .filter(|&ix| projection.is_multi_provider_api(ix))
        .map(|ix| projection.node(ix).id.clone())
        .collect();
    assert_eq!(multi, planted.multi_provider_apis.iter().cloned().collect());

    let count = |kind: &str| {
        content
            .findings
            .iter()
            .filter(|finding| finding.kind == kind)
            .count()
    };
    assert_eq!(count("dangling"), planted.dangling_targets.len());
    assert_eq!(
        count("multi-provider-api"),
        planted.multi_provider_apis.len()
    );
    assert_eq!(count("self-consumption"), planted.self_consumers.len());
    assert_eq!(count("undecodable-entity"), 0);

    // Several weak components: the continent, every satellite, every isolated node.
    let islands = structure.islands();
    assert!(islands.len() > planted.satellite_systems.len() + planted.isolated.len());
    assert!(islands[0].members.len() > content.nodes.len() / 2);

    // A skewed fan-in: the greatest is far above the mean, and it is a shared one.
    let fan_in = |ix: NodeIx| analysis.node(ix).map_or(0, |node| node.fan_in.direct.len());
    let targets = unmasked(projection);
    let total: usize = targets.iter().map(|&ix| fan_in(ix)).sum();
    let greatest = targets
        .iter()
        .copied()
        .max_by_key(|&ix| fan_in(ix))
        .expect("a target");
    assert!(fan_in(greatest) * targets.len() > 20 * total);
    assert!(planted.shared.contains(&projection.node(greatest).id));
}

// ---------------------------------------------------------------------------------------
// The tests
// ---------------------------------------------------------------------------------------

#[test]
fn blast_radius_contains_the_direct_dependents() {
    check_blast_radius(catalog());
}

#[test]
fn removal_never_enlarges_an_exposure() {
    check_removals(catalog());
}

#[test]
fn ownership_and_containment_create_no_path() {
    check_attribute_edges(catalog());
}

#[test]
fn two_runs_different_thread_counts() {
    check_thread_counts(catalog());
}

#[test]
fn every_output_is_byte_identical_across_runs_and_thread_counts() {
    check_every_output(catalog());
}

#[test]
fn ingestion_is_idempotent() {
    check_idempotent_ingest(catalog());
}

#[test]
fn the_snapshot_holds_what_the_generator_planted() {
    check_planted(catalog());
}

/// `generated-dense` (`fixtures/README.md`): the catalog the benchmark measures the analysis
/// on where it costs the most. The analysis counts every blast radius and every exposure at
/// once, over the condensation; here each count is held to one traversal of its node, on a
/// catalog whose largest cycle holds a large share of the nodes.
fn check_dense(entities: usize) {
    use target_fixtures::generated_dense;

    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("generated-dense-{entities}"));
    let _ = fs::remove_dir_all(&root);
    let spec = generated_dense::Spec::sized(entities);
    let generated = generated_dense::generate(&spec).expect("the catalog is generated");
    fs::create_dir_all(root.join("catalog")).expect("the directory is created");
    fs::write(root.join("catalog/entities.yaml"), generated.to_yaml())
        .expect("the file is written");
    let data_dir = root.join("data");
    let id = snapshot_id(&ingest(&data_dir, &root.join("catalog")));
    let snapshot = SnapshotStore::open(&data_dir)
        .select(&Selector::parse(&id))
        .expect("the snapshot is stored")
        .snapshot;

    let analysis = analyse(&snapshot.content);
    let projection = analysis.projection();
    // Every Component, API and Resource is a node of D and every dependency declaration an
    // edge of D; nothing is masked and nothing is dropped.
    assert_eq!(projection.node_count(), spec.entities);
    assert_eq!(projection.unmasked_count(), spec.entities);
    assert_eq!(projection.edges().len(), spec.dependencies);
    let largest = analysis
        .structure()
        .cycles()
        .iter()
        .map(|cycle| cycle.members.len())
        .max()
        .unwrap_or(0);
    assert!(
        largest * 20 >= spec.entities,
        "the largest cycle holds {largest} of {} nodes",
        spec.entities
    );

    let mut reach = analysis.reach();
    let mut in_a_blast_radius = 0;
    for ix in projection.node_indices() {
        let id = &projection.node(ix).id;
        let held = analysis.node(ix).expect("a target");
        let blast = reach.blast_radius(ix).expect("an unmasked node");
        assert_eq!(held.blast_radius, blast.nodes.len(), "{id}");
        assert_eq!(
            held.through_multi_provider_api, blast.through_multi_provider_api,
            "{id}"
        );
        let spread = reach.spread(&blast.nodes);
        assert_eq!(held.transitive.systems, spread.systems.ids.len(), "{id}");
        assert_eq!(held.transitive.domains, spread.domains.ids.len(), "{id}");
        assert_eq!(held.transitive.owners, spread.owners.ids.len(), "{id}");
        let exposure = reach.exposure(ix).expect("an unmasked node");
        assert_eq!(held.exposure, exposure.nodes.len(), "{id}");
        in_a_blast_radius += blast.nodes.len();
    }
    // Dense: a node is in the blast radius of many.
    assert!(in_a_blast_radius > 20 * spec.entities);

    // And the same bytes on one thread and on several.
    let targets = |threads: &str| {
        stdout(
            target()
                .args(["targets", "--format", "json", "--threads", threads])
                .arg("--data-dir")
                .arg(&data_dir),
        )
    };
    let one = targets("1");
    assert!(one == targets("4"), "one thread and four give other bytes");
    let document: Value = serde_json::from_str(&one).expect("JSON");
    assert_eq!(document["snapshot"]["id"], id.as_str());
}

#[test]
fn the_dense_catalog_is_counted_as_its_traversals_count_it() {
    check_dense(TEST_ENTITIES);
}

/// Every check above on `generated-large` itself: 10,000 entities, 40,000 declared
/// relations. Minutes on a debug build: run it with `--release`.
#[test]
#[ignore = "the full size: run with --release -- --ignored"]
fn full_size() {
    let catalog = Catalog::make(Spec::large().entities);
    assert_eq!(catalog.generated.spec, Spec::large());
    check_planted(&catalog);
    check_blast_radius(&catalog);
    check_removals(&catalog);
    check_attribute_edges(&catalog);
    check_thread_counts(&catalog);
    check_every_output(&catalog);
    check_idempotent_ingest(&catalog);
    check_dense(target_fixtures::generated_dense::Spec::large().entities);
}
