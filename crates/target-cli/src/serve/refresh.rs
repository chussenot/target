//! The refresh of the service: it reads the catalog again on an interval and serves what it
//! read (spec `http-api`, "Refresh keeps the previous snapshot on failure" and "Refresh
//! collapse guard"; `docs/explanation/decisions/0004-catalog-access.md`).
//!
//! One refresh, in order:
//!
//! | Step | Where it runs | On failure |
//! |---|---|---|
//! | the two passes over the catalog | the runtime, as any request of the catalog client | the previous snapshot stays |
//! | normalization | a blocking thread | |
//! | the collapse guard | a blocking thread | the previous snapshot stays, nothing is stored |
//! | the store: snapshot, last-seen time, latest pointer, retention | a blocking thread | the previous snapshot stays |
//! | the analysis, unless the service already holds this snapshot | the worker threads of the analysis | the previous snapshot stays |
//! | the replacement, in one step, and the serving mark | a blocking thread | |
//!
//! No step runs on the path of a request: a handler only ever reads the state. A refresh
//! that finds the catalog unchanged computes nothing: the id is the one already served and
//! only its last-seen time moves.
//!
//! Refreshes never overlap. The loop awaits one before it waits for the next tick, and a
//! tick that comes during a refresh is not made up for; [`Refresher::refresh_once`] also
//! refuses to start while another call is running.
//!
//! The collapse guard: with `p` the configured share in percent, a refresh that reads fewer
//! than `p` percent of the entities of the snapshot being served is refused. An entity count
//! is the number of entities the catalog returned, of every kind: the sum of the `kindCounts`
//! of a snapshot. Zero entities of the ingested kinds is a failure of the catalog client
//! itself, whatever `p` is.
//!
//! Every refresh writes one record: its outcome, its duration, the entity count when the
//! catalog was read, and the id of the snapshot served afterwards. The outcome is in the
//! log and nowhere else: `/readyz` says a status only, and a response says which snapshot
//! it was computed from, not how the last refresh went.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use target_core::model::{Content, SnapshotId};
use tokio::time::MissedTickBehavior;

use super::load::{Analyst, LoadError};
use super::state::{AppState, Pinned};
use crate::catalog::{CatalogClient, CatalogError, CatalogFetch, FetchOptions};
use crate::ingest::{self, IngestError};
use crate::store::{Clock, Selector, SnapshotStore, StoreError};

/// The time between two refreshes when none is configured: five minutes.
pub const DEFAULT_REFRESH_INTERVAL: Duration = Duration::from_secs(300);

/// The share of the previous entity count, in percent, under which a refresh is refused
/// when none is configured.
pub const DEFAULT_COLLAPSE_PERCENT: u32 = 50;

/// What the refresh of the service is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshConfig {
    /// The URL of the Backstage backend to read.
    pub catalog_url: String,
    /// The time between two refreshes.
    pub interval: Duration,
    /// The share of the collapse guard, in percent; 0 turns the guard off.
    pub collapse_percent: u32,
    /// How many snapshots retention keeps after each refresh.
    pub retention: usize,
    /// The bounds of a catalog fetch.
    pub fetch: FetchOptions,
}

/// The number of entities a catalog returned for a snapshot, of every kind.
#[must_use]
pub fn entity_count(content: &Content) -> u64 {
    content.kind_counts.values().sum()
}

/// Why a refresh did not serve what the catalog holds now. The snapshot served before is
/// still served, unchanged.
#[derive(Debug, thiserror::Error)]
pub enum RefreshError {
    /// The catalog could not be read.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// The collapse guard refused what was read.
    #[error(
        "the catalog returned {entities} entities, fewer than {threshold_percent}% of the \
         {previous_entities} of the snapshot being served: refused by the collapse guard"
    )]
    Collapse {
        /// The entity count of the snapshot being served.
        previous_entities: u64,
        /// The entity count this refresh read.
        entities: u64,
        /// The configured share, in percent.
        threshold_percent: u32,
    },
    /// The snapshot could not be stored.
    #[error(transparent)]
    Ingest(#[from] IngestError),
    /// The stored snapshot could not be read back or analysed.
    #[error(transparent)]
    Load(#[from] LoadError),
    /// The blocking step ended without a result.
    #[error("the refresh was interrupted")]
    Interrupted,
}

/// What a successful refresh did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    /// The id of the snapshot now served.
    pub id: SnapshotId,
    /// The entity count the refresh read.
    pub entities: u64,
    /// Whether the snapshot served changed. False for an unchanged catalog.
    pub changed: bool,
    /// Whether an analysis was computed. False when the service already held the snapshot.
    pub analysed: bool,
    /// What could not be done beside serving it: retention, the serving mark.
    pub warnings: Vec<String>,
}

