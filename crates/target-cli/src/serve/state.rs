//! What the service answers from: the snapshot it serves and the analysis of that snapshot,
//! computed once, off the request path, and replaced in one step
//! (`docs/architecture.md` §3 and §7).
//!
//! A handler never computes an analysis and never reads the data directory for one: it takes
//! a [`Pinned`] from the state, which is a pair of shared pointers, and answers from it. A
//! request that took its [`Pinned`] before a replacement keeps answering from the snapshot it
//! took, whole: no response mixes two snapshots.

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

#[derive(Debug)]
struct Inner {
    token: Option<ApiToken>,
    limits: Limits,
    current: RwLock<Option<Pinned>>,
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
                current: RwLock::new(None),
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
            .current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Whether a snapshot and its analysis are loaded.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.current().is_some()
    }

    /// The snapshot of this id, when the service holds it.
    #[must_use]
    pub fn held(&self, id: &SnapshotId) -> Option<Pinned> {
        self.current().filter(|current| current.id() == id)
    }

    /// Makes `loaded` the snapshot the service serves, in one step.
    pub fn promote(&self, loaded: Pinned) {
        *self
            .inner
            .current
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(loaded);
    }
}
