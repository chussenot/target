//! The refresh of `target serve` and snapshot pinning: the scenarios of spec `http-api`
//! under "Snapshot pinning", "Refresh keeps the previous snapshot on failure" and "Refresh
//! collapse guard", one test per scenario, named after it, against the mock catalog of
//! `common`.
//!
//! Most tests hold the refresher and the router in process: a test asks for a refresh when
//! it wants one, the clock is a counter, and nothing waits for a real interval. The last
//! section starts the binary, with an interval of a few milliseconds.
//!
//! The data endpoints are not served yet (tasks 3.2, 3.3 and 3.5): where a scenario reads
//! `targets` or `coverage`, the test reads a probe route under `/api/v1` built from the
//! shared extractor and the response helper, which answers in the envelope of the snapshot
//! it was pinned to. What the scenarios say of `snapshot.id` holds for any such route.
//! `snapshot.lastSeenAt` is not in the envelope yet (task 3.2): "Unchanged catalog" reads
//! the last-seen time from the state and from the store.
//!
//! Not here: "Cursor of an evicted snapshot" as a `410` (the cursor comes with the list
//! endpoints, task 3.2; that the snapshot is no longer held after two refreshes is), and
//! the collapse scenarios at the full size of `generated-large`: they run on the same
//! generator at a tenth of the size, the rule being a ratio.

mod common;
mod serve_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::Router;
use axum::routing::get as get_route;
use serde_json::{Value, json};
use target_cli::catalog::{CatalogClient, CatalogToken, FetchOptions, TokioSleeper};
use target_cli::serve::app_with;
use target_cli::serve::extract::Pinned;
use target_cli::serve::load::Analyst;
use target_cli::serve::refresh::{
    self, DEFAULT_COLLAPSE_PERCENT, RefreshError, Refreshed, Refresher, Served, Ticker,
    entity_count,
};
use target_cli::serve::respond;
use target_cli::serve::state::{AppState, Limits};
use target_cli::store::{Clock, SnapshotStore, Timestamp};
use target_core::config::AnalysisConfig;
use target_core::model::SnapshotId;
use target_fixtures::generated_large::{Spec, generate};
use tokio::sync::mpsc;

use common::{MockCatalog, MockConfig, Reply, When, fixture_entities};
use serve_support::{LogBuffer, PATIENCE, Service, TempDir, get, records_of, serve_command};

const API_TOKEN: &str = "api-t0ken-recognizable-value";
const CATALOG_TOKEN: &str = "catalog-t0ken-recognizable-value";
const WRONG_TOKEN: &str = "wr0ng-token-recognizable-value";
const MARKER: &str = "STACK-TRACE-MARKER-at-catalog-backend";

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// A clock that tells one second more every time it is asked.
#[derive(Debug, Default)]
struct StepClock(AtomicU64);

impl Clock for StepClock {
    fn now(&self) -> Timestamp {
        let seconds = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        Timestamp::from_unix_millis(seconds * 1000).expect("a time")
    }
}

/// A ticker a test pulls: one refresh per message.
struct Pulled(mpsc::UnboundedReceiver<()>);

impl Ticker for Pulled {
    async fn tick(&mut self) {
        if self.0.recv().await.is_none() {
            std::future::pending::<()>().await;
        }
    }
}

/// A route that stands for a data endpoint: it answers from the pinned snapshot, in its
/// envelope, with the ids of the nodes of that snapshot as data.
fn probe() -> Router<AppState> {
    Router::new().route(
        "/probe",
        get_route(|pinned: Pinned| async move {
            let nodes: Vec<&str> = pinned
                .snapshot
                .content
                .nodes
                .iter()
                .map(|node| node.id.as_str())
                .collect();
            respond::json(&pinned, &pinned.envelope(json!({"nodes": nodes})))
        }),
    )
}

/// The service in process, beside a mock catalog: the state, the router and a refresher a
/// test runs when it wants.
struct Harness {
    dir: TempDir,
    catalog: MockCatalog,
    state: AppState,
    refresher: Arc<Refresher>,
    app: Router,
}

