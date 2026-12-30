//! The catalog client against the mock catalog: the scenarios of spec `catalog-ingestion`,
//! at the level of the client. A scenario that also asserts a snapshot, its id, a finding,
//! an exit status or the data directory is checked here up to what the client hands over;
//! the rest belongs to `target ingest`.

mod common;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use target_cli::catalog::{
    BY_QUERY_PATH, CatalogClient, CatalogError, CatalogFetch, CatalogToken, FETCHED_KINDS,
    FetchOptions, IDENTITY_FIELDS, MAX_RETRY_AFTER, Sleeper, TransportFailure, UndecodableEntity,
};
use target_core::normalize::entity_ref;

use common::{Drift, MockCatalog, MockConfig, Recorded, Reply, When, fixture_entities};

const TOKEN: &str = "s3cr3t-recognizable-token-value";
const MARKER: &str = "STACK-TRACE-MARKER-at-catalog-backend";

/// Records the waits the client asks for and spends none of them.
#[derive(Debug, Clone, Default)]
struct RecordingSleeper {
    waits: Arc<Mutex<Vec<(Duration, Instant)>>>,
}

impl RecordingSleeper {
    fn waits(&self) -> Vec<Duration> {
        self.timed().into_iter().map(|(wait, _)| wait).collect()
    }

    fn timed(&self) -> Vec<(Duration, Instant)> {
        self.waits.lock().expect("the lock").clone()
    }
}

impl Sleeper for RecordingSleeper {
    async fn sleep(&self, duration: Duration) {
        self.waits
            .lock()
            .expect("the lock")
            .push((duration, Instant::now()));
    }
}

fn client_at(url: &str) -> (CatalogClient<RecordingSleeper>, RecordingSleeper) {
    let sleeper = RecordingSleeper::default();
    let token = CatalogToken::from_value(Some(TOKEN.into())).expect("a valid token");
    let client = CatalogClient::with(url, token, FetchOptions::default(), sleeper.clone())
        .expect("a client");
    (client, sleeper)
}

fn client(catalog: &MockCatalog) -> (CatalogClient<RecordingSleeper>, RecordingSleeper) {
    client_at(&catalog.url())
}

async fn fetch(catalog: &MockCatalog) -> CatalogFetch {
    client(catalog).0.fetch().await.expect("the fetch succeeds")
}

async fn fetch_error(catalog: &MockCatalog) -> CatalogError {
    match client(catalog).0.fetch().await {
        Ok(_) => panic!("the fetch must fail"),
        Err(error) => error,
    }
}

/// The entities of a list that pass 1 asks for, in order.
fn fetched_kinds_of(entities: &[Value]) -> Vec<Value> {
    entities
        .iter()
        .filter(|entity| {
            entity["kind"]
                .as_str()
                .is_some_and(|kind| FETCHED_KINDS.contains(&kind.to_lowercase().as_str()))
        })
        .cloned()
        .collect()
}

fn refs_of(entities: &[Value]) -> BTreeSet<String> {
    entities.iter().filter_map(entity_ref).collect()
}

/// The entity without the etag the mock adds.
fn without_etag(mut entity: Value) -> Value {
    if let Some(metadata) = entity.get_mut("metadata").and_then(Value::as_object_mut) {
        metadata.remove("etag");
    }
    entity
}

fn entities_of(fetch: &CatalogFetch) -> Vec<Value> {
    fetch.entities.iter().cloned().map(without_etag).collect()
}

/// Every text an error can reach an output through.
fn texts(error: &CatalogError) -> String {
    format!("{error}\n{error:?}\n{error:#?}")
}

/// Asserts what every request of a fetch has in common, and that each request with a cursor
/// carries the cursor a listing could have returned.
fn assert_well_formed(requests: &[Recorded]) {
    for request in requests {
        assert_eq!(request.method, "GET");
        assert_eq!(request.path, BY_QUERY_PATH);
        assert_eq!(request.param("limit"), Some("500"));
        assert_eq!(request.param("orderField"), None);
        assert_eq!(
            request.headers.get("authorization").map(String::as_str),
            Some(format!("Bearer {TOKEN}").as_str())
        );
    }
}

// Requirement: Cursor pagination to exhaustion