/// How one call of [`Refresher::refresh_once`] ended.
#[derive(Debug)]
pub enum Refreshed {
    /// The catalog was read and what it holds is served.
    Served(Served),
    /// The refresh failed or was refused: the previous snapshot is kept.
    Kept(RefreshError),
    /// Another refresh was running: this one did not start.
    Skipped,
}

/// Says when the next refresh is due. The service gives the timer of the runtime; a test
/// gives its own, so that no test waits for a real interval.
pub trait Ticker {
    /// Returns when a refresh is due.
    fn tick(&mut self) -> impl Future<Output = ()> + Send;
}

/// A refresh at once, then one every `interval`. A tick that falls during a refresh is not
/// made up for: the next one is `interval` after the refresh ended waiting.
#[derive(Debug)]
pub struct Every(tokio::time::Interval);

impl Every {
    /// A ticker of this interval. Call it inside the runtime.
    #[must_use]
    pub fn new(interval: Duration) -> Self {
        // An interval of zero is not one.
        let mut interval = tokio::time::interval(interval.max(Duration::from_millis(1)));
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Self(interval)
    }
}

impl Ticker for Every {
    async fn tick(&mut self) {
        self.0.tick().await;
    }
}

/// Reads the catalog again and serves what it read.
pub struct Refresher {
    state: AppState,
    store: SnapshotStore,
    client: CatalogClient,
    catalog_url: String,
    analyst: Arc<Analyst>,
    clock: Arc<dyn Clock + Send + Sync>,
    collapse_percent: u32,
    running: tokio::sync::Mutex<()>,
}

impl Refresher {
    /// A refresher of `state` from the catalog `client` reads, at `catalog_url`.
    ///
    /// `store` carries the retention applied after each refresh. `collapse_percent` is the
    /// share of the collapse guard, read as at most 100; 0 turns the guard off.
    #[must_use]
    pub fn new(
        state: AppState,
        store: SnapshotStore,
        client: CatalogClient,
        catalog_url: impl Into<String>,
        analyst: Arc<Analyst>,
        clock: Arc<dyn Clock + Send + Sync>,
        collapse_percent: u32,
    ) -> Self {
        Self {
            state,
            store,
            client,
            catalog_url: catalog_url.into(),
            analyst,
            clock,
            collapse_percent: collapse_percent.min(100),
            running: tokio::sync::Mutex::new(()),
        }
    }

    /// Runs one refresh and writes its record. Never two at once: a call made while another
    /// is running returns [`Refreshed::Skipped`] at once.
    pub async fn refresh_once(&self) -> Refreshed {
        let Ok(_running) = self.running.try_lock() else {
            tracing::debug!(outcome = "skipped", "refresh: another one is running");
            return Refreshed::Skipped;
        };
        let started = Instant::now();
        let result = self.refresh().await;
        let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let served = self.state.current();
        let snapshot = served.as_ref().map(|pinned| pinned.id().as_str());
        match result {
            Ok(served) => {
                for warning in &served.warnings {
                    tracing::warn!(
                        reason = warning.as_str(),
                        "refresh: not everything was done"
                    );
                }
                tracing::info!(
                    outcome = if served.changed {
                        "promoted"
                    } else {
                        "unchanged"
                    },
                    duration_ms,
                    entities = served.entities,
                    snapshot,
                    analysed = served.analysed,
                    "refresh"
                );
                Refreshed::Served(served)
            }
            Err(error) => {
                let kept = if snapshot.is_some() {
                    "refresh failed: the previous snapshot was kept"
                } else {
                    "refresh failed: no snapshot is served yet"
                };
                match &error {
                    RefreshError::Collapse {
                        previous_entities,
                        entities,
                        threshold_percent,
                    } => tracing::warn!(
                        outcome = "refused",
                        duration_ms,
                        entities,
                        previous_entities,
                        threshold_percent,
                        snapshot,
                        reason = %error,
                        "{kept}"
                    ),
                    _ => tracing::warn!(
                        outcome = "failed",
                        duration_ms,
                        snapshot,
                        reason = %error,
                        "{kept}"
                    ),
                }
                Refreshed::Kept(error)
            }
        }
    }

