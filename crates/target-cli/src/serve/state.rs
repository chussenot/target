//! What the service answers from: the snapshot it serves and the analysis of that snapshot,
//! computed once, off the request path, and replaced in one step
//! (`docs/explanation/architecture.md` §3 and §7).
//!
//! A handler never computes an analysis and never reads the data directory for one: it takes
//! a [`Pinned`] from the state, which is a pair of shared pointers, and answers from it. A
//! request that took its [`Pinned`] before a replacement keeps answering from the snapshot it
//! took, whole: no response mixes two snapshots.
//!
//! The state holds two analysed snapshots at most: the current one and the one that was
//! current before it (spec `http-api`, "Snapshot pinning"). A request that names
//! `snapshot=<id>` is answered from either; any other id is not held, whatever the data
//! directory stores. Two is the rule of `docs/explanation/architecture.md` §7: a view made of several
//! requests stays on one snapshot across one refresh, and the memory of the service is
//! bounded by two analyses.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::dossier::DossierOptions;
use target_core::dto::{AnalysisInfo, Envelope, SnapshotInfo};
use target_core::model::{Snapshot, SnapshotId};
use target_litmus::ExportConfiguration;

use super::auth::ApiToken;
use crate::store::{SnapshotStore, Timestamp};

/// One snapshot and its analysis, as a request holds them for as long as it runs.
#[derive(Debug, Clone)]
pub struct Pinned {
    /// The snapshot.
    pub snapshot: Arc<Snapshot>,
    /// Its analysis, under the configuration of the service.
    pub analysis: Arc<Analysis>,
    /// The time of the most recent ingest that produced this snapshot.
    pub last_seen: Timestamp,
}

impl Pinned {
    /// The id of the snapshot.
    #[must_use]
    pub fn id(&self) -> &SnapshotId {
        &self.snapshot.id
    }

    /// The analysis configuration of the service.
    #[must_use]
    pub fn config(&self) -> &AnalysisConfig {
        self.analysis.config()
    }

    /// What a response of the service says of this snapshot: what a command says of it,
    /// and `lastSeenAt`, which only the service writes.
    #[must_use]
    pub fn info(&self) -> SnapshotInfo {
        SnapshotInfo {
            last_seen_at: Some(self.last_seen.to_string()),
            ..SnapshotInfo::of(&self.snapshot)
        }
    }

    /// `data` in the envelope of this snapshot: the same `snapshot` and `analysis` members
    /// on every endpoint answered from it (spec `http-api`, "Response envelope").
    #[must_use]
    pub fn envelope<T>(&self, data: T) -> Envelope<T> {
        Envelope {
            tool_version: target_core::TOOL_VERSION.to_owned(),
            snapshot: self.info(),
            analysis: AnalysisInfo::with_labels(self.config(), &self.snapshot),
            data,
        }
    }

    /// A report of `target-core` computed from this snapshot, as the service answers it:
    /// the document the matching command prints, with `snapshot.lastSeenAt` beside it.
    #[must_use]
    pub fn stamped<T>(&self, mut report: Envelope<T>) -> Envelope<T> {
        report.snapshot = self.info();
        report
    }
}

/// The most what-if computations at once, unless told otherwise.
pub const DEFAULT_WHATIF_CONCURRENCY: usize = 2;

/// The bounds the service puts on a request and on its own shutdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes of a request head: the request line and every header. A longer head
    /// is refused by the HTTP layer with `431`, before any route is known.
    pub max_head_bytes: usize,
    /// The most headers of a request.
    pub max_headers: usize,
    /// How long a client may take to send a request head.
    pub head_timeout: Duration,
    /// How long a request may take to be answered.
    pub request_timeout: Duration,
    /// How long open connections are given to finish once the service is told to stop.
    pub shutdown_grace: Duration,
    /// The most what-if computations at once. One more is answered `503` with
    /// `Retry-After`, never queued.
    pub whatif_concurrency: usize,
    /// The most requests that read the data directory at once: the snapshot listing and
    /// the diff, which each read whole snapshot files. One more is answered `503` with
    /// `Retry-After`.
    pub store_concurrency: usize,
    /// The most requests that read the proposals directory at once, which each read every file
    /// of it. One more waits.
    pub proposals_concurrency: usize,
    /// The `Retry-After` of a `503` for want of a place, in seconds.
    pub retry_after_seconds: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_head_bytes: 16 * 1024,
            max_headers: 64,
            head_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(30),
            shutdown_grace: Duration::from_secs(10),
            whatif_concurrency: DEFAULT_WHATIF_CONCURRENCY,
            store_concurrency: 2,
            proposals_concurrency: 2,
            retry_after_seconds: 1,
        }
    }
}