impl Harness {
    /// A service that serves nothing yet, with a catalog holding `entities`.
    fn new(entities: Vec<Value>, collapse_percent: u32) -> Self {
        let dir = TempDir::new();
        let catalog = MockCatalog::start(MockConfig::serving(entities).page_size(500));
        let state = AppState::new(None, Limits::default());
        let options = FetchOptions {
            backoff_base: Duration::from_millis(1),
            ..FetchOptions::default()
        };
        let token = CatalogToken::from_value(Some(CATALOG_TOKEN.into())).expect("a token");
        let client = CatalogClient::with(&catalog.url(), token, options, TokioSleeper)
            .expect("a catalog client");
        let analyst = Arc::new(Analyst::new(AnalysisConfig::default(), 1).expect("an analyst"));
        let refresher = Arc::new(Refresher::new(
            state.clone(),
            dir.store().with_retention(30),
            client,
            catalog.url(),
            analyst,
            Arc::new(StepClock::default()),
            collapse_percent,
        ));
        let app = app_with(state.clone(), probe());
        Self {
            dir,
            catalog,
            state,
            refresher,
            app,
        }
    }

    /// The same once a first refresh has made the catalog the snapshot served.
    async fn serving(entities: Vec<Value>) -> (Self, SnapshotId) {
        let harness = Self::new(entities, DEFAULT_COLLAPSE_PERCENT);
        let first = harness.promoted().await;
        (harness, first.id)
    }

    /// Runs a refresh that must serve what the catalog holds.
    async fn promoted(&self) -> Served {
        match self.refresher.refresh_once().await {
            Refreshed::Served(served) => served,
            other => panic!("the refresh did not serve the catalog: {other:?}"),
        }
    }

    /// Runs a refresh that must keep the previous snapshot.
    async fn kept(&self) -> RefreshError {
        match self.refresher.refresh_once().await {
            Refreshed::Kept(error) => error,
            other => panic!("the refresh did not keep the previous snapshot: {other:?}"),
        }
    }

    fn store(&self) -> SnapshotStore {
        self.dir.store()
    }

    /// The `snapshot.id` of an unpinned request.
    async fn served_id(&self) -> String {
        let answer = get(&self.app, "/api/v1/probe").await;
        assert_eq!(answer.status, 200, "{}", answer.text());
        answer.json()["snapshot"]["id"]
            .as_str()
            .expect("an id")
            .to_owned()
    }
}

/// One more component, which depends on `component:default/a`.
fn one_more(mut entities: Vec<Value>, name: &str) -> Vec<Value> {
    entities.push(json!({
        "apiVersion": "backstage.io/v1alpha1",
        "kind": "Component",
        "metadata": {"name": name, "namespace": "default"},
        "spec": {"type": "service", "lifecycle": "production", "owner": "group:default/team-linear-chain"},
        "relations": [{"type": "dependsOn", "targetRef": "component:default/a"}],
    }));
    entities
}

/// The catalog of `generated-large`, at a tenth of its size.
fn generated(entities: usize) -> Vec<Value> {
    generate(&Spec::sized(entities))
        .expect("a catalog")
        .values()
}

