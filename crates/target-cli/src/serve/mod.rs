//! `target serve`: the read-only HTTP service (spec `http-api`, `docs/explanation/architecture.md` §7
//! to §9).
//!
//! | Module | Holds |
//! |---|---|
//! | [`routes`] | the routes, one module per resource |
//! | [`cursor`] | the cursor of a paged list: opaque, checked, bound to a snapshot |
//! | [`extract`] | the extractors the handlers share: query parameters, the pinned snapshot, the page |
//! | [`respond`] | how a handler answers from a pinned snapshot |
//! | [`problem`] | the RFC 9457 problem documents, the only form of an error |
//! | [`state`] | the snapshot served and its analysis, replaced in one step |
//! | [`load`] | the one place where an analysis is computed, off the request path |
//! | [`refresh`] | the refresh loop: the catalog read again on an interval, the collapse guard |
//! | [`openapi`] | the OpenAPI document, assembled from the handlers |
//! | [`stored`] | what the handlers read of the proposals directory, at each request |
//! | [`splice`] | the schemas of a proposal in that document, taken from its JSON Schema |
//! | [`middleware`] | the layers: request record, `GET` only, no body, token, timeout |
//! | [`auth`] | the API token, kept as a digest and compared in constant time |
//! | [`logging`] | one JSON object per record on standard error |
//!
//! The service answers `GET` only. Without an API token it listens on a loopback address or
//! not at all ([`check_listen`]). It stops on SIGTERM or SIGINT: it stops accepting, lets
//! the requests in flight finish, then ends.
//!
//! What it writes: its log, on standard error; in the data directory, the `serving` record
//! that keeps retention from the snapshot it serves, written when it serves one and removed
//! when it stops; and, with a catalog configured, the snapshots its refresh ingests. Without
//! a catalog it serves the latest snapshot the data directory held when it started. In the
//! proposals directory it writes nothing.

use std::ffi::OsString;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tower::Service;

use target_core::config::AnalysisConfig;
use target_core::dossier::DossierOptions;

pub mod auth;
pub mod cursor;
pub mod extract;
pub mod load;
pub mod logging;
pub mod middleware;
pub mod openapi;
pub mod problem;
pub mod refresh;
pub mod respond;
pub mod routes;
pub mod splice;
pub mod state;
pub mod stored;

use auth::{API_TOKEN_ENV, ApiToken};
use load::{Analyst, LoadError};
use logging::LogLevel;
use problem::ProblemKind;
use refresh::{Every, RefreshConfig, Refresher, mark_serving};
use state::{AppState, Limits, Pinned, Settings};

use target_litmus::ExportConfiguration;

use crate::catalog::{CatalogClient, CatalogError, CatalogToken, TokioSleeper};
use crate::store::{SnapshotStore, SystemClock};

/// The address the service listens on when none is given: loopback.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8080";

/// How long the accept loop waits after a failed accept, such as one refused for want of a
/// file descriptor, before it accepts again.
const ACCEPT_BACKOFF: Duration = Duration::from_millis(50);

/// What `target serve` is told.
#[derive(Debug)]
pub struct ServeConfig {
    /// The address to listen on.
    pub listen: SocketAddr,
    /// The data directory.
    pub data_dir: PathBuf,
    /// The API token, when one is configured.
    pub api_token: Option<ApiToken>,
    /// The configuration every analysis is computed under.
    pub analysis: AnalysisConfig,
    /// The worker threads of the analysis.
    pub threads: usize,
    /// How much is logged.
    pub log_level: LogLevel,
    /// The bounds of a request.
    pub limits: Limits,
    /// The base URL of the Backstage app: a dossier then links to the entity page of its
    /// target. `None`: no link.
    pub app_base_url: Option<String>,
    /// The proposals directory, read at each request that needs it and never written. `None`:
    /// there is no stored proposal.
    pub proposals_dir: Option<PathBuf>,
    /// The environments the operator allows a package for.
    pub export: ExportConfiguration,
    /// The refresh from a catalog. `None`: the service serves the data directory as it is.
    pub refresh: Option<RefreshConfig>,
    /// The value of the environment variable `TARGET_CATALOG_TOKEN`, as the caller read it.
    /// Read for a refresh only.
    pub catalog_token: Option<OsString>,
}

