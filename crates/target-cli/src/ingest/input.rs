//! File input of `target ingest --from-file`: entity YAML, a directory of it, or a canonical
//! graph file. Nothing here touches the network or reads a token.
//!
//! | Path | Read as |
//! |---|---|
//! | a directory | every `*.yaml` and `*.yml` file directly in it, in file-name order, as entity YAML; other files, `expected.json` of a fixture among them, are not read |
//! | a file holding one JSON object with `nodes` or `edges` | a canonical graph file |
//! | any other file | entity YAML |
//!
//! **Entity YAML** is one entity per YAML document, each as
//! `GET /api/catalog/entities/by-query` returns it: `kind`, `metadata`, `spec` and
//! `relations` (`fixtures/README.md`). JSON is YAML, so one entity as JSON is read too. A file
//! counts as entity YAML when at least one of its documents has a `kind` and a `metadata`;
//! its other documents are handed over as they are, and normalization records the ones it
//! cannot read as findings, as it does for a catalog.
//!
//! **A canonical graph file** is one JSON object in the form of the content of a snapshot:
//!
//! | Key | Holds | When absent |
//! |---|---|---|
//! | `nodes` | the node records | required |
//! | `edges` | the edge records | required |
//! | `schemaVersion` | the version of the model schema; must be the one of this tool | this tool's |
//! | `definitions` | the definition record of each API, by node id | none |
//! | `findings` | the findings | none |
//! | `kindCounts` | the number of entities per kind | the nodes, counted per kind |
//!
//! Every edge must join two of its nodes, and every definition must be the one of a node.
//! The `content` of a stored snapshot file is such a file and gives the same snapshot id.
//!
//! The YAML parser runs under the budgets below: a file is untrusted input.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;
use target_core::model::{ApiDefinition, Content, Edge, Finding, ModelError, Node, SCHEMA_VERSION};

/// The largest input file read, in bytes: 256 MiB.
pub const MAX_INPUT_BYTES: u64 = 256 * 1024 * 1024;
/// The most YAML documents, and so entities, one file may hold.
pub const MAX_YAML_DOCUMENTS: usize = 1_000_000;
/// The most YAML parser events, and the most YAML nodes, one file may give.
pub const MAX_YAML_EVENTS: usize = 50_000_000;
/// The deepest nesting of a YAML document.
pub const MAX_YAML_DEPTH: usize = 64;
/// The most YAML anchors, and the most aliases, one file may hold.
pub const MAX_YAML_ALIASES: usize = 10_000;
/// The most parser events recorded under YAML anchors.
pub const MAX_YAML_ANCHOR_EVENTS: usize = 200_000;
/// The most bytes recorded under YAML anchors.
pub const MAX_YAML_ANCHOR_BYTES: usize = 8 * 1024 * 1024;

/// Why a path could not be ingested. Every message names the path.
#[derive(Debug, thiserror::Error)]
pub enum InputError {
    /// The path, or a file of the directory, could not be read.
    #[error("`{}` cannot be read: {source}", path.display())]
    Read {
        /// The path the read failed on.
        path: PathBuf,
        /// What the operating system said.
        source: io::Error,
    },
    /// The file is larger than [`MAX_INPUT_BYTES`].
    #[error("`{}` is too large: {bytes} bytes, the limit is {MAX_INPUT_BYTES}", path.display())]
    TooLarge {
        /// The file.
        path: PathBuf,
        /// Its size.
        bytes: u64,
    },
    /// The file is not UTF-8 text.
    #[error("`{}` is neither entity YAML nor a canonical graph file: it is not UTF-8 text", path.display())]
    NotText {
        /// The file.
        path: PathBuf,
    },
    /// The file is not YAML, or breaks a parsing budget.
    #[error("`{}` is neither entity YAML nor a canonical graph file: {reason}", path.display())]
    Unparseable {
        /// The file.
        path: PathBuf,
        /// What the parser said, on one line.
        reason: String,
    },
    /// The file is YAML and none of its documents is an entity.
    #[error(
        "`{}` is neither entity YAML nor a canonical graph file: no document in it has a `kind` and a `metadata`",
        path.display()
    )]
    NoEntity {
        /// The file.
        path: PathBuf,
    },
    /// The directory holds no YAML file.
    #[error("the directory `{}` holds no `.yaml` or `.yml` file", path.display())]
    NoEntityFile {
        /// The directory.
        path: PathBuf,
    },
    /// The file has the keys of a canonical graph file and is not a valid one.
    #[error("`{}` is not a valid canonical graph file: {reason}", path.display())]
    InvalidGraph {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
}

/// What a path holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileInput {
    /// Catalog entities, in the order of the files and of their documents.
    Entities(Vec<Value>),
    /// A canonical graph, in canonical form.
    Graph(Content),
}

/// A canonical graph file. See the module documentation.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GraphFile {
    schema_version: Option<u32>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    #[serde(default)]
    definitions: BTreeMap<String, ApiDefinition>,
    #[serde(default)]
    findings: Vec<Finding>,
    kind_counts: Option<BTreeMap<String, u64>>,
}