/// The records of the refreshes in a log.
fn refresh_records(log: &LogBuffer) -> Vec<Value> {
    log.records()
        .into_iter()
        .filter(|record| record.get("outcome").is_some())
        .collect()
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot pinning
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn pinned_view_survives_one_refresh() {
    let chain = fixture_entities("linear-chain");
    let (harness, a) = Harness::serving(chain.clone()).await;
    harness
        .catalog
        .reconfigure(MockConfig::serving(one_more(chain, "added")).page_size(500));
    let b = harness.promoted().await.id;
    assert_ne!(a, b);

    let pinned = get(&harness.app, &format!("/api/v1/probe?snapshot={a}")).await;
    assert_eq!(pinned.status, 200, "{}", pinned.text());
    assert_eq!(pinned.json()["snapshot"]["id"], a.as_str());
    // The whole response is of A: its data too.
    let nodes = pinned.json()["data"]["nodes"].to_string();
    assert!(!nodes.contains("component:default/added"));

    assert_eq!(harness.served_id().await, b.as_str());
    let current = get(&harness.app, &format!("/api/v1/probe?snapshot={b}")).await;
    assert_eq!(current.json()["snapshot"]["id"], b.as_str());
}

#[tokio::test]
async fn unknown_snapshot_id() {
    let (harness, _) = Harness::serving(fixture_entities("diamond")).await;
    let never = "ab".repeat(32);
    let answer = get(&harness.app, &format!("/api/v1/probe?snapshot={never}")).await;
    let document = answer.assert_problem(404);
    assert_eq!(document["type"], "urn:target:problem:snapshot-not-held");

    // What is not an id at all is an invalid parameter, named.
    for wrong in ["latest", "abc", ""] {
        let answer = get(&harness.app, &format!("/api/v1/probe?snapshot={wrong}")).await;
        assert_eq!(answer.assert_problem(400)["parameter"], "snapshot");
    }
    let twice = format!("/api/v1/probe?snapshot={never}&snapshot={never}");
    assert_eq!(
        get(&harness.app, &twice).await.assert_problem(400)["parameter"],
        "snapshot"
    );
}

/// A snapshot stored in the data directory but two refreshes old is not held: the service
/// answers from memory, and holds the current snapshot and the one before it.
#[tokio::test]
async fn a_snapshot_two_refreshes_old_is_no_longer_held() {
    let chain = fixture_entities("linear-chain");
    let (harness, a) = Harness::serving(chain.clone()).await;
    harness
        .catalog
        .reconfigure(MockConfig::serving(one_more(chain.clone(), "b1")).page_size(500));
    let b = harness.promoted().await.id;
    harness
        .catalog
        .reconfigure(MockConfig::serving(one_more(chain, "c1")).page_size(500));
    let c = harness.promoted().await.id;

    get(&harness.app, &format!("/api/v1/probe?snapshot={a}"))
        .await
        .assert_problem(404);
    assert_eq!(
        get(&harness.app, &format!("/api/v1/probe?snapshot={b}"))
            .await
            .status,
        200
    );
    assert_eq!(harness.served_id().await, c.as_str());
    // It is still stored: not held is about memory.
    assert_eq!(harness.store().list().expect("a listing").len(), 3);
}

// ---------------------------------------------------------------------------------------
// Requirement: Refresh keeps the previous snapshot on failure
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn catalog_fails_during_refresh() {
    let (harness, a) = Harness::serving(fixture_entities("star")).await;
    let before = harness.state.current().expect("a snapshot");
    harness.catalog.reconfigure(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Always, Reply::status(500).body(MARKER)),
    );
    let (log, _guard) = LogBuffer::capture();
    let error = harness.kept().await;
    assert!(matches!(error, RefreshError::Catalog(_)), "{error:?}");

    assert_eq!(harness.served_id().await, a.as_str());
    let ready = get(&harness.app, "/readyz").await;
    assert_eq!(ready.status, 200);
    // Unchanged: the very same snapshot and analysis, and nothing new in the store.
    let after = harness.state.current().expect("a snapshot");
    assert!(Arc::ptr_eq(&before.analysis, &after.analysis));
    assert_eq!(before.last_seen, after.last_seen);
    assert_eq!(harness.store().list().expect("a listing").len(), 1);

    let records = refresh_records(&log);
    assert_eq!(records.len(), 1, "{}", log.text());
    let record = &records[0];
    assert_eq!(record["outcome"], "failed");
    assert_eq!(
        record["message"],
        "refresh failed: the previous snapshot was kept"
    );
    assert_eq!(record["snapshot"], a.as_str());
    assert_eq!(record["level"], "WARN");
    assert!(record["duration_ms"].is_u64());
    assert!(record["reason"].as_str().expect("a reason").contains("500"));
}

/// Spec "Structured logs without secrets", scenario "Catalog error body not logged".
#[tokio::test]
async fn catalog_error_body_not_logged() {
    let (harness, _) = Harness::serving(fixture_entities("star")).await;
    harness.catalog.reconfigure(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Always, Reply::status(500).body(MARKER)),
    );
    let (log, _guard) = LogBuffer::capture();
    harness.kept().await;
    let text = log.text();
    assert!(
        text.contains("500") && text.contains("refresh failed"),
        "{text}"
    );
    assert!(!text.contains(MARKER), "{text}");
    assert!(!text.contains(CATALOG_TOKEN));
}

