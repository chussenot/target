//! `target serve`: the scenarios of spec `http-api` that the listener, the token, the
//! loopback rule, the probes, the problem documents and the log answer for, one test per
//! scenario, named after it. Most send requests to the router in process; the last section
//! starts the binary on a free loopback port and speaks HTTP to it.
//!
//! A refusal comes before any route is looked at, so `401`, `405` and the `503` before the
//! first snapshot are the same for every route. Where a test holds a layer or an extractor
//! to its contract rather than an endpoint, it puts a probe route under `/api/v1`, built
//! from the extractors and the response helper the data endpoints use.
//!
//! Scenarios of `http-api` that are not here: the data endpoints (`serve_api.rs` and
//! `serve_graph.rs`), the OpenAPI document (task 3.5), the refresh and snapshot pinning
//! (`serve_refresh.rs`), and "Single read-only container", which needs the image (task
//! 3.6).

mod serve_support;

use std::time::Duration;

use axum::Router;
use axum::routing::get as get_route;
use serde_json::{Value, json};
use target_cli::serve::auth::ApiToken;
use target_cli::serve::extract::Pinned;
use target_cli::serve::state::{AppState, Limits};
use target_cli::serve::{ServeError, app, app_with, check_listen, respond};

use serve_support::{
    LogBuffer, Service, TempDir, get, get_with_token, load_latest, records_of, request, send,
    serve_command,
};

const API_TOKEN: &str = "api-t0ken-recognizable-value";
const CATALOG_TOKEN: &str = "catalog-t0ken-recognizable-value";
const WRONG_TOKEN: &str = "wr0ng-token-recognizable-value";

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

fn token() -> Option<ApiToken> {
    ApiToken::from_value(Some(API_TOKEN.into()))
}

/// A state that serves no snapshot.
fn empty_state(token: Option<ApiToken>) -> AppState {
    AppState::new(token, Limits::default())
}

/// A state that serves a snapshot of `fixtures/backstage/<name>`.
fn state_serving(name: &str, token: Option<ApiToken>) -> AppState {
    let dir = TempDir::new();
    dir.ingest_fixture(name, 1);
    let state = empty_state(token);
    state.promote(load_latest(&dir.store()));
    state
}

/// Routes that stand for the data endpoints: `/api/v1/probe` answers from the pinned
/// snapshot, in the envelope; `/api/v1/slow` never answers; `/api/v1/panic` panics.
fn probes() -> Router<AppState> {
    Router::new()
        .route(
            "/probe",
            get_route(|pinned: Pinned| async move {
                respond::json(&pinned, &pinned.envelope(json!({"probe": true})))
            }),
        )
        .route(
            "/slow",
            get_route(|| async {
                tokio::time::sleep(Duration::from_secs(3600)).await;
                "late"
            }),
        )
        .route(
            "/panic",
            get_route(|| async {
                if true {
                    panic!("a handler failed on /home/secret/path");
                }
                "never"
            }),
        )
}

// ---------------------------------------------------------------------------------------
// Requirement: Read-only GET endpoint set
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn write_method_refused() {
    let state = state_serving("star", None);
    let before = state.current().expect("a snapshot").id().clone();
    let app = app_with(state.clone(), probes());
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        for path in ["/api/v1/whatif", "/api/v1/probe", "/healthz", "/nowhere"] {
            let answer = send(&app, request(method, path, &[])).await;
            answer.assert_problem(405);
            assert_eq!(answer.header("allow"), Some("GET"), "{method} {path}");
        }
    }
    // Nothing changed: the same snapshot is served.
    assert_eq!(state.current().expect("a snapshot").id(), &before);
    assert_eq!(get(&app, "/api/v1/probe").await.status, 200);
}

