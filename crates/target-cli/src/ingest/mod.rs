//! `target ingest`: reads a catalog or files, normalizes what it read and stores one
//! snapshot (`docs/explanation/architecture.md` §3, specs `catalog-ingestion` and `snapshot-management`).
//!
//! | Source | Steps |
//! |---|---|
//! | a catalog URL | the catalog client makes its two passes; the entities, the refs that exist and the entities that could not be decoded go to `normalize` |
//! | entity YAML, or a directory of it | the documents are split as the client's two passes would split them, then go to the same `normalize` |
//! | a canonical graph file | the content is taken as it is, with no raw entity |
//!
//! Then the snapshot store writes the snapshot, records its last-seen time, moves `latest`
//! and applies retention. Nothing is written before the whole input was read: a failed
//! ingest leaves the data directory as it was.
//!
//! The same entities give the same snapshot id whichever way they were read. The catalog
//! URL, or the literal `file`, goes to the metadata, outside the id.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::PathBuf;

use serde_json::Value;
use target_core::model::{CATALOG_URL_FILE, Content, SnapshotId};
use target_core::normalize::{Normalized, entity_ref, normalize_with_undecoded};

use crate::catalog::{
    CatalogClient, CatalogError, CatalogFetch, CatalogToken, FETCHED_KINDS, FetchOptions,
    FetchReport, TokioSleeper,
};
use crate::store::{Clock, Origin, SnapshotStore, StoreError, Timestamp};

pub mod input;

pub use input::{FileInput, InputError};

/// Where an ingest reads from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A Backstage catalog, at this URL.
    Catalog {
        /// The URL of the Backstage backend.
        url: String,
    },
    /// An entity YAML file, a directory of them, or a canonical graph file.
    File(PathBuf),
}

/// One ingest to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestRequest {
    /// Where to read from.
    pub source: Source,
    /// The data directory to store the snapshot in.
    pub data_dir: PathBuf,
    /// How many snapshots retention keeps.
    pub retention: usize,
    /// The bounds of a catalog fetch. Not read for file input.
    pub fetch: FetchOptions,
}

/// Why an ingest failed. Nothing was written when one is returned, but for
/// [`IngestError::Store`], which leaves no new snapshot and the latest pointer where it was.
#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    /// The catalog could not be read.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// The file input could not be read.
    #[error(transparent)]
    Input(#[from] InputError),
    /// The snapshot could not be stored.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The runtime that drives the catalog client could not be started.
    #[error("the runtime of the catalog client could not be started")]
    Runtime,
}

/// What a successful ingest did.
#[derive(Debug)]
pub struct Outcome {
    /// The id of the snapshot, now the latest.
    pub id: SnapshotId,
    /// Whether a snapshot file was written; false when the id was already stored.
    pub created: bool,
    /// The time of this ingest, recorded as the last-seen time of the id.
    pub last_seen: Timestamp,
    /// The catalog URL, or `file`: what the metadata of a new snapshot records.
    pub catalog_url: String,
    /// The data directory.
    pub data_dir: PathBuf,
    /// The number of nodes.
    pub nodes: usize,
    /// The number of edges.
    pub edges: usize,
    /// The number of findings per kind.
    pub findings: BTreeMap<String, u64>,
    /// The number of entities seen per kind, kinds that are not ingested included.
    pub kind_counts: BTreeMap<String, u64>,
    /// The kinds that were read in full, sorted.
    pub kinds_ingested: Vec<String>,
    /// Whether the catalog was seen to change between the passes of every attempt.
    pub drift: bool,
    /// The numbers of the catalog fetch; `None` for file input.
    pub fetch: Option<FetchReport>,
    /// The ids retention deleted, sorted.
    pub removed: Vec<SnapshotId>,
    /// Why retention could not finish, when it could not. The snapshot is stored and is the
    /// latest all the same.
    pub retention_error: Option<StoreError>,
}