#[tokio::test]
async fn unchanged_catalog() {
    let (harness, a) = Harness::serving(fixture_entities("star")).await;
    let before = harness.state.current().expect("a snapshot");
    let (log, _guard) = LogBuffer::capture();
    let served = harness.promoted().await;

    assert_eq!(served.id, a);
    assert!(!served.changed);
    assert_eq!(harness.served_id().await, a.as_str());
    let after = harness.state.current().expect("a snapshot");
    // `lastSeenAt` is not earlier than before: it moved to the time of this refresh.
    assert!(after.last_seen > before.last_seen);
    let listed = harness.store().list().expect("a listing");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].last_seen, after.last_seen);
    // No recomputation: the analysis is the one computed for the first refresh.
    assert!(!served.analysed);
    assert!(Arc::ptr_eq(&before.analysis, &after.analysis));
    assert!(Arc::ptr_eq(&before.snapshot, &after.snapshot));

    let records = refresh_records(&log);
    assert_eq!(records[0]["outcome"], "unchanged");
    assert_eq!(records[0]["analysed"], false);
}

#[tokio::test]
async fn changed_catalog() {
    let chain = fixture_entities("linear-chain");
    let (harness, a) = Harness::serving(chain.clone()).await;
    harness
        .catalog
        .reconfigure(MockConfig::serving(one_more(chain, "added")).page_size(500));
    let (log, _guard) = LogBuffer::capture();
    let served = harness.promoted().await;
    assert!(served.changed && served.analysed);
    assert_ne!(served.id, a);

    let answer = get(&harness.app, "/api/v1/probe").await.json();
    assert_eq!(answer["snapshot"]["id"], served.id.as_str());
    assert!(
        answer["data"]["nodes"]
            .to_string()
            .contains("component:default/added")
    );
    // No response mixes two snapshots: the pinned one is whole too.
    let pinned = get(&harness.app, &format!("/api/v1/probe?snapshot={a}"))
        .await
        .json();
    assert_eq!(pinned["snapshot"]["id"], a.as_str());
    assert!(
        !pinned["data"]["nodes"]
            .to_string()
            .contains("component:default/added")
    );
    // The analysis served is the one of the snapshot served.
    let current = harness.state.current().expect("a snapshot");
    assert!(
        current
            .analysis
            .node_by_id("component:default/added")
            .is_some()
    );
    let previous = harness.state.held(&a).expect("the previous snapshot");
    assert!(
        previous
            .analysis
            .node_by_id("component:default/added")
            .is_none()
    );

    let record = &refresh_records(&log)[0];
    assert_eq!(record["outcome"], "promoted");
    assert_eq!(record["snapshot"], served.id.as_str());
    assert_eq!(record["entities"], served.entities);
    assert!(record["duration_ms"].is_u64());
    // The store says which snapshot is served, so that retention keeps it.
    assert_eq!(
        harness.store().serving().expect("a record"),
        Some(served.id)
    );
}

#[tokio::test]
async fn refresh_still_running_at_the_next_interval() {
    let (harness, _) = Harness::serving(fixture_entities("star")).await;
    let after_first = harness.catalog.requests().len();
    let per_refresh = after_first;
    let (ticks, pulled) = mpsc::unbounded_channel();
    let running = tokio::spawn(refresh::run(Arc::clone(&harness.refresher), Pulled(pulled)));

    // The catalog takes its time, and two intervals elapse meanwhile.
    harness.catalog.hold();
    ticks.send(()).expect("the loop listens");
    ticks.send(()).expect("the loop listens");
    wait_until(|| harness.catalog.requests().len() > after_first).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    // One request, waiting: no second refresh started beside the first.
    assert_eq!(harness.catalog.requests().len(), after_first + 1);
    // A refresh asked for directly does not start either.
    assert!(matches!(
        harness.refresher.refresh_once().await,
        Refreshed::Skipped
    ));
    assert_eq!(harness.catalog.requests().len(), after_first + 1);

    // Once the first has ended, the second runs, whole.
    harness.catalog.release();
    wait_until(|| harness.catalog.requests().len() == after_first + 2 * per_refresh).await;
    running.abort();
}