#[tokio::test]
async fn catalog_served_in_small_pages() {
    let entities = fixture_entities("linear-chain");
    let catalog = MockCatalog::start(MockConfig::serving(entities.clone()).token(TOKEN));
    let fetched = fetch(&catalog).await;

    // Every entity of the fixture of an ingested kind is read.
    assert_eq!(entities_of(&fetched), fetched_kinds_of(&entities));
    assert_eq!(fetched.existing_refs, refs_of(&entities));
    assert!(!fetched.drift);

    let requests = catalog.requests();
    assert_well_formed(&requests);
    let pass_1_pages = fetched_kinds_of(&entities).len().div_ceil(2);
    let pass_2_pages = entities.len().div_ceil(2);
    assert!(
        pass_1_pages > 2 && pass_2_pages > 2,
        "the fixture spans several pages"
    );
    assert_eq!(requests.len(), pass_1_pages + pass_2_pages);
    assert_eq!(fetched.report.requests, requests.len() as u64);
    assert_eq!(fetched.report.fetch_attempts, 1);

    let (pass_1, pass_2) = requests.split_at(pass_1_pages);
    // Pass 1: full entities of the fetched kinds; the filter on the first page only.
    let mut filters = pass_1[0].params("filter");
    filters.sort_unstable();
    let mut expected: Vec<String> = FETCHED_KINDS
        .iter()
        .map(|kind| format!("kind={kind}"))
        .collect();
    expected.sort_unstable();
    assert_eq!(filters, expected);
    // Pass 2: the identity fields of every kind, repeated on every page.
    assert!(pass_2[0].params("filter").is_empty());
    for pass in [pass_1, pass_2] {
        assert_eq!(pass[0].param("cursor"), None);
        for (index, request) in pass.iter().enumerate().skip(1) {
            // The mock's cursor names the offset of the next page: each request carries the
            // cursor of the page before it.
            let cursor = request
                .param("cursor")
                .expect("a cursor after the first page");
            assert!(cursor.starts_with(&format!("o={}&", index * 2)), "{cursor}");
            assert!(request.params("filter").is_empty());
        }
    }
    for request in pass_1 {
        assert_eq!(request.param("fields"), None);
    }
    for request in pass_2 {
        assert_eq!(request.param("fields"), Some(IDENTITY_FIELDS));
    }
}

#[tokio::test]
async fn announced_total_is_wrong() {
    let entities = fixture_entities("star");
    let catalog = MockCatalog::start(MockConfig::serving(entities.clone()).total_items(1));
    let fetched = fetch(&catalog).await;
    assert_eq!(entities_of(&fetched), fetched_kinds_of(&entities));
    assert_eq!(fetched.existing_refs, refs_of(&entities));
}

// Requirement: Entity deduplication by ref

#[tokio::test]
async fn entity_repeated_across_pages() {
    let entities = fixture_entities("diamond");
    let mut repeated = entities.clone();
    // The first entity again, four places later: on another page.
    repeated.insert(4, entities[0].clone());
    let plain = fetch(&MockCatalog::start(MockConfig::serving(entities))).await;
    let catalog = MockCatalog::start(MockConfig::serving(repeated));
    let fetched = fetch(&catalog).await;

    // The mock numbers etags by position, so they are left out of the comparison.
    assert_eq!(entities_of(&fetched), entities_of(&plain));
    assert_eq!(fetched.existing_refs, plain.existing_refs);
    assert_eq!(fetched.kind_counts, plain.kind_counts);
    assert_eq!(fetched.report.duplicates_dropped, 1);
    assert_eq!(plain.report.duplicates_dropped, 0);
    assert!(!fetched.drift);
}

// Requirement: Two-pass fetch

#[tokio::test]
async fn relation_to_an_entity_of_an_ignored_kind() {
    let entities = fixture_entities("relation-edge-cases");
    let catalog = MockCatalog::start(MockConfig::serving(entities.clone()));
    let fetched = fetch(&catalog).await;

    // The Location exists: pass 2 saw it, though pass 1 did not read it.
    assert!(
        fetched
            .existing_refs
            .contains("location:default/legacy-host")
    );
    assert!(
        fetched
            .entities
            .iter()
            .all(|entity| entity["kind"] != "Location")
    );
    // The absent target is in neither pass.
    assert!(
        !fetched
            .existing_refs
            .contains("resource:default/missing-db")
    );
    assert_eq!(fetched.existing_refs, refs_of(&entities));
    assert_eq!(entities_of(&fetched), fetched_kinds_of(&entities));
}

