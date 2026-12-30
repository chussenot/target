//! The fixture check (`mise run fixtures`): every directory under `fixtures/` holds entity
//! YAML that agrees with its `expected.json` and with the structural rules of
//! `fixtures/README.md`, and every shape fixture is the shape and the island that the
//! conventions of spec `graph-analytics` define.
//!
//! The hand-computed analysis expectations of the shape fixtures (the `analysis` key) are
//! checked in the two modules of `fixtures/`: `analysis` holds them to the entity files and
//! to each other, `scenarios` to the values the scenarios of the spec state.
//!
//! Nothing here normalizes: the checks read the entity files as the catalog API would
//! return them. The tables below are a second transcription of the spec, written by hand,
//! so a slip in an entity file does not pass by agreeing with itself.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[path = "fixtures/analysis.rs"]
mod analysis;
#[path = "fixtures/scenarios.rs"]
mod scenarios;

// ---------------------------------------------------------------------------------------
// The file formats
// ---------------------------------------------------------------------------------------

/// One document of `entities.yaml`: a catalog entity as `GET /entities/by-query` returns it,
/// without the volatile metadata.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Entity {
    #[serde(rename = "apiVersion")]
    api_version: String,
    kind: String,
    metadata: Metadata,
    #[serde(default)]
    spec: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    relations: Vec<Relation>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Metadata {
    name: String,
    namespace: String,
    /// Only where a spec asks for one: `relation-edge-cases` has a title with markup.
    #[serde(default)]
    title: Option<String>,
    /// Only in the fixtures of `ANNOTATED`.
    #[serde(default)]
    annotations: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
struct Relation {
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "targetRef")]
    target_ref: String,
}

/// `expected.json`. `analysis` is held by the shape fixtures: its format and its checks
/// are in `fixtures/analysis.rs`, the values the spec states in `fixtures/scenarios.rs`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    fixture: String,
    catalog: ExpectedCatalog,
    #[serde(default)]
    analysis: Option<analysis::Analysis>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ExpectedCatalog {
    entity_count: usize,
    entity_count_by_kind: BTreeMap<String, usize>,
    entity_refs: Vec<String>,
    relation_count: usize,
    relations: Vec<Triple>,
    dangling_targets: Vec<String>,
}

/// A declared relation: the entity that carries it, its type, its target.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
struct Triple {
    source: String,
    #[serde(rename = "type")]
    kind: String,
    target: String,
}

struct Fixture {
    entities: Vec<Entity>,
    expected: Expected,
}

impl Entity {
    fn entity_ref(&self) -> String {
        format!(
            "{}:{}/{}",
            self.kind.to_lowercase(),
            self.metadata.namespace.to_lowercase(),
            self.metadata.name.to_lowercase()
        )
    }

    fn spec_str(&self, field: &str) -> Option<&str> {
        self.spec.get(field).and_then(serde_json::Value::as_str)
    }
}

impl Fixture {
    fn refs(&self) -> BTreeSet<String> {
        self.entities.iter().map(Entity::entity_ref).collect()
    }

    /// Every relation of the fixture, the carrying entity as source.
    fn triples(&self) -> Vec<Triple> {
        let mut triples: Vec<Triple> = self
            .entities
            .iter()
            .flat_map(|entity| {
                entity.relations.iter().map(|relation| Triple {
                    source: entity.entity_ref(),
                    kind: relation.kind.clone(),
                    target: relation.target_ref.clone(),
                })
            })
            .collect();
        triples.sort();
        triples
    }

    fn entity(&self, entity_ref: &str) -> Option<&Entity> {
        self.entities
            .iter()
            .find(|entity| entity.entity_ref() == entity_ref)
    }
}

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/backstage")
}

/// One fixture directory. A directory without both files is an error.
fn load(name: &str) -> Fixture {
    let path = fixtures_dir().join(name);
    let yaml = fs::read_to_string(path.join("entities.yaml"))
        .unwrap_or_else(|error| panic!("{name}/entities.yaml: {error}"));
    // `real-catalog` is beyond the parser's default budgets: the ones of `target ingest`.
    let options = serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_documents: 1_000_000,
            max_events: 50_000_000,
            max_nodes: 50_000_000,
            max_total_scalar_bytes: 256 * 1024 * 1024,
        },
    };
    let entities: Vec<Entity> = serde_saphyr::from_multiple_with_options(&yaml, options)
        .unwrap_or_else(|error| panic!("{name}/entities.yaml: {error}"));
    let json = fs::read_to_string(path.join("expected.json"))
        .unwrap_or_else(|error| panic!("{name}/expected.json: {error}"));
    let expected: Expected =
        serde_json::from_str(&json).unwrap_or_else(|error| panic!("{name}/expected.json: {error}"));
    Fixture { entities, expected }
}

/// Every fixture directory, by name. Read once: `real-catalog` takes seconds to parse.
fn load_all() -> &'static BTreeMap<String, Fixture> {
    static ALL: std::sync::OnceLock<BTreeMap<String, Fixture>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let listing = fs::read_dir(fixtures_dir()).expect("the fixtures directory exists");
        listing
            .map(|entry| entry.expect("a readable directory entry").path())
            .filter(|path| path.is_dir())
            .map(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .expect("a UTF-8 directory name")
                    .to_owned()
            })
            .map(|name| {
                let fixture = load(&name);
                (name, fixture)
            })
            .collect()
    })
}

/// The shape fixtures only, in the order of the spec.
fn load_shapes() -> Vec<(&'static Shape, Fixture)> {
    SHAPES
        .iter()
        .map(|shape| (shape, load(shape.name)))
        .collect()
}

