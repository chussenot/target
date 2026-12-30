//! The parts of the client that need no server. The scenarios of spec `catalog-ingestion`
//! run against the mock catalog in `tests/catalog_client.rs`.

use std::ffi::OsString;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};

use super::page::{self, Identity, Item};
use super::{BY_QUERY_PATH, CatalogError, CatalogToken, FetchOptions, endpoint, retry_after};

const TOKEN: &str = "s3cr3t-recognizable-token-value";

fn error_of<T>(result: Result<T, CatalogError>) -> CatalogError {
    match result {
        Ok(_) => panic!("an error was expected"),
        Err(error) => error,
    }
}

/// Spec scenario "Token missing", at the level of the client: without the variable there is
/// no token value, and without a token value no client can be built.
#[test]
fn token_missing() {
    for value in [None, Some(OsString::new())] {
        let error = error_of(CatalogToken::from_value(value));
        assert_eq!(error, CatalogError::MissingToken);
        assert!(error.to_string().contains("TARGET_CATALOG_TOKEN"));
    }
}

#[test]
fn token_debug_reveals_nothing() {
    let token = CatalogToken::from_value(Some(TOKEN.into())).expect("a valid token");
    assert_eq!(format!("{token:?}"), "CatalogToken(hidden)");
    assert_eq!(format!("{token:#?}"), "CatalogToken(hidden)");
    let header = format!("{:?}", token.authorization());
    assert!(!header.contains(TOKEN), "{header}");
}

#[test]
fn token_that_cannot_be_a_header_is_refused_without_being_quoted() {
    let error = error_of(CatalogToken::from_value(Some("line\nbreak-secret".into())));
    assert_eq!(error, CatalogError::InvalidToken);
    assert!(!error.to_string().contains("break-secret"));
    assert!(!format!("{error:?}").contains("break-secret"));
}

#[test]
fn endpoint_is_the_by_query_path_under_the_catalog_url() {
    for (given, expected) in [
        (
            "http://backstage:7007",
            "http://backstage:7007/api/catalog/entities/by-query",
        ),
        (
            "http://backstage:7007/",
            "http://backstage:7007/api/catalog/entities/by-query",
        ),
        (
            "https://example.com/portal/",
            "https://example.com/portal/api/catalog/entities/by-query",
        ),
    ] {
        assert_eq!(endpoint(given).expect("a usable URL").as_str(), expected);
    }
    assert!(BY_QUERY_PATH.starts_with('/'));
}

#[test]
fn unusable_catalog_urls_are_refused_without_being_quoted() {
    for given in [
        "backstage:7007/x",
        "not a url",
        "ftp://backstage",
        "file:///etc/passwd",
        "https://user:hunter2@backstage",
        "https://backstage/?token=hunter2",
        "https://backstage/#hunter2",
    ] {
        let error = error_of(endpoint(given));
        assert!(matches!(error, CatalogError::InvalidUrl { .. }), "{given}");
        assert!(!error.to_string().contains("hunter2"));
    }
}

#[test]
fn retry_after_reads_whole_seconds_only() {
    let with = |value: &'static str| {
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, HeaderValue::from_static(value));
        retry_after(&headers)
    };
    assert_eq!(with("1"), Some(Duration::from_secs(1)));
    assert_eq!(with(" 120 "), Some(Duration::from_secs(120)));
    assert_eq!(with("Wed, 21 Oct 2026 07:28:00 GMT"), None);
    assert_eq!(with("-1"), None);
    assert_eq!(retry_after(&HeaderMap::new()), None);
}

#[test]
fn backoff_doubles_up_to_the_cap() {
    let options = FetchOptions {
        backoff_base: Duration::from_millis(500),
        backoff_cap: Duration::from_secs(3),
        ..FetchOptions::default()
    };
    let delays: Vec<u64> = (0..5)
        .map(|retry| options.backoff(retry).as_millis() as u64)
        .collect();
    assert_eq!(delays, [500, 1000, 2000, 3000, 3000]);
    assert_eq!(options.backoff(200), Duration::from_secs(3));
}

#[test]
fn a_body_that_is_not_a_page_is_refused() {
    assert!(page::decode(b"<html>login</html>").is_none());
    assert!(page::decode(br#"{"error": {"name": "x"}}"#).is_none());
    assert!(page::decode(br#"{"items": {}}"#).is_none());
}

#[test]
fn a_page_without_page_info_is_the_last_page() {
    let page = page::decode(br#"{"items": [], "totalItems": 0}"#).expect("a page");
    assert!(page.items.is_empty());
    assert_eq!(page.next_cursor, None);
}

/// An entity nested deeper than the JSON decoder goes is lost alone: the page and its other
/// entities are read, and the entity is still identified.
#[test]
fn an_item_too_deep_to_decode_does_not_take_the_page_with_it() {
    let deep = format!("{}1{}", "[".repeat(400), "]".repeat(400));
    let body = format!(
        r#"{{"items": [
            {{"kind": "Component", "metadata": {{"name": "a"}}}},
            {{"kind": "API", "metadata": {{"name": "Deep", "namespace": "ns", "etag": "e1"}}, "spec": {deep}}},
            {{"metadata": {{"name": "nameless"}}, "spec": {deep}}},
            7
        ], "totalItems": 4, "pageInfo": {{"nextCursor": "next"}}}}"#
    );
    let page = page::decode(body.as_bytes()).expect("a page");
    assert_eq!(page.next_cursor.as_deref(), Some("next"));
    assert_eq!(page.items.len(), 4);
    assert!(matches!(&page.items[0], Item::Decoded(value) if value["metadata"]["name"] == "a"));
    assert!(matches!(
        &page.items[1],
        Item::Undecodable(Some(Identity { entity_ref, etag }))
            if entity_ref == "api:ns/deep" && etag.as_deref() == Some("e1")
    ));
    assert!(matches!(&page.items[2], Item::Undecodable(None)));
    assert!(matches!(&page.items[3], Item::Decoded(value) if value == 7));
}