/// Reads what `path` holds.
///
/// # Errors
///
/// An [`InputError`] naming the path when it cannot be read or is neither entity YAML, a
/// directory of it, nor a canonical graph file.
pub fn load(path: &Path) -> Result<FileInput, InputError> {
    let read_error = |source| InputError::Read {
        path: path.to_path_buf(),
        source,
    };
    if !fs::metadata(path).map_err(read_error)?.is_dir() {
        return load_file(path);
    }

    let mut files = Vec::new();
    for entry in fs::read_dir(path).map_err(read_error)? {
        let file = entry.map_err(read_error)?.path();
        let yaml = file
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| matches!(extension, "yaml" | "yml"));
        if yaml && file.is_file() {
            files.push(file);
        }
    }
    if files.is_empty() {
        return Err(InputError::NoEntityFile {
            path: path.to_path_buf(),
        });
    }
    files.sort_unstable();
    let mut entities = Vec::new();
    for file in &files {
        entities.extend(entity_documents(file, &read_text(file)?)?);
    }
    Ok(FileInput::Entities(entities))
}

fn load_file(path: &Path) -> Result<FileInput, InputError> {
    let text = read_text(path)?;
    if text.trim_start().starts_with('{')
        && let Ok(Value::Object(object)) = serde_json::from_str::<Value>(&text)
        && (object.contains_key("nodes") || object.contains_key("edges"))
    {
        return graph(path, Value::Object(object)).map(FileInput::Graph);
    }
    entity_documents(path, &text).map(FileInput::Entities)
}

fn read_text(path: &Path) -> Result<String, InputError> {
    let read_error = |source| InputError::Read {
        path: path.to_path_buf(),
        source,
    };
    let bytes = fs::metadata(path).map_err(read_error)?.len();
    if bytes > MAX_INPUT_BYTES {
        return Err(InputError::TooLarge {
            path: path.to_path_buf(),
            bytes,
        });
    }
    String::from_utf8(fs::read(path).map_err(read_error)?).map_err(|_| InputError::NotText {
        path: path.to_path_buf(),
    })
}

fn yaml_options() -> serde_saphyr::Options {
    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_events: MAX_YAML_EVENTS,
            max_nodes: MAX_YAML_EVENTS,
            max_depth: MAX_YAML_DEPTH,
            max_aliases: MAX_YAML_ALIASES,
            max_anchors: MAX_YAML_ALIASES,
            max_recorded_anchor_events: MAX_YAML_ANCHOR_EVENTS,
            max_recorded_anchor_bytes: MAX_YAML_ANCHOR_BYTES,
            max_documents: MAX_YAML_DOCUMENTS,
            max_total_scalar_bytes: usize::try_from(MAX_INPUT_BYTES).unwrap_or(usize::MAX),
        },
        duplicate_keys: serde_saphyr::DuplicateKeyPolicy::Error,
        with_snippet: false,
    }
}

/// The documents of an entity YAML file.
fn entity_documents(path: &Path, text: &str) -> Result<Vec<Value>, InputError> {
    let documents: Vec<Value> = serde_saphyr::from_multiple_with_options(text, yaml_options())
        .map_err(|error| InputError::Unparseable {
            path: path.to_path_buf(),
            reason: one_line(&error.to_string()),
        })?;
    let is_entity =
        |document: &Value| document.get("kind").is_some() && document.get("metadata").is_some();
    if !documents.iter().any(is_entity) {
        return Err(InputError::NoEntity {
            path: path.to_path_buf(),
        });
    }
    Ok(documents)
}

/// The content a canonical graph file holds, in canonical form.
fn graph(path: &Path, value: Value) -> Result<Content, InputError> {
    let invalid = |reason: String| InputError::InvalidGraph {
        path: path.to_path_buf(),
        reason,
    };
    let file: GraphFile =
        serde_json::from_value(value).map_err(|error| invalid(one_line(&error.to_string())))?;
    if let Some(version) = file.schema_version
        && version != SCHEMA_VERSION
    {
        return Err(invalid(format!(
            "its schemaVersion is {version}, this tool reads {SCHEMA_VERSION}"
        )));
    }
    let ids: BTreeSet<&str> = file.nodes.iter().map(|node| node.id.as_str()).collect();
    for edge in &file.edges {
        for end in [&edge.source, &edge.target] {
            if !ids.contains(end.as_str()) {
                return Err(invalid(format!(
                    "the edge `{}` joins `{end}`, which is not one of its nodes",
                    edge.id
                )));
            }
        }
    }
    if let Some(stray) = file
        .definitions
        .keys()
        .find(|id| !ids.contains(id.as_str()))
    {
        return Err(invalid(format!(
            "the definition of `{stray}` is the one of no node"
        )));
    }
    let kind_counts = file.kind_counts.unwrap_or_else(|| {
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        for node in &file.nodes {
            *counts.entry(node.kind.clone()).or_default() += 1;
        }
        counts
    });
    Content {
        schema_version: SCHEMA_VERSION,
        nodes: file.nodes,
        edges: file.edges,
        definitions: file.definitions,
        findings: file.findings,
        kind_counts,
    }
    .into_canonical()
    .map_err(|error: ModelError| invalid(error.to_string()))
}

/// A message on one line, whatever the parser put in it.
fn one_line(message: &str) -> String {
    message.split_whitespace().collect::<Vec<_>>().join(" ")
}