fn assert_no_failures(failures: &[String]) {
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

// ---------------------------------------------------------------------------------------
// What the catalog does with a declaration (docs/explanation/studies/relation-semantics.md)
// ---------------------------------------------------------------------------------------

/// `spec` field, relation on the declaring entity, relation on the target, default kind of
/// a ref written without one. `dependsOn` and `dependencyOf` have no default kind: the
/// catalog rejects the entity.
const DECLARATIONS: &[(&str, &str, &str, Option<&str>)] = &[
    ("owner", "ownedBy", "ownerOf", Some("group")),
    ("system", "partOf", "hasPart", Some("system")),
    ("domain", "partOf", "hasPart", Some("domain")),
    ("subcomponentOf", "partOf", "hasPart", Some("component")),
    ("subdomainOf", "partOf", "hasPart", Some("domain")),
    ("dependsOn", "dependsOn", "dependencyOf", None),
    ("dependencyOf", "dependencyOf", "dependsOn", None),
    ("providesApis", "providesApi", "apiProvidedBy", Some("api")),
    ("consumesApis", "consumesApi", "apiConsumedBy", Some("api")),
    ("parent", "childOf", "parentOf", Some("group")),
    ("children", "parentOf", "childOf", Some("group")),
    ("memberOf", "memberOf", "hasMember", Some("group")),
    ("members", "hasMember", "memberOf", Some("user")),
];

/// The inverse of a relation type, for the pairs the catalog emits.
fn inverse(relation: &str) -> Option<&'static str> {
    const PAIRS: &[(&str, &str)] = &[
        ("ownedBy", "ownerOf"),
        ("partOf", "hasPart"),
        ("dependsOn", "dependencyOf"),
        ("providesApi", "apiProvidedBy"),
        ("consumesApi", "apiConsumedBy"),
        ("memberOf", "hasMember"),
        ("childOf", "parentOf"),
    ];
    PAIRS.iter().find_map(|(forward, back)| {
        if *forward == relation {
            Some(*back)
        } else if *back == relation {
            Some(*forward)
        } else {
            None
        }
    })
}

/// A ref as written in `spec`, made `kind:namespace/name` in lower case.
fn full_ref(written: &str, default_kind: Option<&str>) -> Result<String, String> {
    let (kind, rest) = match written.split_once(':') {
        Some((kind, rest)) => (kind, rest),
        None => (
            default_kind.ok_or_else(|| format!("`{written}` needs a kind"))?,
            written,
        ),
    };
    let (namespace, name) = rest.split_once('/').unwrap_or(("default", rest));
    Ok(format!("{kind}:{namespace}/{name}").to_lowercase())
}

/// The targets a `spec` field declares: one string or a list of strings.
fn declared_targets(value: &serde_json::Value) -> Vec<&str> {
    match value {
        serde_json::Value::String(target) => vec![target.as_str()],
        serde_json::Value::Array(targets) => targets
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect(),
        _ => Vec::new(),
    }
}

/// The relations the catalog would emit for these entities: the forward relation on the
/// declaring entity, and the inverse on the target when the target exists.
fn derive_relations(fixture: &Fixture) -> Result<Vec<Triple>, String> {
    let refs = fixture.refs();
    let mut derived = BTreeSet::new();
    for entity in &fixture.entities {
        let source = entity.entity_ref();
        for (field, forward, back, default_kind) in DECLARATIONS {
            let Some(value) = entity.spec.get(*field) else {
                continue;
            };
            for written in declared_targets(value) {
                let target = full_ref(written, *default_kind)
                    .map_err(|error| format!("{source} spec.{field}: {error}"))?;
                derived.insert(Triple {
                    source: source.clone(),
                    kind: (*forward).to_owned(),
                    target: target.clone(),
                });
                if refs.contains(&target) {
                    derived.insert(Triple {
                        source: target,
                        kind: (*back).to_owned(),
                        target: source.clone(),
                    });
                }
            }
        }
    }
    Ok(derived.into_iter().collect())
}

// ---------------------------------------------------------------------------------------
// The shapes and the island, from the conventions of spec `graph-analytics`. The last three
// shapes come from the design of the change `experiment-proposals`, section "Fixtures".
// ---------------------------------------------------------------------------------------

/// A Component, API or Resource of a fixture: kind, name, `spec.type` where the spec fixes
/// it, system and owner (the Group name), each absent when not declared.
struct Member {
    kind: &'static str,
    name: &'static str,
    kind_type: Option<&'static str>,
    system: Option<&'static str>,
    owner: Option<&'static str>,
}

