//! `target serve`: the read-only HTTP service (spec `http-api`, `docs/architecture.md` §7
//! to §9).
//!
//! | Module | Holds |
//! |---|---|
//! | [`routes`] | the routes, one module per resource |
//! | [`extract`] | the extractors the handlers share: query parameters, the pinned snapshot, the page |
//! | [`respond`] | how a handler answers from a pinned snapshot |
//! | [`problem`] | the RFC 9457 problem documents, the only form of an error |
//! | [`state`] | the snapshot served and its analysis, replaced in one step |
//! | [`load`] | the one place where an analysis is computed, off the request path |
//! | [`middleware`] | the layers: request record, `GET` only, no body, token, timeout |
//! | [`auth`] | the API token, kept as a digest and compared in constant time |
//! | [`logging`] | one JSON object per record on standard error |
//!
//! The service answers `GET` only and writes nothing but its log. Without an API token it
//! listens on a loopback address or not at all ([`check_listen`]). It stops on SIGTERM or
//! SIGINT: it stops accepting, lets the requests in flight finish, then ends.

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

pub mod auth;
pub mod extract;
pub mod load;
pub mod logging;
pub mod middleware;
pub mod problem;
pub mod respond;
pub mod routes;
pub mod state;

use auth::{API_TOKEN_ENV, ApiToken};
use load::{Analyst, LoadError};
use logging::LogLevel;
use problem::ProblemKind;
use state::{AppState, Limits};

use crate::store::SnapshotStore;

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
    app_with(state, routes::api_v1())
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
/// A [`ServeError`] when it cannot start. Nothing was listened on then, but for
/// [`ServeError::Runtime`] and [`ServeError::Load`], which come before the socket too.
pub fn run(config: ServeConfig) -> Result<(), ServeError> {
    // Before anything is opened.
    check_listen(config.listen, config.api_token.is_some())?;
    let analyst = Analyst::new(config.analysis.clone(), config.threads)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(ServeError::Runtime)?;
    logging::install(config.log_level);
    let limits = config.limits;
    let served = runtime.block_on(serve(config, analyst));
    // A load that is still computing is not waited for longer than the connections were.
    runtime.shutdown_timeout(limits.shutdown_grace);
    served
}

async fn serve(config: ServeConfig, analyst: Analyst) -> Result<(), ServeError> {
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
    let state = AppState::new(config.api_token, config.limits);
    tracing::info!(
        address = %address,
        token_required = state.token().is_some(),
        "listening"
    );

    let (stop, stopped) = watch::channel(false);
    tokio::spawn(async move {
        let signal = shutdown_signal().await;
        tracing::info!(signal, "stopping: no new connection is accepted");
        // The receivers are gone only when the service has already ended.
        let _ = stop.send(true);
    });

    let store = SnapshotStore::open(config.data_dir);
    let background = tokio::spawn(load_stored(state.clone(), store, Arc::new(analyst)));

    serve_connections(listener, app(state), config.limits, stopped).await;
    background.abort();
    tracing::info!("stopped");
    Ok(())
}

/// Loads the latest stored snapshot, if there is one, and serves it. Runs beside the
/// listener: the probes answer while the analysis is computed, and `/readyz` says `503`
/// until it is.
async fn load_stored(state: AppState, store: SnapshotStore, analyst: Arc<Analyst>) {
    let loaded = tokio::task::spawn_blocking(move || analyst.load_latest(&store)).await;
    match loaded {
        Ok(Ok(Some(pinned))) => {
            tracing::info!(
                snapshot = pinned.id().as_str(),
                nodes = pinned.snapshot.content.nodes.len(),
                edges = pinned.snapshot.content.edges.len(),
                "serving the latest stored snapshot"
            );
            state.promote(pinned);
        }
        Ok(Ok(None)) => {
            tracing::info!("the data directory holds no snapshot: not ready");
        }
        Ok(Err(error)) => {
            tracing::error!(reason = %error, "the latest stored snapshot cannot be served: not ready");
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