/// The analysed snapshots the service holds.
#[derive(Debug, Default)]
struct Held {
    /// The one unpinned requests are answered from.
    current: Option<Pinned>,
    /// The one that was current before it.
    previous: Option<Pinned>,
}

/// Called on the thread of a what-if computation, once its place is taken and before it
/// computes. For tests: it holds a computation in progress.
#[derive(Clone)]
pub struct Gate(Arc<dyn Fn() + Send + Sync>);

impl Gate {
    /// A gate that runs `hold`.
    pub fn new(hold: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(hold))
    }

    /// Runs the gate.
    pub fn pass(&self) {
        (self.0)();
    }
}

impl fmt::Debug for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Gate")
    }
}

/// What a state is made of beside the snapshots it will hold.
#[derive(Debug, Default)]
pub struct Settings {
    /// The API token, when one is configured.
    pub token: Option<ApiToken>,
    /// The bounds of a request.
    pub limits: Limits,
    /// The data directory, for the snapshot listing and the diff. `None`: the service
    /// stores nothing, lists nothing and has no snapshot to compare.
    pub store: Option<SnapshotStore>,
    /// What a dossier is told beside the analysis: the base URL of the Backstage app.
    pub dossier: DossierOptions,
    /// The proposals directory. `None`: the service has no stored proposal and no result.
    pub proposals_dir: Option<PathBuf>,
    /// The environments the operator allows a package for: none by default. No request reaches
    /// this.
    pub export: ExportConfiguration,
    /// For tests: see [`Gate`].
    pub whatif_gate: Option<Gate>,
}

#[derive(Debug)]
struct Inner {
    token: Option<ApiToken>,
    limits: Limits,
    store: Option<SnapshotStore>,
    dossier: DossierOptions,
    proposals_dir: Option<PathBuf>,
    export: ExportConfiguration,
    whatif_gate: Option<Gate>,
    proposals_places: Arc<Semaphore>,
    whatif_places: Arc<Semaphore>,
    store_places: Arc<Semaphore>,
    held: RwLock<Held>,
}

/// The state every handler shares. Cloning it is cloning a pointer.
#[derive(Debug, Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

impl AppState {
    /// A state that serves no snapshot yet and reads no data directory.
    #[must_use]
    pub fn new(token: Option<ApiToken>, limits: Limits) -> Self {
        Self::with(Settings {
            token,
            limits,
            ..Settings::default()
        })
    }

    /// A state that serves no snapshot yet.
    #[must_use]
    pub fn with(settings: Settings) -> Self {
        Self {
            inner: Arc::new(Inner {
                whatif_places: Arc::new(Semaphore::new(settings.limits.whatif_concurrency)),
                proposals_places: Arc::new(Semaphore::new(settings.limits.proposals_concurrency)),
                proposals_dir: settings.proposals_dir,
                export: settings.export,
                store_places: Arc::new(Semaphore::new(settings.limits.store_concurrency)),
                token: settings.token,
                limits: settings.limits,
                store: settings.store,
                dossier: settings.dossier,
                whatif_gate: settings.whatif_gate,
                held: RwLock::new(Held::default()),
            }),
        }
    }

    /// The data directory, when the service reads one.
    #[must_use]
    pub fn store(&self) -> Option<&SnapshotStore> {
        self.inner.store.as_ref()
    }

    /// What a dossier is told beside the analysis.
    #[must_use]
    pub fn dossier_options(&self) -> &DossierOptions {
        &self.inner.dossier
    }

    /// The gate of the what-if computations, when a test set one.
    #[must_use]
    pub fn whatif_gate(&self) -> Option<Gate> {
        self.inner.whatif_gate.clone()
    }