// Requirement: Drift detection between passes

#[tokio::test]
async fn catalog_changes_once_between_the_passes() {
    let entities = fixture_entities("star");
    let catalog =
        MockCatalog::start(MockConfig::serving(entities.clone()).drift(Drift::FirstAttempt));
    let fetched = fetch(&catalog).await;
    assert_eq!(fetched.report.fetch_attempts, 2);
    assert!(!fetched.drift);
    assert_eq!(entities_of(&fetched), fetched_kinds_of(&entities));
    // The entities are those of the second attempt: the changed entity carries its new etag.
    assert_eq!(fetched.entities[0]["metadata"]["etag"], "etag-0-1");
}

#[tokio::test]
async fn catalog_keeps_changing() {
    let entities = fixture_entities("star");
    let catalog =
        MockCatalog::start(MockConfig::serving(entities.clone()).drift(Drift::EveryAttempt));
    let fetched = fetch(&catalog).await;
    assert_eq!(
        fetched.report.fetch_attempts,
        FetchOptions::default().max_fetch_attempts
    );
    assert!(fetched.drift);
    // A fetch is still handed over, complete.
    assert_eq!(entities_of(&fetched), fetched_kinds_of(&entities));
    assert_eq!(fetched.existing_refs, refs_of(&entities));
    let listings = catalog
        .requests()
        .iter()
        .filter(|request| request.param("cursor").is_none())
        .count();
    assert_eq!(
        listings,
        2 * FetchOptions::default().max_fetch_attempts as usize
    );
}

#[tokio::test]
async fn change_to_a_kind_that_is_not_fetched_is_not_drift() {
    let mut entities = vec![json!({"kind": "Location", "metadata": {"name": "elsewhere"}})];
    entities.extend(fixture_entities("star"));
    // The mock changes the first entity it holds between the passes of every attempt.
    let catalog = MockCatalog::start(MockConfig::serving(entities).drift(Drift::EveryAttempt));
    let fetched = fetch(&catalog).await;
    assert_eq!(fetched.report.fetch_attempts, 1);
    assert!(!fetched.drift);
}

// Requirement: Zero-entity ingestion failure

#[tokio::test]
async fn token_with_the_wrong_permission() {
    let catalog = MockCatalog::start(MockConfig::serving(Vec::new()));
    let error = fetch_error(&catalog).await;
    assert_eq!(error, CatalogError::ZeroEntities);
    let message = error.to_string();
    assert!(message.contains("zero entities"), "{message}");
    assert!(message.contains("token"), "{message}");
    assert!(message.contains("catalog.entity.read"), "{message}");
}

#[tokio::test]
async fn only_entities_of_kinds_that_are_not_ingested_is_zero_entities() {
    let catalog = MockCatalog::start(MockConfig::serving(vec![
        json!({"kind": "Location", "metadata": {"name": "elsewhere"}}),
        json!({"kind": "User", "metadata": {"name": "nobody"}}),
    ]));
    assert_eq!(fetch_error(&catalog).await, CatalogError::ZeroEntities);
}

// Requirement: Authentication failure stops ingestion

#[tokio::test]
async fn rejected_token() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star")).fault(When::Always, Reply::status(401)),
    );
    let (client, sleeper) = client(&catalog);
    let error = client.fetch().await.expect_err("the fetch must fail");
    assert_eq!(
        error,
        CatalogError::Authentication {
            path: BY_QUERY_PATH,
            status: 401,
            attempt: 1
        }
    );
    assert!(error.to_string().contains("401"));
    assert_eq!(catalog.requests().len(), 1);
    assert!(sleeper.waits().is_empty());
}

#[tokio::test]
async fn wrong_token_is_rejected_by_a_catalog_that_checks_it() {
    let catalog =
        MockCatalog::start(MockConfig::serving(fixture_entities("star")).token("another-token"));
    assert!(matches!(
        fetch_error(&catalog).await,
        CatalogError::Authentication { status: 401, .. }
    ));
    assert_eq!(catalog.requests().len(), 1);
}

#[tokio::test]
async fn forbidden_in_the_middle_of_paging() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("bridge")).fault(When::Request(1), Reply::status(403)),
    );
    let (client, sleeper) = client(&catalog);
    let error = client.fetch().await.expect_err("the fetch must fail");
    assert_eq!(
        error,
        CatalogError::Authentication {
            path: BY_QUERY_PATH,
            status: 403,
            attempt: 1
        }
    );
    assert!(error.to_string().contains("403"));
    // The first page, the refused second page, and nothing after it.
    let requests = catalog.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].param("cursor").is_some());
    assert!(sleeper.waits().is_empty());
}