    async fn refresh(&self) -> Result<Served, RefreshError> {
        // The catalog client holds the token and logs nothing; its errors name a path, a
        // status and an attempt, never a body.
        let fetched = self.client.fetch().await?;
        let step = Step {
            state: self.state.clone(),
            store: self.store.clone(),
            catalog_url: self.catalog_url.clone(),
            analyst: Arc::clone(&self.analyst),
            clock: Arc::clone(&self.clock),
            collapse_percent: self.collapse_percent,
        };
        tokio::task::spawn_blocking(move || step.run(fetched))
            .await
            .map_err(|_| RefreshError::Interrupted)?
    }
}

/// Everything of a refresh that follows the fetch: none of it awaits, and all of it runs on
/// a blocking thread.
struct Step {
    state: AppState,
    store: SnapshotStore,
    catalog_url: String,
    analyst: Arc<Analyst>,
    clock: Arc<dyn Clock + Send + Sync>,
    collapse_percent: u32,
}

impl Step {
    fn run(self, fetched: CatalogFetch) -> Result<Served, RefreshError> {
        let read = ingest::read_fetched(&self.catalog_url, fetched);
        let entities = entity_count(&read.content);
        if entities == 0 {
            return Err(CatalogError::ZeroEntities.into());
        }
        let current = self.state.current();
        if let Some(current) = &current {
            let previous_entities = entity_count(&current.snapshot.content);
            // Below the share: `entities / previous < percent / 100`, without a division.
            if u128::from(entities) * 100
                < u128::from(previous_entities) * u128::from(self.collapse_percent)
            {
                return Err(RefreshError::Collapse {
                    previous_entities,
                    entities,
                    threshold_percent: self.collapse_percent,
                });
            }
        }

        // From here the snapshot is stored and is the latest of the data directory.
        let outcome = ingest::store_read(read, &self.store, &*self.clock)?;
        let mut warnings = Vec::new();
        if let Some(error) = &outcome.retention_error {
            warnings.push(format!("retention could not finish: {error}"));
        }

        // The service may hold this snapshot already: the catalog did not change, or it
        // went back to what it was one refresh ago. Its analysis is not computed again.
        let (pinned, analysed) = match self.state.held(&outcome.id) {
            Some(held) => (
                Pinned {
                    last_seen: outcome.last_seen,
                    ..held
                },
                false,
            ),
            None => {
                let stored = self
                    .store
                    .select(&Selector::Id(outcome.id.clone()))
                    .map_err(LoadError::from)?;
                (self.analyst.analyse(stored)?, true)
            }
        };
        let changed = current.as_ref().map(Pinned::id) != Some(&outcome.id);
        // Marked before it is served, as at start.
        if let Err(error) = mark_serving(&self.store, Some(&outcome.id)) {
            warnings.push(error);
        }
        self.state.promote(pinned);
        Ok(Served {
            id: outcome.id,
            entities,
            changed,
            analysed,
            warnings,
        })
    }
}

/// Records in the store which snapshot the service serves, so that no retention deletes
/// it, whichever process runs the ingest; `None` clears the record.
///
/// # Errors
///
/// What to log when the data directory cannot be written. The service serves all the same.
pub fn mark_serving(store: &SnapshotStore, id: Option<&SnapshotId>) -> Result<(), String> {
    store
        .set_serving(id)
        .map_err(|error: StoreError| format!("the serving mark could not be written: {error}"))
}

/// Refreshes at every tick of `ticker`, one refresh at a time, for ever: the caller drops
/// the future to stop it.
pub async fn run(refresher: Arc<Refresher>, mut ticker: impl Ticker) {
    loop {
        ticker.tick().await;
        refresher.refresh_once().await;
    }
}
