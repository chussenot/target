//! The catalog client: reads a Backstage catalog completely and read-only
//! (spec `catalog-ingestion`, `docs/explanation/decisions/0004-catalog-access.md`,
//! `docs/explanation/studies/catalog-api.md`).
//!
//! One [`CatalogClient::fetch`] makes two passes over `GET /api/catalog/entities/by-query`:
//!
//! | Pass | Query of the first page | Reads |
//! |---|---|---|
//! | 1 | `limit=500` and one `filter=kind=<kind>` per kind of [`FETCHED_KINDS`] | full entities |
//! | 2 | `limit=500` and `fields=`[`IDENTITY_FIELDS`] | kind, name, namespace and etag of every entity of every kind |
//!
//! Every later page of a pass sends `limit`, the `cursor` of the page before it and, in
//! pass 2, the same `fields`: the cursor carries the filter but not the field selection. No
//! ordering field is ever sent, because ordering by a field drops the entities that lack it.
//! A pass ends when a page carries no next cursor; the announced total is not read.
//!
//! What the client does with each answer:
//!
//! | Answer | Behaviour |
//! |---|---|
//! | `200` | the page is decoded item by item |
//! | `401`, `403` | fails at once, no retry |
//! | `429` | waits for `Retry-After` (whole seconds, [`FetchOptions::retry_after_cap`] at most), or for the backoff delay without it, then repeats the request; bounded |
//! | `5xx`, transport failure | repeats the request after an increasing delay; bounded |
//! | `3xx` | fails: no redirect is followed, to the same host or another |
//! | anything else | fails, no retry |
//!
//! When the refs and etags of the two passes differ for a kind of pass 1, the whole fetch is
//! made again, [`FetchOptions::max_fetch_attempts`] times at most; the last attempt is
//! returned with [`CatalogFetch::drift`] set. A pass 1 without one entity of the ingested
//! kinds is a failure, never an empty catalog.
//!
//! The client sends `GET` only, to one URL only, and uses no proxy. An error names the request
//! path, the status code and the attempt number: never the token, a response body, an entity
//! or a cursor. This module writes no log.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::time::Duration;

use reqwest::header::{AUTHORIZATION, HeaderMap, RETRY_AFTER};
use reqwest::{StatusCode, Url};
use serde_json::Value;
use target_core::normalize::{INGESTED_KINDS, OWNER_ONLY_KIND, entity_ref};

mod page;
mod token;

#[cfg(test)]
mod tests;

pub use token::{CATALOG_TOKEN_ENV, CatalogToken};

/// The path of the only endpoint the client calls, under the catalog URL.
pub const BY_QUERY_PATH: &str = "/api/catalog/entities/by-query";

/// The field selection of pass 2.
pub const IDENTITY_FIELDS: &str = "kind,metadata.name,metadata.namespace,metadata.etag";

/// The kinds pass 1 reads in full, in lower case: the ingested kinds, and User, which
/// normalization keeps only when it is referenced as an owner.
pub const FETCHED_KINDS: [&str; 7] = [
    INGESTED_KINDS[0],
    INGESTED_KINDS[1],
    INGESTED_KINDS[2],
    INGESTED_KINDS[3],
    INGESTED_KINDS[4],
    INGESTED_KINDS[5],
    OWNER_ONLY_KIND,
];

/// The longest wait the client grants a `Retry-After` by default: two minutes.
pub const MAX_RETRY_AFTER: Duration = Duration::from_secs(120);