    /// A place among the what-if computations, held until it is dropped. `None` when
    /// [`Limits::whatif_concurrency`] of them are running: the request is refused, not
    /// queued.
    #[must_use]
    pub fn whatif_place(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.inner.whatif_places)
            .try_acquire_owned()
            .ok()
    }

    /// The same among the requests that read the data directory
    /// ([`Limits::store_concurrency`]).
    #[must_use]
    pub fn store_place(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.inner.store_places)
            .try_acquire_owned()
            .ok()
    }

    /// The proposals directory, when one is configured.
    #[must_use]
    pub fn proposals_dir(&self) -> Option<&Path> {
        self.inner.proposals_dir.as_deref()
    }

    /// The environments the operator allows a package for.
    #[must_use]
    pub fn export_configuration(&self) -> &ExportConfiguration {
        &self.inner.export
    }

    /// A place among the requests that read the proposals directory
    /// ([`Limits::proposals_concurrency`]), held until it is dropped. One more waits for its
    /// place, for as long as a request may take: a view asks for several at once. `None` is not
    /// reached: the places are never closed.
    pub async fn proposals_place(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.inner.proposals_places)
            .acquire_owned()
            .await
            .ok()
    }

    /// The configured API token, if any.
    #[must_use]
    pub fn token(&self) -> Option<&ApiToken> {
        self.inner.token.as_ref()
    }

    /// The bounds of a request.
    #[must_use]
    pub fn limits(&self) -> Limits {
        self.inner.limits
    }

    /// The snapshot the service serves, or `None` before the first one is loaded.
    #[must_use]
    pub fn current(&self) -> Option<Pinned> {
        // The lock is held for the time of a clone, and nothing panics while holding it.
        self.inner
            .held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .current
            .clone()
    }

    /// Whether a snapshot and its analysis are loaded.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.current().is_some()
    }

    /// The snapshot of this id, when the service holds it: the current one or the one
    /// before it.
    #[must_use]
    pub fn held(&self, id: &SnapshotId) -> Option<Pinned> {
        let held = self
            .inner
            .held
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        [&held.current, &held.previous]
            .into_iter()
            .flatten()
            .find(|pinned| pinned.id() == id)
            .cloned()
    }

    /// Makes `loaded` the snapshot the service serves, in one step. The one it served
    /// becomes the previous one, and the previous one is let go. When `loaded` is the
    /// snapshot already served, seen again, only its last-seen time moves.
    pub fn promote(&self, loaded: Pinned) {
        let mut held = self
            .inner
            .held
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        match held.current.replace(loaded) {
            Some(replaced) if held.current.as_ref().map(Pinned::id) != Some(replaced.id()) => {
                held.previous = Some(replaced);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use target_core::model::{Content, Meta, SCHEMA_VERSION};

    use super::*;

    /// A snapshot whose id depends on `mark`, analysed.
    fn pinned(mark: u64, last_seen: u64) -> Pinned {
        let content = Content {
            schema_version: SCHEMA_VERSION,
            nodes: Vec::new(),
            edges: Vec::new(),
            definitions: BTreeMap::new(),
            findings: Vec::new(),
            kind_counts: BTreeMap::from([("component".to_owned(), mark)]),
        };
        let meta = Meta {
            catalog_url: "file".to_owned(),
            ingested_at: Timestamp::UNIX_EPOCH.to_string(),
            tool_version: target_core::TOOL_VERSION.to_owned(),
            kinds_ingested: Vec::new(),
            drift: false,
        };
        let snapshot = Snapshot::new(content, BTreeMap::new(), meta).expect("a snapshot");
        let analysis =
            Analysis::compute(&snapshot.content, &AnalysisConfig::default()).expect("an analysis");
        Pinned {
            snapshot: Arc::new(snapshot),
            analysis: Arc::new(analysis),
            last_seen: Timestamp::from_unix_millis(last_seen).expect("a time"),
        }
    }

    #[test]
    fn the_state_holds_the_current_snapshot_and_the_one_before_it() {
        let state = AppState::new(None, Limits::default());
        assert!(!state.is_ready());
        let (a, b, c) = (pinned(1, 1), pinned(2, 2), pinned(3, 3));
        assert!(state.held(a.id()).is_none());

        state.promote(a.clone());
        assert_eq!(state.current().expect("current").id(), a.id());
        state.promote(b.clone());
        assert_eq!(state.current().expect("current").id(), b.id());
        assert!(state.held(a.id()).is_some(), "the previous one is held");
        state.promote(c.clone());
        assert!(state.held(a.id()).is_none(), "two refreshes ago is not");
        assert!(state.held(b.id()).is_some());
        assert_eq!(state.current().expect("current").id(), c.id());
    }

    #[test]
    fn a_snapshot_seen_again_keeps_the_previous_one_and_moves_its_last_seen_time() {
        let state = AppState::new(None, Limits::default());
        let (a, b) = (pinned(1, 1), pinned(2, 2));
        state.promote(a.clone());
        state.promote(b.clone());
        state.promote(Pinned {
            last_seen: Timestamp::from_unix_millis(9).expect("a time"),
            ..b.clone()
        });
        let current = state.current().expect("current");
        assert_eq!(current.id(), b.id());
        assert_eq!(current.last_seen.unix_millis(), 9);
        assert!(Arc::ptr_eq(&current.analysis, &b.analysis));
        assert!(
            state.held(a.id()).is_some(),
            "the previous one is still held"
        );

        // Back to the one before: the two change places.
        state.promote(a.clone());
        assert_eq!(state.current().expect("current").id(), a.id());
        assert!(state.held(b.id()).is_some());
    }
}
