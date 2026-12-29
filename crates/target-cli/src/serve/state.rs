//! What the service answers from: the snapshot it serves and the analysis of that snapshot,
//! computed once, off the request path, and replaced in one step
//! (`docs/architecture.md` §3 and §7).
//!
//! A handler never computes an analysis and never reads the data directory for one: it takes
//! a [`Pinned`] from the state, which is a pair of shared pointers, and answers from it. A
//! request that took its [`Pinned`] before a replacement keeps answering from the snapshot it
//! took, whole: no response mixes two snapshots.
//!
//! The state holds two analysed snapshots at most: the current one and the one that was
//! current before it (spec `http-api`, "Snapshot pinning"). A request that names
//! `snapshot=<id>` is answered from either; any other id is not held, whatever the data
//! directory stores. Two is the rule of `docs/architecture.md` §7: a view made of several
//! requests stays on one snapshot across one refresh, and the memory of the service is
//! bounded by two analyses.

use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::dto::{AnalysisInfo, Envelope, SnapshotInfo};
use target_core::model::{Snapshot, SnapshotId};

use super::auth::ApiToken;
use crate::store::Timestamp;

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

    /// `data` in the envelope of this snapshot: the same `snapshot` and `analysis` members
    /// on every endpoint answered from it (spec `http-api`, "Response envelope").
    #[must_use]
    pub fn envelope<T>(&self, data: T) -> Envelope<T> {
        Envelope {
            tool_version: target_core::TOOL_VERSION.to_owned(),
            snapshot: SnapshotInfo::of(&self.snapshot),
            analysis: AnalysisInfo::with_labels(self.config(), &self.snapshot),
            data,
        }
    }
}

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
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_head_bytes: 16 * 1024,
            max_headers: 64,
            head_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(30),
            shutdown_grace: Duration::from_secs(10),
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

#[derive(Debug)]
struct Inner {
    token: Option<ApiToken>,
    limits: Limits,
    held: RwLock<Held>,
}

/// The state every handler shares. Cloning it is cloning a pointer.
#[derive(Debug, Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

impl AppState {
    /// A state that serves no snapshot yet.
    #[must_use]
    pub fn new(token: Option<ApiToken>, limits: Limits) -> Self {
        Self {
            inner: Arc::new(Inner {
                token,
                limits,
                held: RwLock::new(Held::default()),
            }),
        }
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