// Requirement: Rate-limit retry honouring Retry-After

#[tokio::test]
async fn one_rate_limited_page() {
    let entities = fixture_entities("shared-database");
    let plain = fetch(&MockCatalog::start(MockConfig::serving(entities.clone()))).await;
    let catalog = MockCatalog::start(MockConfig::serving(entities).fault(
        When::Request(1),
        Reply::status(429).header("Retry-After", "1"),
    ));
    let (client, sleeper) = client(&catalog);
    let fetched = client.fetch().await.expect("the fetch succeeds");

    // The client waited the second it was asked to, between the refusal and the repeat.
    let waits = sleeper.timed();
    assert_eq!(waits.len(), 1);
    assert!(waits[0].0 >= Duration::from_secs(1));
    let requests = catalog.requests();
    assert!(requests[1].at <= waits[0].1 && waits[0].1 <= requests[2].at);
    // The same request is repeated.
    assert_eq!(requests[1].query, requests[2].query);
    assert_eq!(requests[1].path, requests[2].path);
    assert_eq!(requests.len() as u64, plain.report.requests + 1);
    assert_eq!(fetched.report.retries, 1);
    // What is handed over is what a fetch without rate limiting hands over.
    assert_eq!(fetched.entities, plain.entities);
    assert_eq!(fetched.existing_refs, plain.existing_refs);
    assert_eq!(fetched.kind_counts, plain.kind_counts);
    assert_eq!(fetched.drift, plain.drift);
}

#[tokio::test]
async fn rate_limit_retries_are_bounded() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Always, Reply::status(429).header("Retry-After", "7")),
    );
    let (client, sleeper) = client(&catalog);
    let error = client.fetch().await.expect_err("the fetch must fail");
    let retries = FetchOptions::default().max_rate_limit_retries;
    assert_eq!(
        error,
        CatalogError::RateLimited {
            path: BY_QUERY_PATH,
            attempt: retries + 1
        }
    );
    assert_eq!(catalog.requests().len(), retries as usize + 1);
    assert_eq!(
        sleeper.waits(),
        vec![Duration::from_secs(7); retries as usize]
    );
}

/// A `Retry-After` beyond the documented maximum is honoured up to that maximum.
#[tokio::test]
async fn retry_after_is_honoured_up_to_the_documented_maximum() {
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")).fault(
        When::Request(0),
        Reply::status(429).header("Retry-After", "86400"),
    ));
    let (client, sleeper) = client(&catalog);
    client.fetch().await.expect("the fetch succeeds");
    assert_eq!(sleeper.waits(), [MAX_RETRY_AFTER]);
    assert_eq!(FetchOptions::default().retry_after_cap, MAX_RETRY_AFTER);
    assert_eq!(MAX_RETRY_AFTER, Duration::from_secs(120));
}

#[tokio::test]
async fn rate_limit_without_retry_after_waits_the_backoff_delay() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star")).fault(When::Request(0), Reply::status(429)),
    );
    let (client, sleeper) = client(&catalog);
    client.fetch().await.expect("the fetch succeeds");
    assert_eq!(sleeper.waits(), [FetchOptions::default().backoff_base]);
}

// Requirement: Server-error retry with bounded backoff

#[tokio::test]
async fn transient_server_error() {
    let entities = fixture_entities("cycle");
    let plain = fetch(&MockCatalog::start(MockConfig::serving(entities.clone()))).await;
    let catalog = MockCatalog::start(
        MockConfig::serving(entities).fault(When::Request(2), Reply::status(503)),
    );
    let (client, sleeper) = client(&catalog);
    let fetched = client.fetch().await.expect("the fetch succeeds");

    let requests = catalog.requests();
    assert_eq!(requests[2].query, requests[3].query);
    assert_eq!(requests.len() as u64, plain.report.requests + 1);
    assert_eq!(sleeper.waits(), [FetchOptions::default().backoff_base]);
    assert_eq!(fetched.report.retries, 1);
    assert_eq!(fetched.entities, plain.entities);
    assert_eq!(fetched.existing_refs, plain.existing_refs);
    assert_eq!(fetched.kind_counts, plain.kind_counts);
}