/// Why the catalog could not be read. No variant holds the token, a response body, an entity
/// or a cursor.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    /// The token variable is unset or empty.
    #[error("the catalog token is missing: set the environment variable `TARGET_CATALOG_TOKEN`")]
    MissingToken,
    /// The token cannot be sent in an HTTP header.
    #[error(
        "the value of the environment variable `TARGET_CATALOG_TOKEN` cannot be sent as an HTTP header"
    )]
    InvalidToken,
    /// The catalog URL cannot be used.
    #[error("the catalog URL cannot be used: {reason}")]
    InvalidUrl {
        /// What is wrong with it. Never the URL itself.
        reason: &'static str,
    },
    /// The HTTP client could not be set up.
    #[error("the HTTP client could not be set up")]
    ClientSetup,
    /// The catalog refused the token.
    #[error(
        "the catalog answered {status} to GET {path} (attempt {attempt}): the token was refused; not retried"
    )]
    Authentication {
        /// The request path.
        path: &'static str,
        /// `401` or `403`.
        status: u16,
        /// The attempt of this request that got the answer, from 1.
        attempt: u32,
    },
    /// The catalog kept answering `429`.
    #[error(
        "the catalog answered 429 to GET {path} (attempt {attempt}): rate limited, retries exhausted"
    )]
    RateLimited {
        /// The request path.
        path: &'static str,
        /// The attempt of this request that got the last answer, from 1.
        attempt: u32,
    },
    /// The catalog kept answering `5xx`.
    #[error("the catalog answered {status} to GET {path} (attempt {attempt}): retries exhausted")]
    Server {
        /// The request path.
        path: &'static str,
        /// The status of the last answer.
        status: u16,
        /// The attempt of this request that got the last answer, from 1.
        attempt: u32,
    },
    /// The request kept failing before a complete answer arrived.
    #[error("GET {path} failed (attempt {attempt}): {kind}; retries exhausted")]
    Transport {
        /// The request path.
        path: &'static str,
        /// What failed.
        kind: TransportFailure,
        /// The attempt of this request that failed last, from 1.
        attempt: u32,
    },
    /// The catalog answered with a redirect. None is followed.
    #[error(
        "the catalog answered {status} to GET {path} (attempt {attempt}): a redirect, which is not followed; requests go to the configured catalog URL only"
    )]
    Redirect {
        /// The request path.
        path: &'static str,
        /// The status of the answer.
        status: u16,
        /// The attempt of this request that got the answer, from 1.
        attempt: u32,
    },
    /// The catalog answered with a status the client does not retry.
    #[error("the catalog answered {status} to GET {path} (attempt {attempt}); not retried")]
    UnexpectedStatus {
        /// The request path.
        path: &'static str,
        /// The status of the answer.
        status: u16,
        /// The attempt of this request that got the answer, from 1.
        attempt: u32,
    },
    /// A `200` whose body is not a by-query page.
    #[error(
        "the catalog answered 200 to GET {path} (attempt {attempt}) with a body that is not a by-query page"
    )]
    InvalidPage {
        /// The request path.
        path: &'static str,
        /// The attempt of this request that got the answer, from 1.
        attempt: u32,
    },
    /// The catalog returned a cursor it had already returned, or more pages than
    /// [`FetchOptions::max_pages`].
    #[error("GET {path} does not end: {pages} pages were read without reaching the last one")]
    EndlessPaging {
        /// The request path.
        path: &'static str,
        /// How many pages of the pass were read.
        pages: u64,
    },
    /// A successful read without one entity of the ingested kinds.
    #[error(
        "the catalog returned zero entities of the ingested kinds: this usually means a token without the `catalog.entity.read` permission"
    )]
    ZeroEntities,
}

/// What failed in a request that got no complete answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportFailure {
    /// No connection could be made.
    Connect,
    /// The request or the answer took too long.
    Timeout,
    /// The connection failed while the request was sent or the answer read.
    Interrupted,
}

impl std::fmt::Display for TransportFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Connect => "no connection to the catalog",
            Self::Timeout => "timed out",
            Self::Interrupted => "the connection failed",
        })
    }
}

impl TransportFailure {
    fn of(error: &reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else if error.is_connect() {
            Self::Connect
        } else {
            Self::Interrupted
        }
    }
}

/// Waits. The client never reads a clock or sleeps by itself, so that a test can record the
/// waits instead of spending them.
pub trait Sleeper {
    /// Returns once `duration` has passed.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send;
}

/// The sleeper of the binary: the timer of the tokio runtime.
#[derive(Debug, Clone, Copy, Default)]
pub struct TokioSleeper;

impl Sleeper for TokioSleeper {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        tokio::time::sleep(duration)
    }
}