/// Why the service did not start. Once it listens, it fails no more: what goes wrong is
/// logged and answered as a problem.
#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    /// No API token, and an address that is not a loopback address.
    #[error(
        "a token is required to listen beyond loopback: `{listen}` is not a loopback address; \
         set the environment variable `{API_TOKEN_ENV}`, or listen on a loopback address"
    )]
    TokenRequired {
        /// The address that was asked.
        listen: SocketAddr,
    },
    /// The address could not be listened on.
    #[error("cannot listen on `{listen}`: {source}")]
    Bind {
        /// The address that was asked.
        listen: SocketAddr,
        /// What the operating system said.
        source: io::Error,
    },
    /// The runtime of the service could not be started.
    #[error("the runtime of the service could not be started: {0}")]
    Runtime(io::Error),
    /// The analysis could not be set up.
    #[error(transparent)]
    Load(#[from] LoadError),
    /// A catalog is configured and cannot be read from: its token is missing, or its URL
    /// cannot be used. A catalog that does not answer is not this: the service starts and
    /// its refresh fails until the catalog answers.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
}

/// The loopback rule (spec `http-api`, "Loopback-only without a token"): without a token,
/// the service listens on a loopback address or does not start.
///
/// # Errors
///
/// [`ServeError::TokenRequired`] for an address that is not loopback when no token is
/// configured.
pub fn check_listen(listen: SocketAddr, token_configured: bool) -> Result<(), ServeError> {
    if token_configured || listen.ip().is_loopback() {
        Ok(())
    } else {
        Err(ServeError::TokenRequired { listen })
    }
}

/// The service as a router: the routes of [`routes`] under their layers.
pub fn app(state: AppState) -> Router {
    app_with(state, routes::api_v1().into_router())
}

/// The same with `api_v1` as the routes under `/api/v1`. [`app`] is this with
/// [`routes::api_v1`]; a test gives its own routes to hold the layers and the extractors to
/// their contract.
pub fn app_with(state: AppState, api_v1: Router<AppState>) -> Router {
    // Everything under `/api`, known route or not, is behind the token.
    let api = Router::new()
        .nest("/v1", api_v1)
        .fallback(no_api_route)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::authenticate,
        ));
    Router::new()
        .merge(routes::health::router())
        .nest("/api", api)
        .fallback(no_route)
        // From the inside out: the last layer is the first a request crosses.
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::bounded,
        ))
        .layer(axum::middleware::from_fn(middleware::no_body))
        .layer(axum::middleware::from_fn(middleware::get_only))
        .layer(axum::middleware::from_fn(middleware::observe))
        .with_state(state)
}

/// A path the service has no route for.
async fn no_route() -> Response {
    ProblemKind::RouteNotFound.into_response()
}

/// A path under `/api` the service has no route for. Before the first snapshot is loaded
/// every `/api/v1` path answers `503`, the routes it does not have included: the answer
/// then says nothing of which routes exist.
async fn no_api_route(State(state): State<AppState>) -> Response {
    if state.is_ready() {
        ProblemKind::RouteNotFound.into_response()
    } else {
        ProblemKind::NoSnapshot.into_response()
    }
}