async fn wait_until(done: impl Fn() -> bool) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !done() {
        assert!(tokio::time::Instant::now() < deadline, "not in time");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// Requests are answered while a refresh waits for the catalog and while it ends: the
/// refresh is never on the path of a request.
#[tokio::test]
async fn a_refresh_never_blocks_requests() {
    let chain = fixture_entities("linear-chain");
    let (harness, a) = Harness::serving(chain.clone()).await;
    harness
        .catalog
        .reconfigure(MockConfig::serving(one_more(chain, "added")).page_size(500));
    harness.catalog.hold();
    let before = harness.catalog.requests().len();
    let refresher = Arc::clone(&harness.refresher);
    let refresh = tokio::spawn(async move { refresher.refresh_once().await });
    wait_until(|| harness.catalog.requests().len() > before).await;

    // The refresh is in flight: every request is answered, from the previous snapshot.
    for _ in 0..20 {
        let answered = tokio::time::timeout(Duration::from_secs(5), harness.served_id()).await;
        assert_eq!(
            answered.expect("answered while the refresh runs"),
            a.as_str()
        );
        assert_eq!(get(&harness.app, "/readyz").await.status, 200);
    }
    assert!(!refresh.is_finished());

    harness.catalog.release();
    let Refreshed::Served(served) = refresh.await.expect("the refresh ends") else {
        panic!("the refresh did not serve the catalog");
    };
    assert_eq!(harness.served_id().await, served.id.as_str());
}

#[tokio::test]
async fn the_first_refresh_makes_the_service_ready() {
    let harness = Harness::new(fixture_entities("star"), DEFAULT_COLLAPSE_PERCENT);
    assert_eq!(get(&harness.app, "/readyz").await.status, 503);
    get(&harness.app, "/api/v1/probe").await.assert_problem(503);
    let served = harness.promoted().await;
    assert!(served.changed && served.analysed);
    assert_eq!(get(&harness.app, "/readyz").await.status, 200);
    assert_eq!(harness.served_id().await, served.id.as_str());
}

/// A refresh that fails before any snapshot is served leaves the service not ready, and
/// says so.
#[tokio::test]
async fn a_failed_first_refresh_leaves_the_service_not_ready() {
    let harness = Harness::new(Vec::new(), DEFAULT_COLLAPSE_PERCENT);
    let (log, _guard) = LogBuffer::capture();
    harness.kept().await;
    assert_eq!(get(&harness.app, "/readyz").await.status, 503);
    let record = &refresh_records(&log)[0];
    assert_eq!(
        record["message"],
        "refresh failed: no snapshot is served yet"
    );
    assert!(record.get("snapshot").is_none());
}

// ---------------------------------------------------------------------------------------
// Requirement: Refresh collapse guard
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn catalog_collapses_below_the_threshold() {
    let large = generated(1000);
    let (harness, a) = Harness::serving(large.clone()).await;
    let previous = entity_count(
        &harness
            .state
            .current()
            .expect("a snapshot")
            .snapshot
            .content,
    );
    assert_eq!(previous, 1000);
    harness
        .catalog
        .reconfigure(MockConfig::serving(large[..400].to_vec()).page_size(500));
    let (log, _guard) = LogBuffer::capture();
    let error = harness.kept().await;
    assert!(
        matches!(
            error,
            RefreshError::Collapse {
                previous_entities: 1000,
                entities: 400,
                threshold_percent: 50
            }
        ),
        "{error:?}"
    );

    assert_eq!(harness.served_id().await, a.as_str());
    // No snapshot is promoted: nothing new is stored, and the latest is the one served.
    assert_eq!(harness.store().list().expect("a listing").len(), 1);
    assert_eq!(
        harness.store().latest().expect("a pointer"),
        Some(a.clone())
    );

    let record = &refresh_records(&log)[0];
    assert_eq!(record["outcome"], "refused");
    assert_eq!(record["previous_entities"], 1000);
    assert_eq!(record["entities"], 400);
    assert_eq!(record["threshold_percent"], 50);
    assert_eq!(record["snapshot"], a.as_str());
    assert_eq!(
        record["message"],
        "refresh failed: the previous snapshot was kept"
    );
}

#[tokio::test]
async fn zero_entities() {
    let (harness, a) = Harness::serving(fixture_entities("star")).await;
    // `200` responses, zero items: the wrong-permission trap.
    harness.catalog.reconfigure(MockConfig::serving(Vec::new()));
    let (log, _guard) = LogBuffer::capture();
    let error = harness.kept().await;
    assert!(matches!(error, RefreshError::Catalog(_)), "{error:?}");

    assert_eq!(harness.served_id().await, a.as_str());
    assert_eq!(harness.store().list().expect("a listing").len(), 1);
    let record = &refresh_records(&log)[0];
    assert_eq!(record["outcome"], "failed");
    assert!(
        record["reason"]
            .as_str()
            .expect("a reason")
            .contains("zero entities")
    );
}

#[tokio::test]
async fn shrink_above_the_threshold_accepted() {
    let large = generated(1000);
    let (harness, a) = Harness::serving(large.clone()).await;
    harness
        .catalog
        .reconfigure(MockConfig::serving(large[..600].to_vec()).page_size(500));
    let served = harness.promoted().await;
    assert!(served.changed);
    assert_eq!(served.entities, 600);
    assert_ne!(served.id, a);
    assert_eq!(harness.served_id().await, served.id.as_str());

    // Exactly the share is not below it.
    harness
        .catalog
        .reconfigure(MockConfig::serving(large[..300].to_vec()).page_size(500));
    assert_eq!(harness.promoted().await.entities, 300);
    // One entity fewer than the share is.
    harness
        .catalog
        .reconfigure(MockConfig::serving(large[..149].to_vec()).page_size(500));
    assert!(matches!(
        harness.kept().await,
        RefreshError::Collapse { .. }
    ));
}

#[tokio::test]
async fn the_collapse_threshold_is_configurable() {
    let large = generated(1000);
    // A stricter guard refuses what the default accepts.
    let strict = Harness::new(large.clone(), 80);
    strict.promoted().await;
    strict
        .catalog
        .reconfigure(MockConfig::serving(large[..600].to_vec()).page_size(500));
    assert!(matches!(
        strict.kept().await,
        RefreshError::Collapse {
            threshold_percent: 80,
            ..
        }
    ));
    // A guard of 0 is off: any shrink is accepted, and zero entities still fails.
    let off = Harness::new(large.clone(), 0);
    off.promoted().await;
    off.catalog
        .reconfigure(MockConfig::serving(large[..210].to_vec()).page_size(500));
    assert_eq!(off.promoted().await.entities, 210);
    off.catalog.reconfigure(MockConfig::serving(Vec::new()));
    assert!(matches!(off.kept().await, RefreshError::Catalog(_)));
}

// ---------------------------------------------------------------------------------------
// The binary
// ---------------------------------------------------------------------------------------

fn id_served(record: &Value) -> String {
    record["snapshot"]
        .as_str()
        .expect("a snapshot id")
        .to_owned()
}

/// Spec "Single read-only container", scenario "Empty volume, then restart", without the
/// container: the same service on an empty data directory, then restarted on it with the
/// catalog unreachable.
#[test]
fn empty_volume_then_restart() {
    let dir = TempDir::new();
    let catalog =
        MockCatalog::start(MockConfig::serving(fixture_entities("star")).token(CATALOG_TOKEN));
    let arguments = ["--refresh-interval-ms", "20", "--retry-backoff-ms", "1"];
    let environment = [("TARGET_CATALOG_TOKEN", CATALOG_TOKEN)];

    let mut service = Service::start(
        &dir.data_dir(),
        &[&["--catalog-url", &catalog.url()][..], &arguments[..]].concat(),
        &environment,
    );
    let promoted = service.wait_for_record("the first refresh", |record| {
        record["outcome"] == "promoted"
    });
    let id = id_served(&promoted);
    service.wait_for_readiness(200);
    // While it serves, the store says which snapshot: retention never deletes it.
    assert_eq!(
        dir.store()
            .serving()
            .expect("a record")
            .map(|id| id.to_string()),
        Some(id.clone())
    );
    // The next refreshes find the catalog unchanged.
    let unchanged = service.wait_for_record("a second refresh", |record| {
        record["outcome"] == "unchanged"
    });
    assert_eq!(id_served(&unchanged), id);
    service.signal("TERM");
    let (status, log) = service.wait();
    assert!(status.success(), "{log}");
    assert_eq!(
        dir.store().serving().expect("no record"),
        None,
        "the mark is cleared at stop"
    );
    // Not ready until the first ingest succeeded.
    let records = records_of(&log);
    let listening = records
        .iter()
        .position(|record| record["message"] == "listening")
        .expect("listening");
    let first = records
        .iter()
        .position(|record| record["outcome"] == "promoted")
        .expect("promoted");
    assert!(listening < first);
    assert!(
        records
            .iter()
            .any(|record| record["message"] == "the data directory holds no snapshot: not ready")
    );

    // Restart on the same data directory, the catalog gone.
    let gone = catalog.url();
    drop(catalog);
    let mut service = Service::start(
        &dir.data_dir(),
        &[&["--catalog-url", &gone][..], &arguments[..]].concat(),
        &environment,
    );
    let stored = service.wait_for_record("the stored snapshot", |record| {
        record["message"] == "serving the latest stored snapshot"
    });
    assert_eq!(id_served(&stored), id);
    service.wait_for_readiness(200);
    let failed =
        service.wait_for_record("a failed refresh", |record| record["outcome"] == "failed");
    assert_eq!(
        failed["message"],
        "refresh failed: the previous snapshot was kept"
    );
    assert_eq!(id_served(&failed), id);
    assert_eq!(service.get("/readyz", &[]).status, 200);
    assert_eq!(
        dir.store()
            .serving()
            .expect("a record")
            .map(|id| id.to_string()),
        Some(id)
    );
}

/// Spec "Structured logs without secrets", scenario "Tokens never logged", whole: a
/// refresh, an authenticated request, a request refused for a wrong token and a catalog
/// `401` whose body quotes the `Authorization` header it was sent, at the most verbose
/// level.
#[test]
fn tokens_never_logged() {
    let dir = TempDir::new();
    let star = fixture_entities("star");
    let catalog = MockCatalog::start(MockConfig::serving(star.clone()).token(CATALOG_TOKEN));
    let mut service = Service::start(
        &dir.data_dir(),
        &[
            "--catalog-url",
            &catalog.url(),
            "--refresh-interval-ms",
            "20",
            "--retry-backoff-ms",
            "1",
            "--log-level",
            "trace",
        ],
        &[
            ("TARGET_CATALOG_TOKEN", CATALOG_TOKEN),
            ("TARGET_API_TOKEN", API_TOKEN),
        ],
    );
    service.wait_for_record("a refresh", |record| record["outcome"] == "promoted");
    // The catalog saw the token: the refresh was authenticated.
    assert!(catalog.requests().iter().all(|request| {
        request.headers.get("authorization") == Some(&format!("Bearer {CATALOG_TOKEN}"))
    }));

    let bearer = |token: &str| format!("Bearer {token}");
    let authenticated = service.get("/api/v1/targets", &[("Authorization", &bearer(API_TOKEN))]);
    assert_ne!(authenticated.status, 401);
    let refused = service.get(
        "/api/v1/targets",
        &[("Authorization", &bearer(WRONG_TOKEN))],
    );
    assert_eq!(refused.status, 401);

    catalog.reconfigure(
        MockConfig::serving(star).fault(When::Always, Reply::EchoAuthorization { status: 401 }),
    );
    let failed = service.wait_for_record("a catalog 401", |record| record["outcome"] == "failed");
    assert!(failed["reason"].as_str().expect("a reason").contains("401"));

    service.signal("TERM");
    let (status, log) = service.wait();
    assert!(status.success());
    records_of(&log);
    for answer in [&authenticated, &refused] {
        for secret in [API_TOKEN, CATALOG_TOKEN, WRONG_TOKEN] {
            assert!(!answer.raw.contains(secret));
        }
    }
    for secret in [
        API_TOKEN,
        CATALOG_TOKEN,
        WRONG_TOKEN,
        "Bearer",
        "uthorization",
        "Illegal token",
    ] {
        assert!(!log.contains(secret), "`{secret}` in the log:\n{log}");
    }
}

/// The interval is configured, and a refresh runs at each one.
#[test]
fn the_refresh_interval_is_configurable() {
    let dir = TempDir::new();
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("diamond")));
    let mut service = Service::start(
        &dir.data_dir(),
        &[
            "--catalog-url",
            &catalog.url(),
            "--refresh-interval-ms",
            "10",
        ],
        &[("TARGET_CATALOG_TOKEN", CATALOG_TOKEN)],
    );
    let configured = service.wait_for_record("the configuration", |record| {
        record.get("interval_ms").is_some()
    });
    assert_eq!(configured["interval_ms"], 10);
    assert_eq!(configured["collapse_threshold_percent"], 50);
    assert_eq!(configured["retention"], 30);
    service.wait_for_record("refreshes", |record| record["outcome"] == "unchanged");
    let deadline = std::time::Instant::now() + PATIENCE;
    let count = || {
        records_of(
            service
                .log()
                .rsplit_once('\n')
                .map_or("", |(complete, _)| complete),
        )
        .iter()
        .filter(|record| record.get("outcome").is_some())
        .count()
    };
    while count() < 5 {
        assert!(
            std::time::Instant::now() < deadline,
            "fewer than 5 refreshes"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A record left by a service that did not stop cleanly names a snapshot nobody serves: it
/// is replaced by what is served, or removed when nothing is.
#[test]
fn a_stale_serving_mark_is_cleared_at_start() {
    // Nothing to serve: the mark is removed.
    let empty = TempDir::new();
    let stale: SnapshotId = "ab".repeat(32).parse().expect("an id");
    empty.store().set_serving(Some(&stale)).expect("a mark");
    let mut service = Service::start(&empty.data_dir(), &[], &[]);
    service.wait_for_record("the load", |record| {
        record["message"] == "the data directory holds no snapshot: not ready"
    });
    assert_eq!(empty.store().serving().expect("no record"), None);
    drop(service);

    // Something to serve: the mark names it.
    let dir = TempDir::new();
    let id = dir.ingest_fixture("star", 1);
    dir.store().set_serving(Some(&stale)).expect("a mark");
    let service = Service::start(&dir.data_dir(), &[], &[]);
    service.wait_for_readiness(200);
    assert_eq!(dir.store().serving().expect("a record"), Some(id));
    service.signal("INT");
    let (status, _) = service.wait();
    assert!(status.success());
    assert_eq!(dir.store().serving().expect("no record"), None);
}

/// A catalog without a token, or with a URL that cannot be used, is refused at start: the
/// service would never become ready.
#[test]
fn a_catalog_without_a_token_or_with_an_unusable_url_is_refused_at_start() {
    let dir = TempDir::new();
    let missing = serve_command(
        &dir.data_dir(),
        &["--catalog-url", "http://127.0.0.1:9"],
        &[],
    )
    .output()
    .expect("the binary runs");
    assert_eq!(missing.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(stderr.contains("TARGET_CATALOG_TOKEN"), "{stderr}");
    assert_eq!(stderr.lines().count(), 1, "{stderr}");

    let unusable = serve_command(
        &dir.data_dir(),
        &["--catalog-url", "ftp://user:pass@catalog"],
        &[("TARGET_CATALOG_TOKEN", CATALOG_TOKEN)],
    )
    .output()
    .expect("the binary runs");
    assert_eq!(unusable.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&unusable.stderr);
    assert!(
        stderr.contains("the catalog URL cannot be used"),
        "{stderr}"
    );
    assert!(!stderr.contains("pass") && !stderr.contains(CATALOG_TOKEN));
}