/// The bounds of a fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchOptions {
    /// Entities asked per page.
    pub page_size: u32,
    /// How many times the two passes are made when they keep disagreeing. At least 1.
    pub max_fetch_attempts: u32,
    /// How many times one request is repeated after a `429`.
    pub max_rate_limit_retries: u32,
    /// How many times one request is repeated after a `5xx` or a transport failure.
    pub max_error_retries: u32,
    /// The delay before the first repeat; each later one doubles it.
    pub backoff_base: Duration,
    /// The longest backoff delay. `Retry-After` is not capped by it.
    pub backoff_cap: Duration,
    /// The longest wait a `Retry-After` is honoured for: [`MAX_RETRY_AFTER`] by default. A
    /// catalog that asks for more is asked again after this long, so that one answer cannot
    /// hold an ingest for hours; the number of repeats stays bounded.
    pub retry_after_cap: Duration,
    /// How long establishing a connection may take.
    pub connect_timeout: Duration,
    /// How long one request may take, answer included.
    pub request_timeout: Duration,
    /// How many pages one pass may read.
    pub max_pages: u64,
}

impl Default for FetchOptions {
    fn default() -> Self {
        Self {
            page_size: 500,
            max_fetch_attempts: 3,
            max_rate_limit_retries: 5,
            max_error_retries: 4,
            backoff_base: Duration::from_millis(500),
            backoff_cap: Duration::from_secs(30),
            retry_after_cap: MAX_RETRY_AFTER,
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(60),
            max_pages: 100_000,
        }
    }
}

impl FetchOptions {
    /// The delay before repeat number `retry` (from 0) of a request.
    fn backoff(&self, retry: u32) -> Duration {
        let factor = 1u32.checked_shl(retry).unwrap_or(u32::MAX);
        self.backoff_base
            .saturating_mul(factor)
            .min(self.backoff_cap)
    }
}

/// An entity of pass 1 that could not be decoded. Its payload is not kept.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UndecodableEntity {
    /// Its ref, when the identity fields could be read.
    pub entity_ref: Option<String>,
}

/// The numbers of a fetch, for the outcome report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FetchReport {
    /// How many times the two passes were made.
    pub fetch_attempts: u32,
    /// Requests sent, repeats included, over every attempt.
    pub requests: u64,
    /// Requests repeated after a `429`, a `5xx` or a transport failure, over every attempt.
    pub retries: u64,
    /// Entities of pass 1 dropped because their ref had already been read (last attempt).
    pub duplicates_dropped: u64,
    /// Entities of pass 1 handed over without a readable ref (last attempt). They are in
    /// [`CatalogFetch::entities`]; normalization records them.
    pub entities_without_ref: u64,
    /// Items of pass 2 whose identity could not be read (last attempt). They are in no count.
    pub identities_unreadable: u64,
}

/// What a fetch read.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogFetch {
    /// The entities of pass 1, each ref once, in the order the catalog returned them.
    pub entities: Vec<Value>,
    /// The entities of pass 1 that could not be decoded, sorted.
    pub undecodable: Vec<UndecodableEntity>,
    /// The refs of every entity the catalog holds, of every kind: pass 2, and the refs of
    /// pass 1.
    pub existing_refs: BTreeSet<String>,
    /// The number of entities per kind over [`CatalogFetch::existing_refs`], kinds in lower
    /// case, kinds that are not ingested included.
    pub kind_counts: BTreeMap<String, u64>,
    /// Whether the two passes of the last attempt disagreed: the catalog was seen to change.
    pub drift: bool,
    /// The numbers of the fetch.
    pub report: FetchReport,
}

/// Which pass a request belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    Entities,
    Identities,
}

/// What pass 1 read.
#[derive(Default)]
struct EntitiesPass {
    entities: Vec<Value>,
    undecodable: Vec<UndecodableEntity>,
    /// Ref to etag of every entity with a readable ref.
    etags: BTreeMap<String, Option<String>>,
    duplicates_dropped: u64,
    without_ref: u64,
}