impl Outcome {
    /// The outcome report printed on standard output. Its first line is `snapshot <id>`. It
    /// holds no time: two ingests of an unchanged catalog differ by the `status` line only.
    #[must_use]
    pub fn report(&self) -> String {
        let counts = |counts: &BTreeMap<String, u64>| {
            if counts.is_empty() {
                return "none".to_owned();
            }
            let parts: Vec<String> = counts
                .iter()
                .map(|(kind, count)| format!("{kind} {count}"))
                .collect();
            parts.join(", ")
        };
        let mut report = String::new();
        // Writing to a String cannot fail.
        let _ = writeln!(report, "snapshot {}", self.id);
        let _ = writeln!(
            report,
            "status: {}",
            if self.created {
                "stored"
            } else {
                "already stored, file left untouched, last-seen time updated"
            }
        );
        let _ = writeln!(report, "source: {}", self.catalog_url);
        let _ = writeln!(report, "data directory: {}", self.data_dir.display());
        let _ = writeln!(report, "nodes: {}", self.nodes);
        let _ = writeln!(report, "edges: {}", self.edges);
        let _ = writeln!(
            report,
            "findings: {} ({})",
            self.findings.values().sum::<u64>(),
            counts(&self.findings)
        );
        let _ = writeln!(report, "entities by kind: {}", counts(&self.kind_counts));
        let _ = writeln!(report, "kinds ingested: {}", self.kinds_ingested.join(", "));
        let _ = writeln!(
            report,
            "drift: {}",
            if self.drift {
                "recorded, the catalog changed between the two passes of every attempt"
            } else {
                "none seen"
            }
        );
        if !self.removed.is_empty() {
            let _ = writeln!(report, "retention: {} removed", self.removed.len());
        }
        report
    }

    /// What `--verbose` adds on standard error: the numbers of the catalog fetch. Empty for
    /// file input. Never an entity, a response body or the token.
    #[must_use]
    pub fn details(&self) -> String {
        self.fetch.as_ref().map_or_else(String::new, |fetch| {
            format!(
                "fetch: {} attempts, {} requests, {} repeated after a 429, a 5xx or a transport failure\n\
                 fetch: {} duplicate entities dropped, {} entities without a readable ref, {} unreadable identities in pass 2\n",
                fetch.fetch_attempts,
                fetch.requests,
                fetch.retries,
                fetch.duplicates_dropped,
                fetch.entities_without_ref,
                fetch.identities_unreadable,
            )
        })
    }
}

/// What was read, ready for the store.
pub(crate) struct Read {
    pub(crate) content: Content,
    raw: BTreeMap<String, Value>,
    origin: Origin,
    fetch: Option<FetchReport>,
}

/// Runs one ingest.
///
/// `token` is the value of the environment variable `TARGET_CATALOG_TOKEN`, as the caller
/// read it. It is used for a catalog source only, and checked before any request is sent.
///
/// # Errors
///
/// An [`IngestError`]. The data directory then holds the snapshots and the latest pointer
/// it held before.
pub fn ingest(
    request: &IngestRequest,
    token: Option<OsString>,
    clock: &dyn Clock,
) -> Result<Outcome, IngestError> {
    let read = match &request.source {
        Source::Catalog { url } => read_catalog(url, token, &request.fetch)?,
        Source::File(path) => match input::load(path)? {
            FileInput::Entities(entities) => read_entities(entities),
            FileInput::Graph(content) => read_graph(content),
        },
    };

    tracing::debug!(
        nodes = read.content.nodes.len(),
        edges = read.content.edges.len(),
        findings = read.content.findings.len(),
        data_dir = %request.data_dir.display(),
        "normalized: storing the snapshot"
    );
    let store = SnapshotStore::open(&request.data_dir).with_retention(request.retention);
    let outcome = store_read(read, &store, clock)?;
    tracing::debug!(snapshot = %outcome.id, created = outcome.created, "stored");
    Ok(outcome)
}