/// Runs the service until it is told to stop.
///
/// # Errors
///
/// A [`ServeError`] when it cannot start. Nothing was listened on then: every check comes
/// before the socket.
pub fn run(mut config: ServeConfig) -> Result<(), ServeError> {
    // Before anything is opened.
    check_listen(config.listen, config.api_token.is_some())?;
    let analyst = Analyst::new(config.analysis.clone(), config.threads)?;
    // The catalog token is checked before any request is sent, and the URL with it.
    let catalog = match &config.refresh {
        Some(refresh) => {
            let token = CatalogToken::from_value(config.catalog_token.take())?;
            Some(CatalogClient::with(
                &refresh.catalog_url,
                token,
                refresh.fetch.clone(),
                TokioSleeper,
            )?)
        }
        None => None,
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(ServeError::Runtime)?;
    logging::install(config.log_level);
    let limits = config.limits;
    let served = runtime.block_on(serve(config, analyst, catalog));
    // A load or a refresh still computing is not waited for longer than the connections
    // were.
    runtime.shutdown_timeout(limits.shutdown_grace);
    served
}

async fn serve(
    config: ServeConfig,
    analyst: Analyst,
    catalog: Option<CatalogClient>,
) -> Result<(), ServeError> {
    let listener = TcpListener::bind(config.listen)
        .await
        .map_err(|source| ServeError::Bind {
            listen: config.listen,
            source,
        })?;
    let address = listener.local_addr().map_err(|source| ServeError::Bind {
        listen: config.listen,
        source,
    })?;
    let retention = config
        .refresh
        .as_ref()
        .map_or(crate::store::DEFAULT_RETENTION, |refresh| refresh.retention);
    let store = SnapshotStore::open(config.data_dir).with_retention(retention);
    let state = AppState::with(Settings {
        token: config.api_token,
        limits: config.limits,
        store: Some(store.clone()),
        dossier: DossierOptions {
            app_base_url: config.app_base_url,
            ..DossierOptions::default()
        },
        proposals_dir: config.proposals_dir,
        export: config.export,
        whatif_gate: None,
    });
    tracing::info!(
        address = %address,
        token_required = state.token().is_some(),
        refresh = config.refresh.is_some(),
        proposals_directory = state.proposals_dir().is_some(),
        allowed_environments = state.export_configuration().allowed_environments.len(),
        "listening"
    );

    let (stop, stopped) = watch::channel(false);
    tokio::spawn(async move {
        let signal = shutdown_signal().await;
        tracing::info!(signal, "stopping: no new connection is accepted");
        // The receivers are gone only when the service has already ended.
        let _ = stop.send(true);
    });

    let analyst = Arc::new(analyst);
    let refresher = match (config.refresh, catalog) {
        (Some(refresh), Some(client)) => {
            tracing::info!(
                interval_ms = u64::try_from(refresh.interval.as_millis()).unwrap_or(u64::MAX),
                collapse_threshold_percent = refresh.collapse_percent,
                retention = refresh.retention,
                "the catalog is read again on an interval"
            );
            let refresher = Refresher::new(
                state.clone(),
                store.clone(),
                client,
                refresh.catalog_url,
                Arc::clone(&analyst),
                Arc::new(SystemClock),
                refresh.collapse_percent,
            );
            Some((Arc::new(refresher), refresh.interval))
        }
        _ => {
            tracing::info!("no catalog is configured: the data directory is served as it is");
            None
        }
    };
    let background = tokio::spawn(background(state.clone(), store.clone(), analyst, refresher));

    serve_connections(listener, app(state), config.limits, stopped).await;
    background.abort();
    // The service serves nothing any more: retention is free of it.
    let cleared = tokio::task::spawn_blocking(move || mark_serving(&store, None)).await;
    if let Ok(Err(warning)) = cleared {
        tracing::warn!(reason = warning, "stopping");
    }
    tracing::info!("stopped");
    Ok(())
}

/// What the service does beside answering: it loads the latest stored snapshot, then, with
/// a catalog, refreshes for ever. One at a time: the first refresh starts once the stored
/// snapshot is served, so that a restart serves it before any new ingest completes.
async fn background(
    state: AppState,
    store: SnapshotStore,
    analyst: Arc<Analyst>,
    refresher: Option<(Arc<Refresher>, Duration)>,
) {
    load_stored(state, store, analyst).await;
    if let Some((refresher, interval)) = refresher {
        refresh::run(refresher, Every::new(interval)).await;
    }
}

/// What the load at start found, and what it could not write.
type Loaded = (Result<Option<Pinned>, LoadError>, Option<String>);

/// Loads the latest stored snapshot, if there is one, and serves it. Runs beside the
/// listener: the probes answer while the analysis is computed, and `/readyz` says `503`
/// until it is. The serving record of the store is set to what is served: a record left by
/// a service that did not stop cleanly is replaced or removed.
async fn load_stored(state: AppState, store: SnapshotStore, analyst: Arc<Analyst>) {
    let serving = state.clone();
    let loaded = tokio::task::spawn_blocking(move || -> Loaded {
        let loaded = analyst.load_latest(&store);
        // The mark is written before the snapshot is served: a snapshot is never served
        // while a retention could still delete it, and whoever sees the service ready sees
        // the mark.
        let served = match &loaded {
            Ok(Some(pinned)) => Some(pinned.id()),
            _ => None,
        };
        let warning = mark_serving(&store, served).err();
        if let Ok(Some(pinned)) = &loaded {
            serving.promote(pinned.clone());
        }
        (loaded, warning)
    })
    .await;
    match loaded {
        Ok((loaded, warning)) => {
            match loaded {
                Ok(Some(pinned)) => tracing::info!(
                    snapshot = pinned.id().as_str(),
                    nodes = pinned.snapshot.content.nodes.len(),
                    edges = pinned.snapshot.content.edges.len(),
                    "serving the latest stored snapshot"
                ),
                Ok(None) => tracing::info!("the data directory holds no snapshot: not ready"),
                Err(error) => tracing::error!(
                    reason = %error,
                    "the latest stored snapshot cannot be served: not ready"
                ),
            }
            if let Some(warning) = warning {
                tracing::warn!(reason = warning, "the latest stored snapshot");
            }
        }
        Err(_) => {
            tracing::error!("loading the latest stored snapshot was interrupted: not ready");
        }
    }
}

/// Ends when the process is told to stop, and names the signal.
async fn shutdown_signal() -> &'static str {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut terminate) => tokio::select! {
                _ = terminate.recv() => "SIGTERM",
                _ = tokio::signal::ctrl_c() => "SIGINT",
            },
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
                "SIGINT"
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
        "interrupt"
    }
}