/// The proxy refuses HEAD and no browser reaches the service: HEAD and OPTIONS are refused
/// like a write.
#[tokio::test]
async fn head_and_options_are_refused() {
    let app = app_with(state_serving("star", None), probes());
    for method in ["HEAD", "OPTIONS", "TRACE"] {
        for path in ["/api/v1/probe", "/readyz"] {
            let answer = send(&app, request(method, path, &[])).await;
            assert_eq!(answer.status, 405, "{method} {path}");
            assert_eq!(answer.header("allow"), Some("GET"));
        }
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Problem JSON errors
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn no_snapshot_yet() {
    let app = app(empty_state(None));
    for path in [
        "/api/v1/targets",
        "/api/v1/coverage",
        "/api/v1/openapi.json",
    ] {
        let document = get(&app, path).await.assert_problem(503);
        assert_eq!(document["type"], "urn:target:problem:no-snapshot");
    }
    // A handler that reads the pinned snapshot says the same.
    let probed = app_with(empty_state(None), probes());
    get(&probed, "/api/v1/probe").await.assert_problem(503);
}

#[tokio::test]
async fn a_path_without_a_route_is_a_problem_document() {
    let app = app_with(state_serving("diamond", None), probes());
    for path in [
        "/",
        "/nowhere",
        "/api",
        "/api/v2/targets",
        "/api/v1/nowhere",
    ] {
        let document = get(&app, path).await.assert_problem(404);
        assert_eq!(document["type"], "urn:target:problem:route-not-found");
    }
}

#[tokio::test]
async fn a_request_with_a_body_is_refused() {
    let app = app_with(state_serving("star", None), probes());
    for header in [("content-length", "12"), ("transfer-encoding", "chunked")] {
        let answer = send(&app, request("GET", "/api/v1/probe", &[header])).await;
        answer.assert_problem(413);
    }
    let empty = send(
        &app,
        request("GET", "/api/v1/probe", &[("content-length", "0")]),
    )
    .await;
    assert_eq!(empty.status, 200);
}

#[tokio::test]
async fn a_handler_that_takes_too_long_is_answered_503() {
    let limits = Limits {
        request_timeout: Duration::from_millis(20),
        ..Limits::default()
    };
    let app = app_with(AppState::new(None, limits), probes());
    let document = get(&app, "/api/v1/slow").await.assert_problem(503);
    assert_eq!(document["type"], "urn:target:problem:timeout");
}

#[tokio::test]
async fn a_handler_that_panics_is_answered_500_without_a_trace() {
    let app = app_with(state_serving("star", None), probes());
    let answer = get(&app, "/api/v1/panic").await;
    let document = answer.assert_problem(500);
    assert_eq!(document["type"], "urn:target:problem:internal");
    let text = answer.text();
    assert!(!text.contains("secret") && !text.contains("panicked") && !text.contains(".rs"));
    // The service still answers.
    assert_eq!(get(&app, "/api/v1/probe").await.status, 200);
}

#[tokio::test]
async fn every_response_carries_the_headers_of_a_json_api_and_none_of_cors() {
    let app = app_with(state_serving("star", token()), probes());
    let answers = [
        get(&app, "/healthz").await,
        get(&app, "/api/v1/probe").await,
        get_with_token(&app, "/api/v1/probe", API_TOKEN).await,
        send(&app, request("POST", "/api/v1/probe", &[])).await,
        send(
            &app,
            request(
                "OPTIONS",
                "/api/v1/probe",
                &[
                    ("origin", "https://elsewhere.example"),
                    ("access-control-request-method", "GET"),
                ],
            ),
        )
        .await,
        get(&app, "/nowhere").await,
    ];
    let mut ids = std::collections::BTreeSet::new();
    for answer in &answers {
        assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
        assert_eq!(answer.header("cache-control"), Some("no-store"));
        ids.insert(
            answer
                .header("x-request-id")
                .expect("a request id")
                .to_owned(),
        );
        assert!(
            answer
                .headers
                .keys()
                .all(|name| !name.as_str().starts_with("access-control-")),
            "{:?}",
            answer.headers
        );
    }
    assert_eq!(ids.len(), answers.len(), "every request has its own id");
}

// ---------------------------------------------------------------------------------------
// Requirement: Health and readiness probes
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn not_ready_before_the_first_snapshot() {
    let app = app(empty_state(token()));
    let health = get(&app, "/healthz").await;
    assert_eq!(health.status, 200);
    assert_eq!(health.json(), json!({"status": "ok"}));
    let ready = get(&app, "/readyz").await;
    assert_eq!(ready.status, 503);
    assert_eq!(ready.json(), json!({"status": "not ready"}));
}

#[tokio::test]
async fn ready_once_a_snapshot_is_loaded() {
    let app = app(state_serving("linear-chain", token()));
    // Without a token, though one is configured.
    let ready = get(&app, "/readyz").await;
    assert_eq!(ready.status, 200);
    assert_eq!(ready.header("content-type"), Some("application/json"));
    // A status value only: no snapshot id, version, count or configuration.
    assert_eq!(ready.json(), json!({"status": "ready"}));
    assert_eq!(get(&app, "/healthz").await.json(), json!({"status": "ok"}));
}

// ---------------------------------------------------------------------------------------
// Requirement: Bearer token authentication
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn missing_token() {
    let app = app_with(state_serving("star", token()), probes());
    for path in [
        "/api/v1/targets",
        "/api/v1/probe",
        "/api/v1/openapi.json",
        "/api",
        "/api/x",
    ] {
        let answer = get(&app, path).await;
        let document = answer.assert_problem(401);
        assert_eq!(document["type"], "urn:target:problem:unauthorized");
        assert_eq!(answer.header("www-authenticate"), Some("Bearer"));
    }
    // Before any snapshot too: the refusal comes first and says the same.
    let empty = target_cli::serve::app(empty_state(token()));
    get(&empty, "/api/v1/targets").await.assert_problem(401);
}

#[tokio::test]
async fn wrong_token() {
    let app = app_with(state_serving("diamond", token()), probes());
    let unknown = "/api/v1/dossier?ref=component:default/does-not-exist";
    let refused = get_with_token(&app, unknown, WRONG_TOKEN).await;
    // 401, not 404: nothing is said of the ref.
    refused.assert_problem(401);
    assert!(!refused.text().contains(WRONG_TOKEN));
    assert!(!format!("{:?}", refused.headers).contains(WRONG_TOKEN));
    // The same answer, byte for byte, whatever is asked and whatever is presented.
    let known = get_with_token(&app, "/api/v1/probe", WRONG_TOKEN).await;
    assert_eq!(known.body, refused.body);
    let pinned = get_with_token(
        &app,
        &format!("/api/v1/probe?snapshot={}", "ab".repeat(32)),
        &API_TOKEN[..API_TOKEN.len() - 1],
    )
    .await;
    assert_eq!(pinned.body, refused.body);
    let basic = send(
        &app,
        request(
            "GET",
            "/api/v1/probe",
            &[("authorization", &format!("Basic {API_TOKEN}"))],
        ),
    )
    .await;
    assert_eq!(basic.body, refused.body);
}

#[tokio::test]
async fn correct_token() {
    let app = app_with(state_serving("star", token()), probes());
    let answer = get_with_token(&app, "/api/v1/probe", API_TOKEN).await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("content-type"), Some("application/json"));
    assert_eq!(answer.json()["data"], json!({"probe": true}));
    // The same on the routes the service ships.
    let shipped = target_cli::serve::app(state_serving("star", token()));
    let answer = get_with_token(&shipped, "/api/v1/targets", API_TOKEN).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert_eq!(answer.header("content-type"), Some("application/json"));
    let document = answer.json();
    assert!(
        document["data"]["targets"]
            .as_array()
            .expect("the targets")
            .iter()
            .any(|target| target["ref"] == "resource:default/h")
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Loopback-only without a token
// ---------------------------------------------------------------------------------------

#[test]
fn the_loopback_rule_reads_the_address_and_whether_a_token_is_configured() {
    for loopback in ["127.0.0.1:8080", "127.8.9.1:1", "[::1]:8080"] {
        check_listen(loopback.parse().expect("an address"), false).expect(loopback);
    }
    for beyond in [
        "0.0.0.0:8080",
        "[::]:8080",
        "10.0.0.1:8080",
        "192.168.1.1:80",
    ] {
        let address = beyond.parse().expect("an address");
        let refused = check_listen(address, false).expect_err(beyond);
        assert!(matches!(refused, ServeError::TokenRequired { .. }));
        check_listen(address, true).expect(beyond);
    }
}

#[test]
fn non_loopback_bind_without_token() {
    let dir = TempDir::new();
    dir.ingest_fixture("diamond", 1);
    // An empty token is no token.
    for environment in [&[][..], &[("TARGET_API_TOKEN", "")][..]] {
        let output = serve_command(&dir.data_dir(), &["--listen", "0.0.0.0:8080"], environment)
            .output()
            .expect("the binary runs");
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("a token is required to listen beyond loopback"),
            "{stderr}"
        );
        assert!(stderr.contains("TARGET_API_TOKEN"));
        // It never listened: the refusal is the only thing it wrote.
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn loopback_bind_without_token() {
    use clap::Parser;
    // No listen address given: the default is loopback.
    let cli = target_cli::cli::Cli::try_parse_from(["target", "serve"]).expect("no argument");
    let target_cli::cli::Command::Serve(arguments) = cli.command else {
        panic!("not serve");
    };
    assert!(arguments.listen.ip().is_loopback());

    let dir = TempDir::new();
    dir.ingest_fixture("diamond", 1);
    let service = Service::start(&dir.data_dir(), &[], &[]);
    assert!(service.address.ip().is_loopback());
    service.wait_for_readiness(200);
    // Served without authentication.
    let answer = service.get("/api/v1/targets", &[]);
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(answer.header("content-type"), Some("application/json"));
    let document: Value = serde_json::from_str(&answer.body).expect("a JSON document");
    assert_eq!(
        document["snapshot"]["id"],
        dir.store()
            .latest()
            .expect("the store is read")
            .expect("a latest snapshot")
            .as_str()
    );
    assert!(
        document["data"]["targets"]
            .as_array()
            .is_some_and(|targets| !targets.is_empty())
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Structured logs without secrets
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn request_record() {
    let state = state_serving("diamond", None);
    let id = state.current().expect("a snapshot").id().to_string();
    let app = app_with(state, probes());
    let (log, _guard) = LogBuffer::capture();
    let answer = get(
        &app,
        "/api/v1/probe?ref=component:default/a&x=PRIVATE-QUERY",
    )
    .await;
    assert_eq!(answer.status, 200);

    let records = log.records();
    let requests: Vec<&Value> = records
        .iter()
        .filter(|record| record["message"] == "request")
        .collect();
    assert_eq!(requests.len(), 1, "{}", log.text());
    let record = requests[0];
    assert_eq!(record["method"], "GET");
    // The path template, never the query.
    assert_eq!(record["route"], "/api/v1/probe");
    assert_eq!(record["status"], 200);
    assert!(record["duration_ms"].is_u64());
    assert_eq!(record["snapshot"], id.as_str());
    assert_eq!(
        record["request_id"],
        answer.header("x-request-id").expect("an id")
    );
    assert_eq!(record["level"], "INFO");
    assert!(record["timestamp"].is_string());
    assert!(!log.text().contains("PRIVATE-QUERY"));
}

#[tokio::test]
async fn a_refused_request_is_recorded_without_its_path_or_its_credential() {
    let app = app_with(state_serving("diamond", token()), probes());
    let (log, _guard) = LogBuffer::capture();
    get_with_token(&app, "/api/v1/probe", WRONG_TOKEN).await;
    get(&app, "/somewhere/PRIVATE-PATH").await;
    get(&app, "/api/v1/panic").await;
    get(&app, "/readyz").await;

    let records = log.records();
    let of = |route: &str| -> &Value {
        records
            .iter()
            .find(|record| record["message"] == "request" && record["route"] == route)
            .unwrap_or_else(|| panic!("no record of {route}: {}", log.text()))
    };
    assert_eq!(of("/api/v1/probe")["status"], 401);
    assert!(of("/api/v1/probe").get("snapshot").is_none());
    assert_eq!(of("unmatched")["status"], 404);
    assert_eq!(of("/readyz")["level"], "DEBUG");
    let text = log.text();
    assert!(!text.contains(WRONG_TOKEN) && !text.contains(API_TOKEN));
    assert!(!text.contains("PRIVATE-PATH"));
}

/// The part of the scenario that needs no catalog: an authenticated request and a request
/// refused for a wrong token, at the most verbose level, on the binary. The refresh and the
/// catalog `401` are in `serve_refresh.rs`.
#[test]
fn tokens_never_logged() {
    let dir = TempDir::new();
    dir.ingest_fixture("star", 1);
    let service = Service::start(
        &dir.data_dir(),
        &["--log-level", "trace"],
        &[
            ("TARGET_API_TOKEN", API_TOKEN),
            ("TARGET_CATALOG_TOKEN", CATALOG_TOKEN),
        ],
    );
    service.wait_for_readiness(200);
    let bearer = |token: &str| format!("Bearer {token}");

    let authenticated = service.get("/api/v1/targets", &[("Authorization", &bearer(API_TOKEN))]);
    assert_eq!(authenticated.status, 200, "{}", authenticated.raw);
    let refused = service.get(
        "/api/v1/targets",
        &[("Authorization", &bearer(WRONG_TOKEN))],
    );
    assert_eq!(refused.status, 401);
    let missing = service.get("/api/v1/targets", &[]);
    assert_eq!(missing.status, 401);
    let catalog = service.get(
        "/api/v1/targets",
        &[("Authorization", &bearer(CATALOG_TOKEN))],
    );
    assert_eq!(
        catalog.status, 401,
        "the catalog token is not the API token"
    );

    for answer in [&authenticated, &refused, &missing, &catalog] {
        for secret in [API_TOKEN, CATALOG_TOKEN, WRONG_TOKEN] {
            assert!(!answer.raw.contains(secret), "{}", answer.raw);
        }
    }
    service.signal("TERM");
    let (status, log) = service.wait();
    assert!(status.success());
    // Every line is one JSON object, and the requests are among them.
    let records = records_of(&log);
    let requests = records
        .iter()
        .filter(|record| record["message"] == "request" && record["route"] != "/readyz")
        .count();
    assert_eq!(requests, 4, "{log}");
    for secret in [
        API_TOKEN,
        CATALOG_TOKEN,
        WRONG_TOKEN,
        "Bearer",
        "uthorization",
    ] {
        assert!(!log.contains(secret), "`{secret}` in the log:\n{log}");
    }
}

// ---------------------------------------------------------------------------------------
// The binary: start, limits and stop
// ---------------------------------------------------------------------------------------

/// "It SHALL start with an empty data directory", and it writes nothing to it.
#[test]
fn the_service_starts_on_an_empty_data_directory_and_is_not_ready() {
    let dir = TempDir::new();
    let service = Service::start(&dir.data_dir(), &[], &[]);
    assert_eq!(service.get("/healthz", &[]).status, 200);
    let ready = service.get("/readyz", &[]);
    assert_eq!(
        (ready.status, ready.body.as_str()),
        (503, r#"{"status":"not ready"}"#)
    );
    let answer = service.get("/api/v1/targets", &[]);
    assert_eq!(answer.status, 503);
    assert_eq!(
        answer.header("content-type"),
        Some("application/problem+json")
    );
    assert!(
        !dir.data_dir().exists(),
        "a service without a catalog writes nothing"
    );
}

#[test]
fn sigterm_and_sigint_stop_the_service() {
    for signal in ["TERM", "INT"] {
        let dir = TempDir::new();
        dir.ingest_fixture("star", 1);
        let service = Service::start(&dir.data_dir(), &[], &[]);
        service.wait_for_readiness(200);
        let address = service.address;
        service.signal(signal);
        let (status, log) = service.wait();
        assert_eq!(status.code(), Some(0), "{log}");
        let records = records_of(&log);
        let stopping = records
            .iter()
            .find(|record| record["signal"].is_string())
            .expect("a record of the signal");
        assert_eq!(stopping["signal"], format!("SIG{signal}").as_str());
        assert_eq!(records.last().expect("a record")["message"], "stopped");
        assert!(
            std::net::TcpStream::connect(address).is_err(),
            "still listening"
        );
    }
}

#[test]
fn a_request_head_beyond_the_limits_is_refused_by_the_http_layer() {
    let dir = TempDir::new();
    let service = Service::start(&dir.data_dir(), &[], &[]);
    // More bytes than a head may have.
    let long = service.get("/healthz", &[("X-Padding", &"p".repeat(64 * 1024))]);
    assert_eq!(long.status, 431, "{}", long.raw);
    // More headers than a request may have.
    let many: Vec<(String, String)> = (0..200)
        .map(|index| (format!("X-H{index}"), "v".to_owned()))
        .collect();
    let many: Vec<(&str, &str)> = many
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(service.get("/healthz", &many).status, 431);
    // The service still answers.
    assert_eq!(service.get("/healthz", &[]).status, 200);
}