/// What pass 2 read.
#[derive(Default)]
struct IdentitiesPass {
    etags: BTreeMap<String, Option<String>>,
    unreadable: u64,
}

/// The catalog client. See the module documentation.
#[derive(Debug)]
pub struct CatalogClient<S = TokioSleeper> {
    http: reqwest::Client,
    endpoint: Url,
    token: CatalogToken,
    options: FetchOptions,
    sleeper: S,
}

impl CatalogClient<TokioSleeper> {
    /// A client for the Backstage backend at `catalog_url` (for example
    /// `https://backstage.example.com`; a path prefix is kept), with the default bounds.
    ///
    /// # Errors
    ///
    /// [`CatalogError::InvalidUrl`] or [`CatalogError::ClientSetup`]. No request is sent.
    pub fn new(catalog_url: &str, token: CatalogToken) -> Result<Self, CatalogError> {
        Self::with(catalog_url, token, FetchOptions::default(), TokioSleeper)
    }
}

impl<S: Sleeper> CatalogClient<S> {
    /// A client with its own bounds and its own way to wait.
    ///
    /// # Errors
    ///
    /// As [`CatalogClient::new`].
    pub fn with(
        catalog_url: &str,
        token: CatalogToken,
        options: FetchOptions,
        sleeper: S,
    ) -> Result<Self, CatalogError> {
        let endpoint = endpoint(catalog_url)?;
        let http = reqwest::Client::builder()
            // Egress is the configured catalog URL only (`docs/explanation/architecture.md` §8).
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(options.connect_timeout)
            .timeout(options.request_timeout)
            .user_agent(concat!("target/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| CatalogError::ClientSetup)?;
        Ok(Self {
            http,
            endpoint,
            token,
            options,
            sleeper,
        })
    }

    /// Reads the catalog: both passes, repeated while they disagree, within the bounds.
    ///
    /// # Errors
    ///
    /// Any [`CatalogError`] but the token and URL ones. Nothing is returned on an error: a
    /// partial read never passes for a catalog.
    pub async fn fetch(&self) -> Result<CatalogFetch, CatalogError> {
        let mut report = FetchReport::default();
        let attempts = self.options.max_fetch_attempts.max(1);
        loop {
            report.fetch_attempts += 1;
            tracing::debug!(attempt = report.fetch_attempts, "pass 1: the entities");
            let entities = self.entities_pass(&mut report).await?;
            let ingested = entities
                .etags
                .keys()
                .filter(|entity_ref| INGESTED_KINDS.contains(&kind_of(entity_ref)))
                .count();
            if ingested == 0 {
                return Err(CatalogError::ZeroEntities);
            }
            tracing::debug!(
                entities = entities.etags.len(),
                "pass 2: the identity of every entity, to see a change of the catalog"
            );
            let identities = self.identities_pass(&mut report).await?;

            let drift = !identities
                .etags
                .iter()
                .filter(|(entity_ref, _)| FETCHED_KINDS.contains(&kind_of(entity_ref)))
                .eq(entities.etags.iter());
            tracing::debug!(
                identities = identities.etags.len(),
                drift,
                "the two passes are compared"
            );
            if drift && report.fetch_attempts < attempts {
                continue;
            }

            let mut existing_refs: BTreeSet<String> = identities.etags.into_keys().collect();
            existing_refs.extend(entities.etags.into_keys());
            let mut kind_counts: BTreeMap<String, u64> = BTreeMap::new();
            for existing in &existing_refs {
                *kind_counts.entry(kind_of(existing).to_owned()).or_default() += 1;
            }
            let mut undecodable = entities.undecodable;
            undecodable.sort();
            report.duplicates_dropped = entities.duplicates_dropped;
            report.entities_without_ref = entities.without_ref;
            report.identities_unreadable = identities.unreadable;
            return Ok(CatalogFetch {
                entities: entities.entities,
                undecodable,
                existing_refs,
                kind_counts,
                drift,
                report,
            });
        }
    }

    async fn entities_pass(&self, report: &mut FetchReport) -> Result<EntitiesPass, CatalogError> {
        let mut pass = EntitiesPass::default();
        self.pages(Pass::Entities, report, |item| match item {
            page::Item::Decoded(entity) => match entity_ref(&entity) {
                Some(entity_ref) => {
                    if let Entry::Vacant(vacant) = pass.etags.entry(entity_ref) {
                        vacant.insert(etag(&entity));
                        pass.entities.push(entity);
                    } else {
                        pass.duplicates_dropped += 1;
                    }
                }
                None => {
                    pass.without_ref += 1;
                    pass.entities.push(entity);
                }
            },
            page::Item::Undecodable(identity) => {
                let entity_ref = identity.map(|identity| {
                    // It exists, whatever its payload: a relation to it is not dangling.
                    pass.etags
                        .entry(identity.entity_ref.clone())
                        .or_insert(identity.etag);
                    identity.entity_ref
                });
                pass.undecodable.push(UndecodableEntity { entity_ref });
            }
        })
        .await?;
        pass.undecodable.dedup();
        Ok(pass)
    }

    async fn identities_pass(
        &self,
        report: &mut FetchReport,
    ) -> Result<IdentitiesPass, CatalogError> {
        let mut pass = IdentitiesPass::default();
        self.pages(Pass::Identities, report, |item| {
            let identity = match item {
                page::Item::Decoded(entity) => {
                    entity_ref(&entity).map(|entity_ref| (entity_ref, etag(&entity)))
                }
                page::Item::Undecodable(identity) => {
                    identity.map(|identity| (identity.entity_ref, identity.etag))
                }
            };
            match identity {
                Some((entity_ref, etag)) => {
                    pass.etags.entry(entity_ref).or_insert(etag);
                }
                None => pass.unreadable += 1,
            }
        })
        .await?;
        Ok(pass)
    }

    /// Reads every page of a pass, handing each item to `take`.
    async fn pages(
        &self,
        pass: Pass,
        report: &mut FetchReport,
        mut take: impl FnMut(page::Item),
    ) -> Result<(), CatalogError> {
        let mut cursor: Option<String> = None;
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut pages = 0u64;
        loop {
            let url = self.page_url(pass, cursor.as_deref());
            let (body, attempt) = self.get(&url, report).await?;
            let page = page::decode(&body).ok_or(CatalogError::InvalidPage {
                path: BY_QUERY_PATH,
                attempt,
            })?;
            pages += 1;
            tracing::debug!(
                page = pages,
                bytes = body.len(),
                items = page.items.len(),
                more = page.next_cursor.is_some(),
                "page read"
            );
            page.items.into_iter().for_each(&mut take);
            let Some(next) = page.next_cursor else {
                return Ok(());
            };
            if pages >= self.options.max_pages || !seen.insert(next.clone()) {
                return Err(CatalogError::EndlessPaging {
                    path: BY_QUERY_PATH,
                    pages,
                });
            }
            cursor = Some(next);
        }
    }

    fn page_url(&self, pass: Pass, cursor: Option<&str>) -> Url {
        let mut url = self.endpoint.clone();
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("limit", &self.options.page_size.to_string());
            if pass == Pass::Identities {
                query.append_pair("fields", IDENTITY_FIELDS);
            }
            match cursor {
                Some(cursor) => {
                    query.append_pair("cursor", cursor);
                }
                // The cursor carries the filter: it is sent on the first page only.
                None if pass == Pass::Entities => {
                    for kind in FETCHED_KINDS {
                        query.append_pair("filter", &format!("kind={kind}"));
                    }
                }
                None => {}
            }
        }
        url
    }

    /// One request, repeated within the bounds. Gives the body of the `200` and the attempt
    /// that got it.
    async fn get(
        &self,
        url: &Url,
        report: &mut FetchReport,
    ) -> Result<(Vec<u8>, u32), CatalogError> {
        let path = BY_QUERY_PATH;
        let mut attempt = 0u32;
        let mut rate_limit_retries = 0u32;
        let mut error_retries = 0u32;
        loop {
            attempt += 1;
            report.requests += 1;
            // The URL holds no secret: the token travels in a header.
            tracing::debug!(url = %url, attempt, "GET");
            let failure = match self.send(url).await {
                Ok(Answer::Page(body)) => return Ok((body, attempt)),
                Ok(Answer::Status(status, headers)) => match status.as_u16() {
                    401 | 403 => {
                        return Err(CatalogError::Authentication {
                            path,
                            status: status.as_u16(),
                            attempt,
                        });
                    }
                    429 => {
                        if rate_limit_retries >= self.options.max_rate_limit_retries {
                            return Err(CatalogError::RateLimited { path, attempt });
                        }
                        let delay = retry_after(&headers).map_or_else(
                            || self.options.backoff(rate_limit_retries),
                            |asked| asked.min(self.options.retry_after_cap),
                        );
                        rate_limit_retries += 1;
                        report.retries += 1;
                        tracing::debug!(wait_ms = delay.as_millis(), "rate limited: waiting");
                        self.sleeper.sleep(delay).await;
                        continue;
                    }
                    code if status.is_server_error() => CatalogError::Server {
                        path,
                        status: code,
                        attempt,
                    },
                    code if status.is_redirection() => {
                        return Err(CatalogError::Redirect {
                            path,
                            status: code,
                            attempt,
                        });
                    }
                    code => {
                        return Err(CatalogError::UnexpectedStatus {
                            path,
                            status: code,
                            attempt,
                        });
                    }
                },
                Err(kind) => {
                    tracing::debug!(failure = %kind, "no answer");
                    CatalogError::Transport {
                        path,
                        kind,
                        attempt,
                    }
                }
            };
            if error_retries >= self.options.max_error_retries {
                return Err(failure);
            }
            let delay = self.options.backoff(error_retries);
            error_retries += 1;
            report.retries += 1;
            tracing::debug!(wait_ms = delay.as_millis(), "repeating after a failure");
            self.sleeper.sleep(delay).await;
        }
    }

    /// One `GET`. The body is read only of a `200`.
    async fn send(&self, url: &Url) -> Result<Answer, TransportFailure> {
        let response = self
            .http
            .get(url.clone())
            .header(AUTHORIZATION, self.token.authorization())
            .send()
            .await
            .map_err(|error| TransportFailure::of(&error))?;
        let status = response.status();
        tracing::debug!(status = status.as_u16(), "answer");
        if status != StatusCode::OK {
            return Ok(Answer::Status(status, response.headers().clone()));
        }
        let body = response
            .bytes()
            .await
            .map_err(|error| TransportFailure::of(&error))?;
        Ok(Answer::Page(body.to_vec()))
    }
}

/// What a request got.
enum Answer {
    /// The body of a `200`.
    Page(Vec<u8>),
    /// Any other status, with its headers. Its body is dropped unread.
    Status(StatusCode, HeaderMap),
}

/// The by-query endpoint under a catalog URL.
fn endpoint(catalog_url: &str) -> Result<Url, CatalogError> {
    let invalid = |reason| CatalogError::InvalidUrl { reason };
    let mut url = Url::parse(catalog_url).map_err(|_| invalid("it is not an absolute URL"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid("its scheme is neither http nor https"));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(invalid("it names no host"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid(
            "it carries credentials; the token comes from the environment only",
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(invalid("it carries a query or a fragment"));
    }
    let prefix = url.path().trim_end_matches('/').to_owned();
    url.set_path(&format!("{prefix}{BY_QUERY_PATH}"));
    Ok(url)
}

/// The wait a `429` asks for, when it gives one in whole seconds. The date form is not
/// read: the client has no clock, and falls back to the backoff delay.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let seconds: u64 = headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(seconds))
}

/// `metadata.etag` of an entity.
fn etag(entity: &Value) -> Option<String> {
    entity
        .get("metadata")?
        .get("etag")?
        .as_str()
        .map(str::to_owned)
}

/// The kind of a ref `kind:namespace/name`.
fn kind_of(entity_ref: &str) -> &str {
    entity_ref.split_once(':').map_or("", |(kind, _)| kind)
}