#[tokio::test]
async fn persistent_server_error() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star")).fault(When::Always, Reply::status(500)),
    );
    let (client, sleeper) = client(&catalog);
    let error = client.fetch().await.expect_err("the fetch must fail");
    let retries = FetchOptions::default().max_error_retries;
    assert_eq!(
        error,
        CatalogError::Server {
            path: BY_QUERY_PATH,
            status: 500,
            attempt: retries + 1
        }
    );
    // The number of requests is bounded, and the delays increase.
    assert_eq!(catalog.requests().len(), retries as usize + 1);
    let waits = sleeper.waits();
    assert_eq!(waits.len(), retries as usize);
    assert!(waits.windows(2).all(|pair| pair[0] < pair[1]), "{waits:?}");
}

#[tokio::test]
async fn transport_failure_is_retried() {
    let entities = fixture_entities("cycle");
    let catalog = MockCatalog::start(
        MockConfig::serving(entities.clone()).fault(When::Request(1), Reply::Disconnect),
    );
    let (client, sleeper) = client(&catalog);
    let fetched = client.fetch().await.expect("the fetch succeeds");
    assert_eq!(entities_of(&fetched), fetched_kinds_of(&entities));
    assert_eq!(sleeper.waits(), [FetchOptions::default().backoff_base]);
    let requests = catalog.requests();
    assert_eq!(requests[1].query, requests[2].query);
}

#[tokio::test]
async fn persistent_transport_failure() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star")).fault(When::Always, Reply::Disconnect),
    );
    let (client, sleeper) = client(&catalog);
    let error = client.fetch().await.expect_err("the fetch must fail");
    let retries = FetchOptions::default().max_error_retries;
    assert_eq!(
        error,
        CatalogError::Transport {
            path: BY_QUERY_PATH,
            kind: TransportFailure::Interrupted,
            attempt: retries + 1
        }
    );
    assert_eq!(sleeper.waits().len(), retries as usize);
}

#[tokio::test]
async fn unreachable_catalog() {
    // Port 1 of loopback: nothing listens there, and the connection is refused.
    let (client, sleeper) = client_at("http://127.0.0.1:1");
    let error = client.fetch().await.expect_err("the fetch must fail");
    assert!(matches!(
        error,
        CatalogError::Transport {
            kind: TransportFailure::Connect,
            ..
        }
    ));
    assert_eq!(
        sleeper.waits().len(),
        FetchOptions::default().max_error_retries as usize
    );
}

#[tokio::test]
async fn other_statuses_are_not_retried() {
    for status in [400, 404] {
        let catalog = MockCatalog::start(
            MockConfig::serving(fixture_entities("star"))
                .fault(When::Always, Reply::status(status)),
        );
        assert_eq!(
            fetch_error(&catalog).await,
            CatalogError::UnexpectedStatus {
                path: BY_QUERY_PATH,
                status,
                attempt: 1
            }
        );
        assert_eq!(catalog.requests().len(), 1);
    }
}

#[tokio::test]
async fn success_that_is_not_a_page_is_a_failure() {
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")).fault(
        When::Always,
        Reply::status(200).body("<html>sign in</html>"),
    ));
    assert_eq!(
        fetch_error(&catalog).await,
        CatalogError::InvalidPage {
            path: BY_QUERY_PATH,
            attempt: 1
        }
    );
    assert_eq!(catalog.requests().len(), 1);
}

#[tokio::test]
async fn cursor_that_comes_back_ends_the_fetch() {
    let page = r#"{"items":[{"kind":"Component","metadata":{"name":"a"}}],"totalItems":1,"pageInfo":{"nextCursor":"again"}}"#;
    let catalog = MockCatalog::start(
        MockConfig::serving(Vec::new()).fault(When::Always, Reply::status(200).body(page)),
    );
    assert_eq!(
        fetch_error(&catalog).await,
        CatalogError::EndlessPaging {
            path: BY_QUERY_PATH,
            pages: 2
        }
    );
}

// Requirement: Per-entity decoding