/// Stores what was read as one snapshot of `store`, makes it the latest and applies the
/// retention of the store: the second half of an ingest. The refresh of `target serve`
/// calls it once its collapse guard has accepted what was read.
///
/// # Errors
///
/// [`IngestError::Store`]. The data directory then holds the snapshots and the latest
/// pointer it held before.
pub(crate) fn store_read(
    read: Read,
    store: &SnapshotStore,
    clock: &dyn Clock,
) -> Result<Outcome, IngestError> {
    let mut findings: BTreeMap<String, u64> = BTreeMap::new();
    for finding in &read.content.findings {
        *findings.entry(finding.kind.clone()).or_default() += 1;
    }
    let nodes = read.content.nodes.len();
    let edges = read.content.edges.len();
    let kind_counts = read.content.kind_counts.clone();
    let catalog_url = read.origin.catalog_url.clone();
    let kinds_ingested = read.origin.kinds_ingested.clone();
    let drift = read.origin.drift;

    let ingested = store.ingest(read.content, read.raw, read.origin, clock)?;
    let (removed, retention_error) = match ingested.retention {
        Ok(removed) => (removed, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    Ok(Outcome {
        id: ingested.id,
        created: ingested.created,
        last_seen: ingested.last_seen,
        catalog_url,
        data_dir: store.data_dir().to_path_buf(),
        nodes,
        edges,
        findings,
        kind_counts,
        kinds_ingested,
        drift,
        fetch: read.fetch,
        removed,
        retention_error,
    })
}

/// The kinds an entity ingest reads in full, sorted.
fn kinds_read_in_full() -> Vec<String> {
    let mut kinds: Vec<String> = FETCHED_KINDS.iter().map(|&kind| kind.to_owned()).collect();
    kinds.sort_unstable();
    kinds
}

fn read_catalog(
    url: &str,
    token: Option<OsString>,
    options: &FetchOptions,
) -> Result<Read, IngestError> {
    // Before anything else: without a token no request is sent.
    let token = CatalogToken::from_value(token)?;
    tracing::debug!(catalog = url, "the token is set: reading the catalog");
    let client = CatalogClient::with(url, token, options.clone(), TokioSleeper)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| IngestError::Runtime)?;
    let fetched = runtime.block_on(client.fetch())?;
    tracing::debug!(
        entities = fetched.entities.len(),
        requests = fetched.report.requests,
        "the catalog is read: normalizing"
    );
    Ok(read_fetched(url, fetched))
}

/// What a fetch of the catalog at `url` read, normalized: the step between the catalog
/// client and the store. It reads no clock and touches no file.
pub(crate) fn read_fetched(url: &str, fetched: CatalogFetch) -> Read {
    let undecoded: Vec<Option<String>> = fetched
        .undecodable
        .into_iter()
        .map(|undecodable| undecodable.entity_ref)
        .collect();
    let Normalized { content, raw } =
        normalize_with_undecoded(&fetched.entities, &fetched.existing_refs, &undecoded);
    Read {
        content,
        raw,
        origin: Origin {
            // The client accepted it: it carries no credentials, no query and no fragment.
            catalog_url: url.to_owned(),
            kinds_ingested: kinds_read_in_full(),
            drift: fetched.drift,
        },
        fetch: Some(fetched.report),
    }
}

/// Entities read from files, split as the two passes of the catalog client split a catalog:
/// the kinds read in full go to normalization, and of every other entity only the ref does,
/// as one that exists.
fn read_entities(entities: Vec<Value>) -> Read {
    let mut existing: BTreeSet<String> = BTreeSet::new();
    let mut full = Vec::with_capacity(entities.len());
    for entity in entities {
        match entity_ref(&entity) {
            Some(entity_ref)
                if !FETCHED_KINDS.contains(&entity_ref.split(':').next().unwrap_or_default()) =>
            {
                existing.insert(entity_ref);
            }
            _ => full.push(entity),
        }
    }
    let Normalized { content, raw } = normalize_with_undecoded(&full, &existing, &[]);
    Read {
        content,
        raw,
        origin: Origin {
            catalog_url: CATALOG_URL_FILE.to_owned(),
            kinds_ingested: kinds_read_in_full(),
            drift: false,
        },
        fetch: None,
    }
}

/// A canonical graph: no entity was read, so there is no raw part, and the kinds ingested
/// are the kinds of its nodes.
fn read_graph(content: Content) -> Read {
    let kinds: BTreeSet<String> = content.nodes.iter().map(|node| node.kind.clone()).collect();
    Read {
        content,
        raw: BTreeMap::new(),
        origin: Origin {
            catalog_url: CATALOG_URL_FILE.to_owned(),
            kinds_ingested: kinds.into_iter().collect(),
            drift: false,
        },
        fetch: None,
    }
}
