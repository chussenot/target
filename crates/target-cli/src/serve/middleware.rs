//! The layers every request crosses, from the outside in:
//!
//! | Layer | Does |
//! |---|---|
//! | [`observe`] | gives the request an id, sets the response headers of the service, writes the request record |
//! | [`get_only`] | refuses every method but `GET` with `405` and `Allow: GET`, whatever the path |
//! | [`no_body`] | refuses a request that carries a body with `413` |
//! | [`authenticate`] | under `/api/` only: refuses a request without the configured token with `401` |
//! | [`bounded`] | answers `503` when the handler takes too long, `500` when it panics |
//!
//! The refusals come before any handler runs: a refused request reads no snapshot and
//! computes nothing.
//!
//! There is no CORS layer and no CORS header: the only browser path to the service is the
//! Backstage proxy, which is same-origin for the browser (`docs/explanation/decisions/0003-plugin-and-proxy.md`).
//! A preflight `OPTIONS` is refused like any other method.

use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::Instant;

use axum::extract::{MatchedPath, Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_LENGTH, TRANSFER_ENCODING, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderName, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use super::problem::ProblemKind;
use super::respond::AnsweredFrom;
use super::routes::health::{HEALTHZ, READYZ};
use super::state::AppState;

/// The response header that carries the id of the request, as the request record has it.
pub const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// The route of a request that matched none: the raw path is never logged.
const UNMATCHED: &str = "unmatched";

/// Numbers the requests of this process.
static REQUESTS: AtomicU64 = AtomicU64::new(0);

/// An id for one request: the process id and a counter. Unique in the log of one process,
/// and it says nothing of the request.
fn request_id() -> String {
    format!(
        "{:x}-{:x}",
        std::process::id(),
        REQUESTS.fetch_add(1, Ordering::Relaxed)
    )
}

/// The outermost layer. Writes one record per request: the id, the method, the route as a
/// path template, the status, the duration and the id of the snapshot the response was
/// computed from, when it was computed from one. Never the query, a header or a body.
///
/// Sets on every response `X-Request-Id`, `X-Content-Type-Options: nosniff` and
/// `Cache-Control: no-store`: a response holds the dependency graph of the organisation and
/// must stay in no shared cache.
pub async fn observe(request: Request, next: Next) -> Response {
    let started = Instant::now();
    let id = request_id();
    let method = request.method().clone();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| UNMATCHED.to_owned(), |path| path.as_str().to_owned());

    let mut response = next.run(request).await;

    let headers = response.headers_mut();
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(value) = HeaderValue::from_str(&id) {
        headers.insert(REQUEST_ID_HEADER, value);
    }

    let status = response.status().as_u16();
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let snapshot = response
        .extensions()
        .get::<AnsweredFrom>()
        .map(|AnsweredFrom(snapshot)| snapshot.as_str());
    // A probe comes every few seconds for ever: its record is for debugging only.
    if route == HEALTHZ || route == READYZ {
        tracing::debug!(
            request_id = id,
            method = method.as_str(),
            route,
            status,
            duration_ms,
            "request"
        );
    } else {
        tracing::info!(
            request_id = id,
            method = method.as_str(),
            route,
            status,
            duration_ms,
            snapshot,
            "request"
        );
    }
    response
}

/// Refuses every method but `GET`: `405` with `Allow: GET`. `HEAD` and `OPTIONS` too: the
/// service is read through `GET` only, and the Backstage proxy passes nothing else.
pub async fn get_only(request: Request, next: Next) -> Response {
    if request.method() == Method::GET {
        next.run(request).await
    } else {
        ProblemKind::MethodNotAllowed.into_response()
    }
}

/// Refuses a request that announces a body: `413`. The service reads none, so the only
/// size a request has is the size of its head, which the HTTP layer bounds.
pub async fn no_body(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let empty = headers
        .get_all(CONTENT_LENGTH)
        .iter()
        .all(|length| length.as_bytes() == b"0");
    if empty && !headers.contains_key(TRANSFER_ENCODING) {
        next.run(request).await
    } else {
        ProblemKind::BodyRefused.into_response()
    }
}

/// With a configured token: refuses a request that does not carry it, with `401`. The
/// refusal says the same whatever was presented and whatever was asked: it tells nothing of
/// a ref, a snapshot or a route, and echoes nothing. Without a configured token the service
/// listens on a loopback address only and this layer lets everything through.
pub async fn authenticate(State(state): State<AppState>, request: Request, next: Next) -> Response {
    match state.token() {
        Some(token) if !token.authorizes(request.headers()) => {
            ProblemKind::Unauthorized.into_response()
        }
        _ => next.run(request).await,
    }
}

/// A future that ends with `Err` when the one it holds panics.
struct CatchPanic(Pin<Box<dyn Future<Output = Response> + Send>>);

impl Future for CatchPanic {
    type Output = Result<Response, ()>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        // The future is dropped after a panic and never polled again.
        match catch_unwind(AssertUnwindSafe(|| self.0.as_mut().poll(context))) {
            Ok(poll) => poll.map(Ok),
            Err(_) => Poll::Ready(Err(())),
        }
    }
}

/// The innermost layer: a handler that takes longer than the request timeout is dropped and
/// answered `503`; one that panics is answered `500`. Neither response says why: the reason
/// of a panic goes to the log, by the panic hook.
pub async fn bounded(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let handler = CatchPanic(Box::pin(next.run(request)));
    match tokio::time::timeout(state.limits().request_timeout, handler).await {
        Ok(Ok(response)) => response,
        Ok(Err(())) => ProblemKind::Internal.into_response(),
        Err(_) => ProblemKind::Timeout.into_response(),
    }
}
