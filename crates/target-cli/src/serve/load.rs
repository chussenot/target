//! From a stored snapshot to what the service answers from: the one place of the service
//! where an analysis is computed. It is called at start and by a refresh, on a thread that
//! serves no request; a handler never calls it.

use std::sync::Arc;

use target_core::analysis::Analysis;
use target_core::config::AnalysisConfig;
use target_core::projection::ProjectionError;

use super::state::Pinned;
use crate::store::{Selected, Selector, SnapshotStore, StoreError, Timestamp};

/// Why a snapshot could not be made ready to serve.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The snapshot could not be read from the data directory.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The snapshot has no dependency projection.
    #[error("the snapshot cannot be analysed: {0}")]
    Analysis(#[from] ProjectionError),
    /// The worker threads of the analysis could not be started.
    #[error("the worker threads of the analysis could not be started")]
    Threads,
}

/// Computes analyses: the configuration of the service and its worker threads.
#[derive(Debug)]
pub struct Analyst {
    config: AnalysisConfig,
    pool: rayon::ThreadPool,
}

impl Analyst {
    /// An analyst with this configuration and `threads` worker threads.
    ///
    /// # Errors
    ///
    /// [`LoadError::Threads`] when the threads cannot be started.
    pub fn new(config: AnalysisConfig, threads: usize) -> Result<Self, LoadError> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|_| LoadError::Threads)?;
        Ok(Self { config, pool })
    }

    /// The configuration every analysis of the service is computed under.
    #[must_use]
    pub const fn config(&self) -> &AnalysisConfig {
        &self.config
    }

    /// Analyses a snapshot read from the store. This is the costly step: about a second for
    /// ten thousand entities.
    ///
    /// # Errors
    ///
    /// [`LoadError::Analysis`] when the snapshot has no projection.
    pub fn analyse(&self, selected: Selected) -> Result<Pinned, LoadError> {
        let analysis = Analysis::compute_in(&selected.snapshot.content, &self.config, &self.pool)?;
        // A snapshot read from a store has a last-seen time; one that has none was last
        // seen when it was made.
        let last_seen = selected
            .last_seen
            .or_else(|| selected.snapshot.meta.ingested_at.parse().ok())
            .unwrap_or(Timestamp::UNIX_EPOCH);
        Ok(Pinned {
            snapshot: Arc::new(selected.snapshot),
            analysis: Arc::new(analysis),
            last_seen,
        })
    }

    /// Reads and analyses the latest snapshot of the store. `None` when nothing was ever
    /// ingested into it.
    ///
    /// # Errors
    ///
    /// A [`LoadError`] when the latest snapshot cannot be read or analysed.
    pub fn load_latest(&self, store: &SnapshotStore) -> Result<Option<Pinned>, LoadError> {
        match store.select(&Selector::Latest) {
            Ok(selected) => self.analyse(selected).map(Some),
            Err(StoreError::NoLatest { .. }) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}