#[tokio::test]
async fn one_malformed_entity_in_a_page() {
    let entities = fixture_entities("diamond");
    let malformed = json!({
        "apiVersion": "backstage.io/v1alpha1",
        "kind": "Component",
        "metadata": {"name": "malformed", "namespace": "default"},
        "spec": "not an object"
    });
    let mut served = entities.clone();
    served.insert(3, malformed.clone());
    let catalog = MockCatalog::start(MockConfig::serving(served));
    let fetched = fetch(&catalog).await;

    // Every entity of `diamond` is handed over, and the malformed one with them: recording
    // it as an undecodable-entity finding is normalization's part.
    let handed = entities_of(&fetched);
    for entity in fetched_kinds_of(&entities) {
        assert!(handed.contains(&entity));
    }
    assert_eq!(handed.len(), fetched_kinds_of(&entities).len() + 1);
    assert!(handed.contains(&malformed));
    assert!(fetched.undecodable.is_empty());
}

#[tokio::test]
async fn items_that_are_not_entities_do_not_fail_the_page() {
    let entities = fixture_entities("diamond");
    let deep = format!(
        r#"{{"kind":"Component","metadata":{{"name":"Deep","etag":"e"}},"spec":{}1{}}}"#,
        "[".repeat(400),
        "]".repeat(400)
    );
    let mut served = entities.clone();
    served.insert(1, json!(7));
    let catalog = MockCatalog::start(
        MockConfig::serving(served)
            .raw_item(&deep)
            .raw_item(&format!("{}{}", "[".repeat(400), "]".repeat(400))),
    );
    let fetched = fetch(&catalog).await;

    assert_eq!(
        fetched.report.entities_without_ref, 0,
        "the filter keeps `7` out of pass 1"
    );
    assert_eq!(entities_of(&fetched), fetched_kinds_of(&entities));
    assert_eq!(
        fetched.undecodable,
        [
            UndecodableEntity { entity_ref: None },
            UndecodableEntity {
                entity_ref: Some("component:default/deep".to_owned())
            },
        ]
    );
    // The entity that could not be decoded exists all the same, and is no drift.
    assert!(fetched.existing_refs.contains("component:default/deep"));
    assert!(!fetched.drift);
    assert_eq!(fetched.report.fetch_attempts, 1);
    // Pass 2 has no filter: it meets `7` and the nameless deep item, and counts them.
    assert_eq!(fetched.report.identities_unreadable, 2);
}

// Requirement: Ingested entity kinds

#[tokio::test]
async fn unreferenced_user_and_unknown_kind() {
    let entities = fixture_entities("disconnected");
    let plain = fetch(&MockCatalog::start(MockConfig::serving(entities.clone()))).await;
    let user = json!({"apiVersion": "backstage.io/v1alpha1", "kind": "User",
        "metadata": {"name": "idle", "namespace": "default"}, "spec": {"memberOf": []}});
    let location = json!({"apiVersion": "backstage.io/v1alpha1", "kind": "Location",
        "metadata": {"name": "elsewhere", "namespace": "default"}, "spec": {"type": "url"}});
    let mut served = entities.clone();
    served.push(user.clone());
    served.push(location);
    let catalog = MockCatalog::start(MockConfig::serving(served));
    let fetched = fetch(&catalog).await;

    // The per-kind counts include one Location, and the Location is not read in full.
    assert_eq!(fetched.kind_counts.get("location"), Some(&1));
    assert_eq!(fetched.kind_counts.get("user"), Some(&1));
    assert!(fetched.existing_refs.contains("location:default/elsewhere"));
    // The User is read in full: whether it owns something, and so becomes a node, is
    // decided by normalization.
    let mut expected = entities_of(&plain);
    expected.push(user);
    assert_eq!(entities_of(&fetched), expected);
    // The other counts are those of the fixture alone.
    let mut counts = fetched.kind_counts.clone();
    counts.remove("location");
    counts.remove("user");
    let mut plain_counts = plain.kind_counts.clone();
    plain_counts.remove("user");
    assert_eq!(counts, plain_counts);
    assert_eq!(
        fetched.kind_counts.values().sum::<u64>(),
        fetched.existing_refs.len() as u64
    );
}

// Requirement: Catalog token never logged or stored
// Requirement: Catalog response bodies never logged

#[tokio::test]
async fn token_absent_from_a_failure_message() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Always, Reply::EchoAuthorization { status: 401 }),
    );
    let (client, _) = client(&catalog);
    let error = client.fetch().await.expect_err("the fetch must fail");
    // The mock did receive the token, and echoed it.
    assert_eq!(
        catalog.requests()[0].headers.get("authorization"),
        Some(&format!("Bearer {TOKEN}"))
    );
    assert!(!texts(&error).contains(TOKEN));
    assert!(error.to_string().contains("401"));
    // Neither does the client show it.
    assert!(!format!("{client:?}").contains(TOKEN));
}