/// Accepts connections until told to stop, then gives the open ones
/// [`Limits::shutdown_grace`] to finish.
async fn serve_connections(
    listener: TcpListener,
    app: Router,
    limits: Limits,
    mut stopped: watch::Receiver<bool>,
) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            // A change, or a sender that is gone: either way the service stops.
            _ = stopped.changed() => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    connections.spawn(serve_connection(stream, app.clone(), limits, stopped.clone()));
                }
                Err(_) => tokio::time::sleep(ACCEPT_BACKOFF).await,
            },
            // Forgets the connections that ended.
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }
    drop(listener);
    let finished = async { while connections.join_next().await.is_some() {} };
    if tokio::time::timeout(limits.shutdown_grace, finished)
        .await
        .is_err()
    {
        tracing::warn!("connections still open after the grace period were closed");
    }
    connections.shutdown().await;
}

/// Serves one HTTP/1 connection, within the bounds of `limits`. When the service stops, the
/// request in flight is answered and the connection is closed.
async fn serve_connection(
    stream: TcpStream,
    app: Router,
    limits: Limits,
    mut stopped: watch::Receiver<bool>,
) {
    let service = hyper::service::service_fn(move |request: hyper::Request<Incoming>| {
        let mut app = app.clone();
        async move { app.call(request).await }
    });
    let mut builder = http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(limits.head_timeout)
        .max_buf_size(limits.max_head_bytes)
        .max_headers(limits.max_headers);
    let connection = builder.serve_connection(TokioIo::new(stream), service);
    tokio::pin!(connection);
    tokio::select! {
        // A connection that fails is a client that went away: nothing to say of it.
        _ = connection.as_mut() => {}
        _ = stopped.changed() => {
            connection.as_mut().graceful_shutdown();
            let _ = connection.await;
        }
    }
}