/// A declared dependency relation, by entity name: source, relation type, target.
type Declared = (&'static str, &'static str, &'static str);

struct Shape {
    name: &'static str,
    members: &'static [Member],
    declared: &'static [Declared],
    /// The Domain every System of the shape declares, if any.
    domain: Option<&'static str>,
}

const fn service(name: &'static str, system: &'static str, owner: &'static str) -> Member {
    Member {
        kind: "Component",
        name,
        kind_type: Some("service"),
        system: Some(system),
        owner: Some(owner),
    }
}

const fn library(name: &'static str, system: &'static str, owner: &'static str) -> Member {
    Member {
        kind: "Component",
        name,
        kind_type: Some("library"),
        system: Some(system),
        owner: Some(owner),
    }
}

const fn resource(name: &'static str, system: &'static str, owner: &'static str) -> Member {
    Member {
        kind: "Resource",
        name,
        kind_type: None,
        system: Some(system),
        owner: Some(owner),
    }
}

const fn api(name: &'static str, system: &'static str, owner: &'static str) -> Member {
    Member {
        kind: "API",
        name,
        kind_type: None,
        system: Some(system),
        owner: Some(owner),
    }
}

const fn island_member(
    kind: &'static str,
    name: &'static str,
    kind_type: Option<&'static str>,
    owner: Option<&'static str>,
) -> Member {
    Member {
        kind,
        name,
        kind_type,
        system: None,
        owner,
    }
}

/// The model-exercising island, the same in every shape fixture.
const ISLAND_MEMBERS: &[Member] = &[
    island_member("Component", "extra-lib", Some("library"), None),
    island_member(
        "Component",
        "extra-svc",
        Some("service"),
        Some("team-extra"),
    ),
    island_member("API", "extra-api", None, None),
    island_member("Component", "extra-p1", Some("service"), None),
    island_member("Component", "extra-p2", Some("service"), None),
];

const ISLAND_DECLARED: &[Declared] = &[
    ("extra-svc", "dependsOn", "extra-missing"),
    ("extra-p1", "providesApi", "extra-api"),
    ("extra-p2", "providesApi", "extra-api"),
];

/// The island's Group. With the members above, every island entity.
const ISLAND_GROUP: &str = "group:default/team-extra";

/// The one dangling target of every shape fixture.
const DANGLING: &str = "component:default/extra-missing";

const SHAPES: &[Shape] = &[
    Shape {
        name: "linear-chain",
        members: &[
            service("a", "linear-chain", "team-linear-chain"),
            service("b", "linear-chain", "team-linear-chain"),
            service("c", "linear-chain", "team-linear-chain"),
            service("d", "linear-chain", "team-linear-chain"),
        ],
        declared: &[
            ("a", "dependsOn", "b"),
            ("b", "dependsOn", "c"),
            ("c", "dependsOn", "d"),
        ],
        domain: None,
    },
    Shape {
        name: "star",
        members: &[
            resource("h", "star", "team-star"),
            service("s1", "star", "team-star"),
            service("s2", "star", "team-star"),
            service("s3", "star", "team-star"),
            service("s4", "star", "team-star"),
            service("s5", "star", "team-star"),
        ],
        declared: &[
            ("s1", "dependsOn", "h"),
            ("s2", "dependsOn", "h"),
            ("s3", "dependsOn", "h"),
            ("s4", "dependsOn", "h"),
            ("s5", "dependsOn", "h"),
        ],
        domain: None,
    },
    Shape {
        name: "fan-out",
        members: &[
            service("g", "fan-out", "team-fan-out"),
            service("d1", "fan-out", "team-fan-out"),
            service("d2", "fan-out", "team-fan-out"),
            service("d3", "fan-out", "team-fan-out"),
            service("d4", "fan-out", "team-fan-out"),
            service("d5", "fan-out", "team-fan-out"),
        ],
        declared: &[
            ("g", "dependsOn", "d1"),
            ("g", "dependsOn", "d2"),
            ("g", "dependsOn", "d3"),
            ("g", "dependsOn", "d4"),
            ("g", "dependsOn", "d5"),
        ],
        domain: None,
    },
    Shape {
        name: "diamond",
        members: &[
            service("a", "diamond", "team-diamond"),
            service("b", "diamond", "team-diamond"),
            service("c", "diamond", "team-diamond"),
            service("d", "diamond", "team-diamond"),
        ],
        declared: &[
            ("a", "dependsOn", "b"),
            ("a", "dependsOn", "c"),
            ("b", "dependsOn", "d"),
            ("c", "dependsOn", "d"),
        ],
        domain: None,
    },
    Shape {
        name: "shared-database",
        members: &[
            resource("db", "data", "team-data"),
            service("o1", "orders", "team-orders"),
            service("o2", "orders", "team-orders"),
            service("p1", "payments", "team-payments"),
            service("s1", "shipping", "team-shipping"),
            service("w", "storefront", "team-web"),
        ],
        declared: &[
            ("o1", "dependsOn", "db"),
            ("o2", "dependsOn", "db"),
            ("p1", "dependsOn", "db"),
            ("s1", "dependsOn", "db"),
            ("w", "dependsOn", "o1"),
            ("w", "dependsOn", "o2"),
            ("w", "dependsOn", "p1"),
            ("w", "dependsOn", "s1"),
        ],
        domain: Some("retail"),
    },
    Shape {
        name: "bridge",
        members: &[
            service("l1", "left", "team-bridge"),
            service("l2", "left", "team-bridge"),
            service("l3", "left", "team-bridge"),
            service("l4", "left", "team-bridge"),
            service("l5", "left", "team-bridge"),
            service("l6", "left", "team-bridge"),
            service("r1", "right", "team-bridge"),
            service("r2", "right", "team-bridge"),
            service("r3", "right", "team-bridge"),
            service("r4", "right", "team-bridge"),
            service("r5", "right", "team-bridge"),
            service("r6", "right", "team-bridge"),
        ],
        declared: &[
            ("l2", "dependsOn", "l1"),
            ("l3", "dependsOn", "l2"),
            ("l4", "dependsOn", "l3"),
            ("l5", "dependsOn", "l4"),
            ("l6", "dependsOn", "l5"),
            ("l6", "dependsOn", "l1"),
            ("r1", "dependsOn", "r2"),
            ("r2", "dependsOn", "r3"),
            ("r3", "dependsOn", "r4"),
            ("r4", "dependsOn", "r5"),
            ("r5", "dependsOn", "r6"),
            ("r1", "dependsOn", "r6"),
            ("l1", "dependsOn", "r1"),
        ],
        domain: None,
    },
    Shape {
        name: "cycle",
        members: &[
            service("x", "cycle", "team-cycle"),
            service("y", "cycle", "team-cycle"),
            service("z", "cycle", "team-cycle"),
            service("in", "cycle", "team-cycle"),
            service("out", "cycle", "team-cycle"),
        ],
        declared: &[
            ("x", "dependsOn", "y"),
            ("y", "dependsOn", "z"),
            ("z", "dependsOn", "x"),
            ("in", "dependsOn", "x"),
            ("z", "dependsOn", "out"),
        ],
        domain: None,
    },
    Shape {
        name: "disconnected",
        members: &[
            service("a1", "disconnected", "team-disconnected"),
            service("a2", "disconnected", "team-disconnected"),
            service("a3", "disconnected", "team-disconnected"),
            service("b1", "disconnected", "team-disconnected"),
            service("b2", "disconnected", "team-disconnected"),
            service("solo", "disconnected", "team-disconnected"),
        ],
        declared: &[
            ("a1", "dependsOn", "a2"),
            ("a2", "dependsOn", "a3"),
            ("b1", "dependsOn", "b2"),
        ],
        domain: None,
    },
    Shape {
        name: "multi-path",
        members: &[
            service("s", "multi-path", "team-multi-path"),
            service("t", "multi-path", "team-multi-path"),
            service("m", "multi-path", "team-multi-path"),
            service("p", "multi-path", "team-multi-path"),
            service("q", "multi-path", "team-multi-path"),
        ],
        declared: &[
            ("s", "dependsOn", "t"),
            ("s", "dependsOn", "m"),
            ("m", "dependsOn", "t"),
            ("s", "dependsOn", "p"),
            ("p", "dependsOn", "q"),
            ("q", "dependsOn", "t"),
        ],
        domain: None,
    },
    Shape {
        name: "library-pass-through",
        members: &[
            service("svc", "library-pass-through", "team-library-pass-through"),
            library("lib", "library-pass-through", "team-library-pass-through"),
            resource("db", "library-pass-through", "team-library-pass-through"),
            service("app", "library-pass-through", "team-library-pass-through"),
            service("cache", "library-pass-through", "team-library-pass-through"),
            library("lib2", "library-pass-through", "team-library-pass-through"),
            api(
                "mixed-api",
                "library-pass-through",
                "team-library-pass-through",
            ),
        ],
        declared: &[
            ("svc", "dependsOn", "lib"),
            ("lib", "dependsOn", "db"),
            ("app", "dependsOn", "cache"),
            ("app", "dependsOn", "lib2"),
            ("lib2", "dependsOn", "cache"),
            ("svc", "providesApi", "mixed-api"),
            ("lib", "providesApi", "mixed-api"),
        ],
        domain: None,
    },
    Shape {
        name: "self-consumption",
        members: &[
            api("own-api", "alpha", "team-alpha"),
            service("svc", "alpha", "team-alpha"),
            service("c1", "alpha", "team-alpha"),
            service("c2", "beta", "team-beta"),
            api("dep-api", "self-consumption", "team-self-consumption"),
            service("dep-svc", "self-consumption", "team-self-consumption"),
            api("pair-api", "self-consumption", "team-self-consumption"),
            service("p1", "self-consumption", "team-self-consumption"),
            service("p2", "self-consumption", "team-self-consumption"),
        ],
        declared: &[
            ("svc", "providesApi", "own-api"),
            ("svc", "consumesApi", "own-api"),
            ("c1", "consumesApi", "own-api"),
            ("c2", "consumesApi", "own-api"),
            ("dep-svc", "providesApi", "dep-api"),
            ("dep-svc", "dependsOn", "dep-api"),
            ("p1", "providesApi", "pair-api"),
            ("p2", "providesApi", "pair-api"),
            ("p1", "consumesApi", "pair-api"),
        ],
        domain: None,
    },
    Shape {
        name: "workload-hints",
        members: &[
            service("u1", "web", "team-web"),
            service("u2", "web", "team-web"),
            service("u3", "web", "team-web"),
            service("u4", "mobile", "team-mobile"),
            service("u5", "mobile", "team-mobile"),
            service("hub-selector", "web", "team-web"),
            service("hub-id", "web", "team-web"),
            service("hub-both", "web", "team-web"),
            service("hub-name", "web", "team-web"),
            service("hub-empty", "web", "team-web"),
            service("hub-set", "web", "team-web"),
            service("hub-multi", "web", "team-web"),
            service("hub-invalid", "web", "team-web"),
            service("hub-cluster", "web", "team-web"),
            api("hub-api", "web", "team-web"),
        ],
        declared: &[
            ("u1", "dependsOn", "hub-selector"),
            ("u1", "dependsOn", "hub-id"),
            ("u1", "dependsOn", "hub-both"),
            ("u1", "dependsOn", "hub-name"),
            ("u1", "dependsOn", "hub-empty"),
            ("u1", "dependsOn", "hub-set"),
            ("u1", "dependsOn", "hub-multi"),
            ("u1", "dependsOn", "hub-invalid"),
            ("u1", "dependsOn", "hub-cluster"),
            ("u2", "dependsOn", "hub-selector"),
            ("u2", "dependsOn", "hub-id"),
            ("u2", "dependsOn", "hub-both"),
            ("u2", "dependsOn", "hub-name"),
            ("u2", "dependsOn", "hub-empty"),
            ("u2", "dependsOn", "hub-set"),
            ("u2", "dependsOn", "hub-multi"),
            ("u2", "dependsOn", "hub-invalid"),
            ("u2", "dependsOn", "hub-cluster"),
            ("u3", "dependsOn", "hub-selector"),
            ("u3", "dependsOn", "hub-id"),
            ("u3", "dependsOn", "hub-both"),
            ("u3", "dependsOn", "hub-name"),
            ("u3", "dependsOn", "hub-empty"),
            ("u3", "dependsOn", "hub-set"),
            ("u3", "dependsOn", "hub-multi"),
            ("u3", "dependsOn", "hub-invalid"),
            ("u3", "dependsOn", "hub-cluster"),
            ("u4", "dependsOn", "hub-selector"),
            ("u4", "dependsOn", "hub-id"),
            ("u4", "dependsOn", "hub-both"),
            ("u4", "dependsOn", "hub-name"),
            ("u4", "dependsOn", "hub-empty"),
            ("u4", "dependsOn", "hub-set"),
            ("u4", "dependsOn", "hub-multi"),
            ("u4", "dependsOn", "hub-invalid"),
            ("u4", "dependsOn", "hub-cluster"),
            ("u5", "dependsOn", "hub-selector"),
            ("u5", "dependsOn", "hub-id"),
            ("u5", "dependsOn", "hub-both"),
            ("u5", "dependsOn", "hub-name"),
            ("u5", "dependsOn", "hub-empty"),
            ("u5", "dependsOn", "hub-set"),
            ("u5", "dependsOn", "hub-multi"),
            ("u5", "dependsOn", "hub-invalid"),
            ("u5", "dependsOn", "hub-cluster"),
            ("hub-selector", "providesApi", "hub-api"),
        ],
        domain: None,
    },
    Shape {
        name: "workload-hints-changed",
        members: &[
            service("u1", "web", "team-web"),
            service("u2", "web", "team-web"),
            service("u3", "web", "team-web"),
            service("u4", "mobile", "team-mobile"),
            service("u5", "mobile", "team-mobile"),
            service("hub-selector", "web", "team-web"),
            service("hub-id", "web", "team-web"),
            service("hub-name", "web", "team-web"),
            service("hub-empty", "web", "team-web"),
            service("hub-set", "web", "team-web"),
            service("hub-multi", "web", "team-web"),
            service("hub-invalid", "web", "team-web"),
            service("hub-cluster", "web", "team-web"),
            api("hub-api", "web", "team-web"),
        ],
        declared: &[
            ("u1", "dependsOn", "hub-selector"),
            ("u1", "dependsOn", "hub-id"),
            ("u1", "dependsOn", "hub-name"),
            ("u1", "dependsOn", "hub-empty"),
            ("u1", "dependsOn", "hub-set"),
            ("u1", "dependsOn", "hub-multi"),
            ("u1", "dependsOn", "hub-invalid"),
            ("u1", "dependsOn", "hub-cluster"),
            ("u2", "dependsOn", "hub-selector"),
            ("u2", "dependsOn", "hub-id"),
            ("u2", "dependsOn", "hub-name"),
            ("u2", "dependsOn", "hub-empty"),
            ("u2", "dependsOn", "hub-set"),
            ("u2", "dependsOn", "hub-multi"),
            ("u2", "dependsOn", "hub-invalid"),
            ("u2", "dependsOn", "hub-cluster"),
            ("u3", "dependsOn", "hub-selector"),
            ("u3", "dependsOn", "hub-id"),
            ("u3", "dependsOn", "hub-name"),
            ("u3", "dependsOn", "hub-empty"),
            ("u3", "dependsOn", "hub-set"),
            ("u3", "dependsOn", "hub-multi"),
            ("u3", "dependsOn", "hub-invalid"),
            ("u3", "dependsOn", "hub-cluster"),
            ("u4", "dependsOn", "hub-selector"),
            ("u4", "dependsOn", "hub-id"),
            ("u4", "dependsOn", "hub-name"),
            ("u4", "dependsOn", "hub-empty"),
            ("u4", "dependsOn", "hub-set"),
            ("u4", "dependsOn", "hub-multi"),
            ("u4", "dependsOn", "hub-invalid"),
            ("u4", "dependsOn", "hub-cluster"),
            ("u5", "dependsOn", "hub-selector"),
            ("u5", "dependsOn", "hub-name"),
            ("u5", "dependsOn", "hub-empty"),
            ("u5", "dependsOn", "hub-set"),
            ("u5", "dependsOn", "hub-multi"),
            ("u5", "dependsOn", "hub-invalid"),
            ("u5", "dependsOn", "hub-cluster"),
            ("hub-selector", "providesApi", "hub-api"),
        ],
        domain: None,
    },
    Shape {
        name: "proposal-rows",
        members: &[
            service("web", "storefront", "team-web"),
            service("mobile", "apps", "team-apps"),
            service("orders", "storefront", "team-web"),
            service("pay-a", "storefront", "team-web"),
            service("pay-b", "storefront", "team-web"),
            api("orders-api", "storefront", "team-web"),
            api("pay-api", "storefront", "team-web"),
            api("orphan-api", "storefront", "team-web"),
            resource("cache", "storefront", "team-web"),
            resource("ledger", "storefront", "team-web"),
        ],
        declared: &[
            ("web", "consumesApi", "orders-api"),
            ("web", "consumesApi", "pay-api"),
            ("web", "consumesApi", "orphan-api"),
            ("web", "dependsOn", "cache"),
            ("web", "dependsOn", "ledger"),
            ("mobile", "consumesApi", "orders-api"),
            ("mobile", "consumesApi", "pay-api"),
            ("mobile", "consumesApi", "orphan-api"),
            ("mobile", "dependsOn", "cache"),
            ("mobile", "dependsOn", "ledger"),
            ("orders", "providesApi", "orders-api"),
            ("pay-a", "providesApi", "pay-api"),
            ("pay-b", "providesApi", "pay-api"),
        ],
        domain: None,
    },
];

/// The entities that carry annotations, by fixture: no other fixture has one. Each
/// annotation is its key after `backstage.io/kubernetes-` and its text.
const ANNOTATED: &[(&str, &[Annotated])] = &[
    (
        "workload-hints",
        &[
            (
                "component:default/hub-selector",
                &[
                    ("label-selector", "app=hub-selector"),
                    ("namespace", "shop"),
                ],
            ),
            ("component:default/hub-id", &[("id", "hub-id-workload")]),
            (
                "component:default/hub-both",
                &[
                    ("id", "hub-both-workload"),
                    ("label-selector", "app=hub-both"),
                ],
            ),
            (
                "component:default/hub-empty",
                &[("label-selector", ""), ("namespace", "")],
            ),
            (
                "component:default/hub-set",
                &[("label-selector", "app in (hub-set, hub-set-canary)")],
            ),
            (
                "component:default/hub-multi",
                &[("label-selector", "app=hub-multi,tier=web")],
            ),
            (
                "component:default/hub-invalid",
                &[("label-selector", "app=hub invalid!")],
            ),
            (
                "component:default/hub-cluster",
                &[
                    ("cluster", "prd-eu"),
                    ("label-selector", "app=hub-cluster"),
                    ("namespace", "shop"),
                ],
            ),
        ],
    ),
    (
        "workload-hints-changed",
        &[
            (
                "component:default/hub-selector",
                &[
                    ("label-selector", "app=hub-selector"),
                    ("namespace", "shop"),
                ],
            ),
            ("component:default/hub-id", &[("id", "hub-id-workload")]),
            (
                "component:default/hub-empty",
                &[("label-selector", ""), ("namespace", "")],
            ),
            (
                "component:default/hub-set",
                &[("label-selector", "app in (hub-set, hub-set-canary)")],
            ),
            (
                "component:default/hub-multi",
                &[("label-selector", "app=hub-multi,tier=web")],
            ),
            (
                "component:default/hub-invalid",
                &[("label-selector", "app=hub invalid!")],
            ),
            (
                "component:default/hub-cluster",
                &[
                    ("cluster", "prd-eu"),
                    ("label-selector", "app=hub-cluster"),
                    ("namespace", "shop"),
                ],
            ),
        ],
    ),
    (
        "proposal-rows",
        &[
            (
                "component:default/orders",
                &[("label-selector", "app=orders"), ("namespace", "shop")],
            ),
            (
                "resource:default/cache",
                &[("label-selector", "app=cache"), ("namespace", "data")],
            ),
        ],
    ),
];

type Annotated = (&'static str, &'static [(&'static str, &'static str)]);

const DEPENDENCY_RELATIONS: &[&str] = &[
    "dependsOn",
    "dependencyOf",
    "providesApi",
    "apiProvidedBy",
    "consumesApi",
    "apiConsumedBy",
];

const FORWARD_DEPENDENCY_RELATIONS: &[&str] = &["dependsOn", "providesApi", "consumesApi"];

fn member_ref(member: &Member) -> String {
    format!("{}:default/{}", member.kind.to_lowercase(), member.name)
}

fn island_refs() -> BTreeSet<String> {
    let mut refs: BTreeSet<String> = ISLAND_MEMBERS.iter().map(member_ref).collect();
    refs.insert(ISLAND_GROUP.to_owned());
    refs
}

/// The entities of a fixture that are Components, APIs or Resources, island left out or
/// kept alone.
fn members_of(fixture: &Fixture, island: bool) -> Vec<&Entity> {
    let island_refs = island_refs();
    fixture
        .entities
        .iter()
        .filter(|entity| matches!(entity.kind.as_str(), "Component" | "API" | "Resource"))
        .filter(|entity| island_refs.contains(&entity.entity_ref()) == island)
        .collect()
}

/// Compares the Components, APIs and Resources and their declared dependency relations
/// with a table of the spec.
fn check_members(
    fixture_name: &str,
    fixture: &Fixture,
    island: bool,
    members: &[Member],
    declared: &[Declared],
    failures: &mut Vec<String>,
) {
    let found = members_of(fixture, island);
    let found_refs: BTreeSet<String> = found.iter().map(|entity| entity.entity_ref()).collect();
    let wanted_refs: BTreeSet<String> = members.iter().map(member_ref).collect();
    if found_refs != wanted_refs {
        failures.push(format!(
            "{fixture_name}: entities are {found_refs:?}, the spec defines {wanted_refs:?}"
        ));
    }

    let refs = fixture.refs();
    for member in members {
        let Some(entity) = fixture.entity(&member_ref(member)) else {
            continue;
        };
        let name = member.name;
        if member.kind_type.is_some() && entity.spec_str("type") != member.kind_type {
            failures.push(format!(
                "{fixture_name}: {name} has type {:?}, the spec says {:?}",
                entity.spec_str("type"),
                member.kind_type
            ));
        }
        for (field, kind, wanted) in [
            ("system", "system", member.system),
            ("owner", "group", member.owner),
        ] {
            let found = entity
                .spec_str(field)
                .map(|written| full_ref(written, Some(kind)));
            let wanted = wanted.map(|name| format!("{kind}:default/{name}"));
            match (&found, &wanted) {
                (None, None) => {}
                (Some(Ok(found)), Some(wanted)) if found == wanted => {
                    if !refs.contains(found) {
                        failures.push(format!(
                            "{fixture_name}: {name} declares {field} {found}, which is not an entity"
                        ));
                    }
                }
                _ => failures.push(format!(
                    "{fixture_name}: {name} declares {field} {found:?}, the spec says {wanted:?}"
                )),
            }
        }
    }

    let kind_of: BTreeMap<&str, &str> = members
        .iter()
        .map(|member| (member.name, member.kind))
        .collect();
    let wanted: BTreeSet<Triple> = declared
        .iter()
        .map(|(source, relation, target)| {
            let target_kind = kind_of.get(target).copied().unwrap_or("Component");
            Triple {
                source: format!("component:default/{source}"),
                kind: (*relation).to_owned(),
                target: format!("{}:default/{target}", target_kind.to_lowercase()),
            }
        })
        .collect();
    let found: BTreeSet<Triple> = fixture
        .triples()
        .into_iter()
        .filter(|triple| found_refs.contains(&triple.source))
        .filter(|triple| FORWARD_DEPENDENCY_RELATIONS.contains(&triple.kind.as_str()))
        .collect();
    for missing in wanted.difference(&found) {
        failures.push(format!(
            "{fixture_name}: the spec defines {missing:?}, absent"
        ));
    }
    for extra in found.difference(&wanted) {
        failures.push(format!(
            "{fixture_name}: {extra:?} is not in the spec's shape"
        ));
    }
}

// ---------------------------------------------------------------------------------------
// Every fixture
// ---------------------------------------------------------------------------------------

#[test]
fn every_shape_fixture_is_present() {
    let all = load_all();
    let missing: Vec<&str> = SHAPES
        .iter()
        .map(|shape| shape.name)
        .filter(|name| !all.contains_key(*name))
        .collect();
    assert!(missing.is_empty(), "missing fixtures: {missing:?}");
    assert_eq!(SHAPES.len(), 14);
}

#[test]
fn entities_match_expected_json() {
    let mut failures = Vec::new();
    for (name, fixture) in load_all() {
        let expected = &fixture.expected.catalog;
        if fixture.expected.fixture != *name {
            failures.push(format!(
                "{name}: expected.json names the fixture `{}`",
                fixture.expected.fixture
            ));
        }

        let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
        for entity in &fixture.entities {
            *by_kind.entry(entity.kind.clone()).or_default() += 1;
        }
        if fixture.entities.len() != expected.entity_count {
            failures.push(format!(
                "{name}: {} entities, expected.json says {}",
                fixture.entities.len(),
                expected.entity_count
            ));
        }
        if by_kind != expected.entity_count_by_kind {
            failures.push(format!(
                "{name}: entities by kind are {by_kind:?}, expected.json says {:?}",
                expected.entity_count_by_kind
            ));
        }

        let mut refs: Vec<String> = fixture.entities.iter().map(Entity::entity_ref).collect();
        refs.sort();
        if refs != expected.entity_refs {
            failures.push(format!(
                "{name}: entity refs are {refs:?}, expected.json says {:?}",
                expected.entity_refs
            ));
        }

        let triples = fixture.triples();
        if triples.len() != expected.relation_count {
            failures.push(format!(
                "{name}: {} relations, expected.json says {}",
                triples.len(),
                expected.relation_count
            ));
        }
        if triples != expected.relations {
            let found: BTreeSet<&Triple> = triples.iter().collect();
            let wanted: BTreeSet<&Triple> = expected.relations.iter().collect();
            failures.push(format!(
                "{name}: relations differ from expected.json (it must be sorted too): \
                 only in the entities {:?}, only in expected.json {:?}",
                found.difference(&wanted).collect::<Vec<_>>(),
                wanted.difference(&found).collect::<Vec<_>>()
            ));
        }

        let existing = fixture.refs();
        let dangling: BTreeSet<String> = triples
            .iter()
            .filter(|triple| !existing.contains(&triple.target))
            .map(|triple| triple.target.clone())
            .collect();
        let dangling: Vec<String> = dangling.into_iter().collect();
        if dangling != expected.dangling_targets {
            failures.push(format!(
                "{name}: dangling targets are {dangling:?}, expected.json says {:?}",
                expected.dangling_targets
            ));
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn entity_refs_are_unique() {
    let mut failures = Vec::new();
    for (name, fixture) in load_all() {
        let mut seen = BTreeSet::new();
        for entity in &fixture.entities {
            if !seen.insert(entity.entity_ref()) {
                failures.push(format!("{name}: {} occurs twice", entity.entity_ref()));
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn entities_are_catalog_entities_in_the_default_namespace() {
    let mut failures = Vec::new();
    for (name, fixture) in load_all() {
        for entity in &fixture.entities {
            if entity.api_version != "backstage.io/v1alpha1" {
                failures.push(format!(
                    "{name}: {} has apiVersion {}",
                    entity.entity_ref(),
                    entity.api_version
                ));
            }
            if entity.metadata.namespace != "default" {
                failures.push(format!(
                    "{name}: {} is not in the default namespace",
                    entity.entity_ref()
                ));
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn annotations_are_those_of_the_table_and_no_other() {
    let mut failures = Vec::new();
    for (name, fixture) in load_all() {
        let wanted: BTreeMap<String, BTreeMap<String, String>> = ANNOTATED
            .iter()
            .filter(|(annotated, _)| annotated == name)
            .flat_map(|(_, entities)| *entities)
            .map(|(entity_ref, annotations)| {
                let annotations = annotations
                    .iter()
                    .map(|(key, text)| {
                        (format!("backstage.io/kubernetes-{key}"), (*text).to_owned())
                    })
                    .collect();
                ((*entity_ref).to_owned(), annotations)
            })
            .collect();
        let found: BTreeMap<String, BTreeMap<String, String>> = fixture
            .entities
            .iter()
            .filter(|entity| !entity.metadata.annotations.is_empty())
            .map(|entity| (entity.entity_ref(), entity.metadata.annotations.clone()))
            .collect();
        if found != wanted {
            failures.push(format!(
                "{name}: the annotations are {found:?}, the table says {wanted:?}"
            ));
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn every_relation_source_is_the_entity_carrying_it() {
    let mut failures = Vec::new();
    for (name, fixture) in load_all() {
        let carried: BTreeSet<Triple> = fixture.triples().into_iter().collect();
        let refs = fixture.refs();
        for triple in &fixture.expected.catalog.relations {
            if !refs.contains(&triple.source) {
                failures.push(format!(
                    "{name}: expected.json gives a relation the source {}, which is not an entity",
                    triple.source
                ));
            } else if !carried.contains(triple) {
                failures.push(format!(
                    "{name}: {} does not carry {} to {}",
                    triple.source, triple.kind, triple.target
                ));
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn relation_targets_are_full_lower_case_refs() {
    let mut failures = Vec::new();
    for (name, fixture) in load_all() {
        for triple in fixture.triples() {
            let full = full_ref(&triple.target, None);
            if full.as_deref() != Ok(triple.target.as_str()) || !triple.target.contains('/') {
                failures.push(format!(
                    "{name}: {} has the targetRef `{}`, not `kind:namespace/name` in lower case",
                    triple.source, triple.target
                ));
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn relations_are_sorted_by_type_then_target_without_duplicates() {
    let mut failures = Vec::new();
    for (name, fixture) in load_all() {
        for entity in &fixture.entities {
            let in_order = entity
                .relations
                .windows(2)
                .all(|pair| matches!(pair, [first, second] if first < second));
            if !in_order {
                failures.push(format!(
                    "{name}: the relations of {} are not sorted or repeat",
                    entity.entity_ref()
                ));
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn relation_pairs_are_symmetric_except_for_dangling_targets() {
    let mut failures = Vec::new();
    for (name, fixture) in load_all() {
        let triples = fixture.triples();
        let carried: BTreeSet<&Triple> = triples.iter().collect();
        let refs = fixture.refs();
        let dangling = &fixture.expected.catalog.dangling_targets;
        for triple in &triples {
            if !refs.contains(&triple.target) {
                if !dangling.contains(&triple.target) {
                    failures.push(format!(
                        "{name}: {} {} {}: the target is neither an entity nor a dangling target",
                        triple.source, triple.kind, triple.target
                    ));
                }
                continue;
            }
            let Some(back) = inverse(&triple.kind) else {
                continue;
            };
            let mirrored = Triple {
                source: triple.target.clone(),
                kind: back.to_owned(),
                target: triple.source.clone(),
            };
            if !carried.contains(&mirrored) {
                failures.push(format!(
                    "{name}: {} {} {} has no {back} on the target",
                    triple.source, triple.kind, triple.target
                ));
            }
        }
        for target in dangling {
            if refs.contains(target) {
                failures.push(format!("{name}: dangling target {target} is an entity"));
            }
        }
    }
    assert_no_failures(&failures);
}

// ---------------------------------------------------------------------------------------
// The shape fixtures
// ---------------------------------------------------------------------------------------

#[test]
fn relations_are_those_the_catalog_derives_from_spec() {
    let mut failures = Vec::new();
    for (shape, fixture) in load_shapes() {
        let name = shape.name;
        let derived = match derive_relations(&fixture) {
            Ok(derived) => derived,
            Err(error) => {
                failures.push(format!("{name}: {error}"));
                continue;
            }
        };
        let derived: BTreeSet<Triple> = derived.into_iter().collect();
        let carried: BTreeSet<Triple> = fixture.triples().into_iter().collect();
        for missing in derived.difference(&carried) {
            failures.push(format!(
                "{name}: spec declares {missing:?}, absent from relations"
            ));
        }
        for extra in carried.difference(&derived) {
            failures.push(format!("{name}: {extra:?} matches no spec declaration"));
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn shapes_are_those_of_the_spec() {
    let mut failures = Vec::new();
    for (shape, fixture) in load_shapes() {
        check_members(
            shape.name,
            &fixture,
            false,
            shape.members,
            shape.declared,
            &mut failures,
        );

        // The Systems and Groups the shape names exist, and nothing else does.
        let mut wanted: BTreeSet<String> = island_refs();
        for member in shape.members {
            wanted.insert(member_ref(member));
            wanted.extend(member.system.map(|name| format!("system:default/{name}")));
            wanted.extend(member.owner.map(|name| format!("group:default/{name}")));
        }
        wanted.extend(shape.domain.map(|name| format!("domain:default/{name}")));
        let found = fixture.refs();
        if found != wanted {
            failures.push(format!(
                "{}: only in the fixture {:?}, only in the spec {:?}",
                shape.name,
                found.difference(&wanted).collect::<Vec<_>>(),
                wanted.difference(&found).collect::<Vec<_>>()
            ));
        }

        // Every System of the shape is in the shape's Domain, or in none.
        for entity in &fixture.entities {
            if entity.kind != "System" {
                continue;
            }
            let found = entity.spec_str("domain");
            if found != shape.domain {
                failures.push(format!(
                    "{}: system {} declares domain {found:?}, the spec says {:?}",
                    shape.name, entity.metadata.name, shape.domain
                ));
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn island_is_present_and_identical_in_every_shape_fixture() {
    let mut failures = Vec::new();
    let island_refs = island_refs();
    let mut first: Option<(&str, Vec<Entity>)> = None;
    for (shape, fixture) in load_shapes() {
        let name = shape.name;
        check_members(
            name,
            &fixture,
            true,
            ISLAND_MEMBERS,
            ISLAND_DECLARED,
            &mut failures,
        );
        let mut island: Vec<Entity> = fixture
            .entities
            .iter()
            .filter(|entity| island_refs.contains(&entity.entity_ref()))
            .cloned()
            .collect();
        island.sort_by_key(Entity::entity_ref);
        let found: BTreeSet<String> = island.iter().map(Entity::entity_ref).collect();
        if found != island_refs {
            failures.push(format!("{name}: the island holds {found:?}"));
        }
        if fixture.expected.catalog.dangling_targets != [DANGLING] {
            failures.push(format!(
                "{name}: dangling targets are {:?}, the island has exactly {DANGLING}",
                fixture.expected.catalog.dangling_targets
            ));
        }
        match &first {
            None => first = Some((name, island)),
            Some((first_name, first_island)) => {
                if island != *first_island {
                    failures.push(format!(
                        "{name}: the island differs from the island of {first_name}"
                    ));
                }
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn island_has_no_library_relation_and_one_owner() {
    let mut failures = Vec::new();
    for (shape, fixture) in load_shapes() {
        let name = shape.name;
        let lib = fixture.entity("component:default/extra-lib");
        if lib.is_some_and(|lib| !lib.relations.is_empty()) {
            failures.push(format!("{name}: extra-lib carries a relation"));
        }
        let owned: Vec<Triple> = fixture
            .triples()
            .into_iter()
            .filter(|triple| triple.kind == "ownedBy" && triple.target == ISLAND_GROUP)
            .collect();
        let owned_sources: Vec<&str> = owned.iter().map(|triple| triple.source.as_str()).collect();
        if owned_sources != ["component:default/extra-svc"] {
            failures.push(format!(
                "{name}: {ISLAND_GROUP} owns {owned_sources:?}, the spec says extra-svc only"
            ));
        }
        // The pair is carried from both sides: `providesApi` on the provider and
        // `apiProvidedBy` on the API.
        let api = fixture.entity("api:default/extra-api");
        let provided_by: Vec<&str> = api
            .map(|api| {
                api.relations
                    .iter()
                    .filter(|relation| relation.kind == "apiProvidedBy")
                    .map(|relation| relation.target_ref.as_str())
                    .collect()
            })
            .unwrap_or_default();
        if provided_by != ["component:default/extra-p1", "component:default/extra-p2"] {
            failures.push(format!(
                "{name}: extra-api is apiProvidedBy {provided_by:?}"
            ));
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn no_relation_joins_the_island_and_the_shape() {
    let mut failures = Vec::new();
    let island_refs = island_refs();
    for (shape, fixture) in load_shapes() {
        for triple in fixture.triples() {
            if triple.target == DANGLING {
                continue;
            }
            let source_in_island = island_refs.contains(&triple.source);
            let target_in_island = island_refs.contains(&triple.target);
            if source_in_island != target_in_island {
                let class = if DEPENDENCY_RELATIONS.contains(&triple.kind.as_str()) {
                    "dependency relation"
                } else {
                    "relation"
                };
                failures.push(format!(
                    "{}: the {class} {} {} {} joins the island and the shape",
                    shape.name, triple.source, triple.kind, triple.target
                ));
            }
        }
    }
    assert_no_failures(&failures);
}

/// Spec `canonical-graph-model`, scenario "Declaration on the source side", needs this
/// spelling in the entity file.
#[test]
fn linear_chain_a_declares_b_without_a_namespace() {
    let all = load_all();
    let fixture = all.get("linear-chain").expect("fixture linear-chain");
    let a = fixture
        .entity("component:default/a")
        .expect("component a of linear-chain");
    assert_eq!(
        a.spec.get("dependsOn"),
        Some(&serde_json::json!(["component:b"]))
    );
    let b = fixture
        .entity("component:default/b")
        .expect("component b of linear-chain");
    assert!(!b.spec.contains_key("dependencyOf"));
}

#[test]
fn every_api_carries_an_inline_definition() {
    let mut failures = Vec::new();
    for (shape, fixture) in load_shapes() {
        for entity in &fixture.entities {
            if entity.kind == "API" && entity.spec_str("definition").is_none_or(str::is_empty) {
                failures.push(format!(
                    "{}: API {} has no definition text",
                    shape.name, entity.metadata.name
                ));
            }
        }
    }
    assert_no_failures(&failures);
}