#[tokio::test]
async fn error_body_with_a_stack_trace() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Always, Reply::status(500).body(MARKER)),
    );
    let error = fetch_error(&catalog).await;
    let texts = texts(&error);
    assert!(!texts.contains(MARKER));
    assert!(!texts.contains(TOKEN));
    assert!(error.to_string().contains("500"));
    assert!(error.to_string().contains(BY_QUERY_PATH));
}

#[tokio::test]
async fn no_error_shows_the_token_a_body_or_a_cursor() {
    let configs = [
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Request(1), Reply::status(403).body(MARKER)),
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Request(1), Reply::status(429).body(MARKER))
            .fault(When::Always, Reply::status(503).body(MARKER)),
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Request(1), Reply::status(404).body(MARKER)),
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Request(1), Reply::status(200).body(MARKER)),
        MockConfig::serving(fixture_entities("star")).fault(
            When::Request(1),
            Reply::redirect("http://localhost:9/").body(MARKER),
        ),
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Request(1), Reply::Disconnect)
            .fault(When::Always, Reply::Disconnect),
        MockConfig::serving(Vec::new()),
    ];
    for config in configs {
        let catalog = MockCatalog::start(config);
        let error = fetch_error(&catalog).await;
        let texts = texts(&error);
        assert!(!texts.contains(TOKEN), "{texts}");
        assert!(!texts.contains(MARKER), "{texts}");
        // The mock's cursors start with `o=`.
        assert!(!texts.contains("o="), "{texts}");
    }
}

// Requirement: Read-only access confined to the configured catalog

#[tokio::test]
async fn only_get_requests() {
    let entities = fixture_entities("multi-path");
    let catalog = MockCatalog::start(MockConfig::serving(entities.clone()));
    let fetched = fetch(&catalog).await;
    assert_eq!(entities_of(&fetched), fetched_kinds_of(&entities));
    let requests = catalog.requests();
    assert!(!requests.is_empty());
    assert_well_formed(&requests);
    for request in &requests {
        assert_eq!(request.method, "GET");
        assert_eq!(request.path, BY_QUERY_PATH);
        assert!(!request.headers.contains_key("content-length"));
    }
}

#[tokio::test]
async fn redirect_to_another_host() {
    let other = MockCatalog::start(MockConfig::serving(fixture_entities("star")));
    // The catalog is reached as 127.0.0.1; the redirect names another host.
    let location = format!("http://localhost:{}{BY_QUERY_PATH}?limit=500", other.port());
    for status in [301, 302, 303, 307, 308] {
        let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")).fault(
            When::Always,
            Reply::status(status).header("Location", &location),
        ));
        let (client, sleeper) = client(&catalog);
        let error = client.fetch().await.expect_err("the fetch must fail");
        assert_eq!(
            error,
            CatalogError::Redirect {
                path: BY_QUERY_PATH,
                status,
                attempt: 1
            }
        );
        assert_eq!(catalog.requests().len(), 1);
        assert!(sleeper.waits().is_empty());
    }
    assert!(
        other.requests().is_empty(),
        "the other host received a request"
    );
}

#[tokio::test]
async fn redirect_on_the_same_host_is_not_followed_either() {
    let catalog = MockCatalog::start(
        MockConfig::serving(fixture_entities("star"))
            .fault(When::Request(0), Reply::redirect("/api/catalog/entities")),
    );
    assert!(matches!(
        fetch_error(&catalog).await,
        CatalogError::Redirect { status: 302, .. }
    ));
    assert_eq!(catalog.requests().len(), 1);
}

#[tokio::test]
async fn catalog_url_with_a_path_prefix_is_kept() {
    let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")));
    let (client, _) = client_at(&format!("{}/portal/", catalog.url()));
    // The mock serves no prefix: it answers 404, on the prefixed path.
    assert!(matches!(
        client.fetch().await,
        Err(CatalogError::UnexpectedStatus { status: 404, .. })
    ));
    assert_eq!(
        catalog.requests()[0].path,
        format!("/portal{BY_QUERY_PATH}")
    );
}
