//! Test support shared by the integration tests of `target-cli`: the mock catalog and the
//! fixture loader. Use it with `mod common;` at the top of a test file.
//!
//! # The mock catalog
//!
//! [`MockCatalog`] is a small HTTP server on a loopback port (on any address for
//! `examples/mock_catalog.rs`, the stand-in catalog of the deployment smoke test) that answers
//! `GET /api/catalog/entities/by-query` the way Backstage does
//! (`docs/explanation/studies/catalog-api.md`): `filter=kind=<kind>` (several are a union), `fields`,
//! `limit`, `cursor`, and a body `{items, totalItems, pageInfo: {nextCursor?}}`. The cursor
//! carries the filter and not the field selection, as the real one. It runs on plain threads,
//! so a synchronous test that starts the `target` binary can use it as well as an async one.
//!
//! ```ignore
//! let catalog = MockCatalog::start(MockConfig::serving(fixture_entities("star")).page_size(2));
//! // point the client or `target ingest` at catalog.url(), then read catalog.requests()
//! ```
//!
//! How to make it fail:
//!
//! | Wanted | Configuration |
//! |---|---|
//! | `401` to every request | `.fault(When::Always, Reply::status(401))` |
//! | `401` unless the right token is sent | `.token("expected")` |
//! | `401` whose body echoes the `Authorization` header | `.fault(When::Always, Reply::EchoAuthorization { status: 401 })` |
//! | `403` on the second page | `.fault(When::Request(1), Reply::status(403))` |
//! | one `429` with `Retry-After: 1` | `.fault(When::Request(n), Reply::status(429).header("Retry-After", "1"))` |
//! | one `503`, or `500` for ever | `.fault(When::Request(n), Reply::status(503))`, `.fault(When::Always, Reply::status(500).body("..."))` |
//! | a connection closed without an answer | `.fault(When::Request(n), Reply::Disconnect)` |
//! | a redirect | `.fault(When::Always, Reply::redirect("http://other/..."))` |
//! | an entity that changes between the passes | `.drift(Drift::FirstAttempt)` or `.drift(Drift::EveryAttempt)` |
//! | a wrong announced total | `.total_items(1)` |
//! | zero items (the wrong-permission trap) | `MockConfig::serving(Vec::new())` |
//! | an entity on two pages | put it twice in the entities |
//! | a malformed entity | put any JSON value in the entities |
//! | an entity too deep to decode | `.raw_item(text)`: the text is spliced into the page as it is |
//! | a catalog that changes, shrinks or starts to fail while a service reads it | `catalog.reconfigure(MockConfig::serving(...))` |
//! | a catalog that takes its time | `catalog.hold()`, then `catalog.release()` |
//!
//! `When::Request(n)` counts every request the server receives, from 0, faults included: a
//! fault on request `n` is answered once, and the repeat of that request is request `n + 1`.
//! [`MockCatalog::reconfigure`] replaces what is served and how it misbehaves from the next
//! request on; the requests received so far stay recorded and counted.
//!
//! While the mock is held ([`MockCatalog::hold`]) a request is received and recorded, and
//! its answer waits for [`MockCatalog::release`].
//!
//! Drift: every served entity gets a `metadata.etag` unless it has one. A listing starts with
//! a request without cursor; a fetch starts two, one per pass. `Drift::FirstAttempt` changes
//! the etag of the first served entity when the second listing starts, `Drift::EveryAttempt`
//! when every listing but the first starts.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

/// The path the mock serves.
pub const BY_QUERY_PATH: &str = "/api/catalog/entities/by-query";

/// The suffix of every cursor: characters a client must percent-encode, as the base64 of a
/// real cursor has.
const CURSOR_SUFFIX: &str = "+/=";

/// The entities of `fixtures/backstage/<name>/entities.yaml`, in file order.
pub fn fixture_entities(name: &str) -> Vec<Value> {
    entities_of(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/backstage")
            .join(name)
            .join("entities.yaml"),
    )
}

/// The entities of one file of entity YAML, in file order.
pub fn entities_of(path: &Path) -> Vec<Value> {
    let yaml =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    // `real-catalog` is beyond the parser's default budgets: the ones of `target ingest`.
    let options = serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_documents: 1_000_000,
            max_events: 50_000_000,
            max_nodes: 50_000_000,
            max_total_scalar_bytes: 256 * 1024 * 1024,
        },
    };
    serde_saphyr::from_multiple_with_options(&yaml, options)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Which requests a fault answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// The request with this index, counted from 0 over every request received.
    Request(usize),
    /// Every request.
    Always,
}

/// What a fault answers instead of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// A status, with headers and a body.
    Status {
        status: u16,
        headers: Vec<(String, String)>,
        body: String,
    },
    /// A status whose body quotes the `Authorization` header of the request.
    EchoAuthorization { status: u16 },
    /// The connection is closed without an answer.
    Disconnect,
}

impl Reply {
    /// A status with an empty body.
    pub fn status(status: u16) -> Self {
        Self::Status {
            status,
            headers: Vec::new(),
            body: String::new(),
        }
    }

    /// A `302` to `location`.
    pub fn redirect(location: &str) -> Self {
        Self::status(302).header("Location", location)
    }

    /// The same reply with one more header.
    pub fn header(mut self, name: &str, value: &str) -> Self {
        if let Self::Status { headers, .. } = &mut self {
            headers.push((name.to_owned(), value.to_owned()));
        }
        self
    }

    /// The same reply with this body.
    pub fn body(mut self, text: &str) -> Self {
        if let Self::Status { body, .. } = &mut self {
            text.clone_into(body);
        }
        self
    }
}

/// Whether the catalog changes between the passes of a fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Drift {
    /// It never changes.
    #[default]
    None,
    /// The first served entity changes between the passes of the first fetch attempt.
    FirstAttempt,
    /// The first served entity changes between the passes of every fetch attempt.
    EveryAttempt,
}

/// What a mock catalog serves and how it misbehaves.
#[derive(Debug, Clone, Default)]
pub struct MockConfig {
    entities: Vec<Value>,
    raw_items: Vec<String>,
    page_size: usize,
    total_items: Option<u64>,
    token: Option<String>,
    faults: Vec<(When, Reply)>,
    drift: Drift,
}

impl MockConfig {
    /// A catalog holding `entities`, served two per page.
    pub fn serving(entities: Vec<Value>) -> Self {
        Self {
            entities,
            page_size: 2,
            ..Self::default()
        }
    }

    /// The most items a page holds, whatever `limit` asks.
    pub fn page_size(mut self, page_size: usize) -> Self {
        assert!(page_size > 0);
        self.page_size = page_size;
        self
    }

    /// The `totalItems` every page announces, instead of the true count.
    pub fn total_items(mut self, total_items: u64) -> Self {
        self.total_items = Some(total_items);
        self
    }

    /// The token a request must send as `Authorization: Bearer <token>`, or get a `401`.
    pub fn token(mut self, token: &str) -> Self {
        self.token = Some(token.to_owned());
        self
    }

    /// Answers the matching requests with `reply`. The first matching fault wins.
    pub fn fault(mut self, when: When, reply: Reply) -> Self {
        self.faults.push((when, reply));
        self
    }

    /// How the catalog changes between passes.
    pub fn drift(mut self, drift: Drift) -> Self {
        self.drift = drift;
        self
    }

    /// One more item, served after the entities under every filter, as this exact JSON text
    /// and without a field selection applied.
    pub fn raw_item(mut self, text: &str) -> Self {
        self.raw_items.push(text.to_owned());
        self
    }
}

/// One request the mock received.
#[derive(Debug, Clone)]
pub struct Recorded {
    /// The method, as sent.
    pub method: String,
    /// The path, without the query.
    pub path: String,
    /// The query parameters, decoded, in the order sent.
    pub query: Vec<(String, String)>,
    /// The headers, names in lower case.
    pub headers: BTreeMap<String, String>,
    /// When the request arrived.
    pub at: Instant,
}

impl Recorded {
    /// The value of the first query parameter of that name.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The values of every query parameter of that name.
    pub fn params(&self, name: &str) -> Vec<&str> {
        self.query
            .iter()
            .filter(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
            .collect()
    }
}

struct State {
    config: MockConfig,
    requests: Vec<Recorded>,
    /// Listings started: successful requests without a cursor.
    listings: usize,
    /// How many times the drifting entity changed.
    generation: usize,
}

/// A running mock catalog. Dropping it stops it.
pub struct MockCatalog {
    address: SocketAddr,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    held: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl MockCatalog {
    /// Starts a mock catalog on a free loopback port.
    pub fn start(config: MockConfig) -> Self {
        Self::start_on(SocketAddr::from(([127, 0, 0, 1], 0)), config)
    }

    /// Starts a mock catalog on this address: for the stand-in catalog of the deployment
    /// smoke test (`examples/mock_catalog.rs`), which other pods must reach.
    pub fn start_on(address: SocketAddr, config: MockConfig) -> Self {
        let listener = TcpListener::bind(address).expect("the address to listen on");
        let address = listener.local_addr().expect("the bound address");
        let state = Arc::new(Mutex::new(State {
            config,
            requests: Vec::new(),
            listings: 0,
            generation: 0,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let held = Arc::new(AtomicBool::new(false));
        let thread = {
            let (state, stop) = (Arc::clone(&state), Arc::clone(&stop));
            let held = Arc::clone(&held);
            thread::spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(stream) = stream {
                        let (state, held) = (Arc::clone(&state), Arc::clone(&held));
                        thread::spawn(move || serve(stream, &state, &held));
                    }
                }
            })
        };
        Self {
            address,
            state,
            stop,
            held,
            thread: Some(thread),
        }
    }

    /// Replaces what the mock serves and how it misbehaves, from the next request on. A
    /// listing in progress continues over the new entities.
    pub fn reconfigure(&self, config: MockConfig) {
        let mut state = lock(&self.state);
        state.config = config;
        state.listings = 0;
        state.generation = 0;
    }

    /// From now on a request is received and recorded, and its answer waits for
    /// [`MockCatalog::release`].
    pub fn hold(&self) {
        self.held.store(true, Ordering::SeqCst);
    }

    /// Lets the answers that wait go, and those of later requests.
    pub fn release(&self) {
        self.held.store(false, Ordering::SeqCst);
    }

    /// The catalog URL to configure: `http://127.0.0.1:<port>`.
    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The port the mock listens on.
    pub fn port(&self) -> u16 {
        self.address.port()
    }

    /// Every request received so far, in order.
    pub fn requests(&self) -> Vec<Recorded> {
        lock(&self.state).requests.clone()
    }
}

impl Drop for MockCatalog {
    fn drop(&mut self) {
        self.held.store(false, Ordering::SeqCst);
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the accept loop so that it sees the flag.
        drop(TcpStream::connect(self.address));
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the mock sends back.
struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Response {
    fn json(status: u16, body: &Value) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
            body: body.to_string(),
        }
    }

    fn error(status: u16, name: &str, message: &str) -> Self {
        Self::json(
            status,
            &json!({"error": {"name": name, "message": message}}),
        )
    }
}

fn serve(stream: TcpStream, state: &Mutex<State>, held: &AtomicBool) {
    let Some(request) = read_request(&stream) else {
        return;
    };
    let index = {
        let mut state = lock(state);
        state.requests.push(request.clone());
        state.requests.len() - 1
    };
    while held.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(1));
    }
    let response = {
        let mut state = lock(state);
        let fault = state
            .config
            .faults
            .iter()
            .find(|(when, _)| *when == When::Always || *when == When::Request(index))
            .map(|(_, reply)| reply.clone());
        match fault {
            Some(Reply::Disconnect) => None,
            Some(Reply::Status {
                status,
                headers,
                body,
            }) => Some(Response {
                status,
                headers,
                body,
            }),
            Some(Reply::EchoAuthorization { status }) => Some(Response::error(
                status,
                "AuthenticationError",
                &format!(
                    "Illegal token: {}",
                    request
                        .headers
                        .get("authorization")
                        .map_or("", String::as_str)
                ),
            )),
            None => Some(answer(&mut state, &request)),
        }
    };
    let mut stream = stream;
    if let Some(response) = response {
        let mut head = format!(
            "HTTP/1.1 {} Mock\r\nContent-Length: {}\r\nConnection: close\r\n",
            response.status,
            response.body.len()
        );
        for (name, value) in &response.headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        drop(stream.write_all(head.as_bytes()));
        drop(stream.write_all(response.body.as_bytes()));
        drop(stream.flush());
    }
    drop(stream.shutdown(Shutdown::Both));
}

fn read_request(stream: &TcpStream) -> Option<Recorded> {
    let at = Instant::now();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_lowercase(), value.trim().to_owned());
        }
    }
    let length: usize = headers
        .get("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    Some(Recorded {
        method,
        path: path.to_owned(),
        query: query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                (decode(key), decode(value))
            })
            .collect(),
        headers,
        at,
    })
}

/// Decodes one form-encoded query component.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = (bytes[index] == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[index], hex) {
            (_, Some(byte)) => {
                decoded.push(byte);
                index += 3;
                continue;
            }
            (b'+', _) => decoded.push(b' '),
            (byte, _) => decoded.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// The answer of a catalog that works.
fn answer(state: &mut State, request: &Recorded) -> Response {
    if request.path != BY_QUERY_PATH {
        return Response::error(404, "NotFoundError", "no such route");
    }
    if request.method != "GET" {
        return Response::error(405, "NotAllowedError", "the mock catalog is read-only");
    }
    if let Some(token) = &state.config.token {
        match request.headers.get("authorization") {
            None => return Response::error(401, "AuthenticationError", "Missing credentials"),
            Some(sent) if *sent != format!("Bearer {token}") => {
                return Response::error(401, "AuthenticationError", "Illegal token");
            }
            Some(_) => {}
        }
    }
    if request.param("orderField").is_some() {
        // Ordering by a field drops the entities that lack it: the mock refuses it outright.
        return Response::error(400, "InputError", "the mock catalog refuses orderField");
    }
    let limit = match request.param("limit").map(str::parse::<usize>) {
        None => 200,
        Some(Ok(limit)) => limit,
        Some(Err(_)) => return Response::error(400, "InputError", "limit is not a number"),
    };

    // Where the page starts and which kinds it holds: from the cursor, else from the filter.
    let (offset, kinds) = match request.param("cursor") {
        Some(cursor) => match parse_cursor(cursor) {
            Some(position) => position,
            None => return Response::error(400, "InputError", "malformed cursor"),
        },
        None => {
            let mut kinds = Vec::new();
            for filter in request.params("filter") {
                match filter.strip_prefix("kind=") {
                    Some(kind) if !kind.contains(',') => kinds.push(kind.to_lowercase()),
                    _ => return Response::error(400, "InputError", "unsupported filter"),
                }
            }
            if state.listings >= 1
                && (state.config.drift == Drift::EveryAttempt
                    || (state.config.drift == Drift::FirstAttempt && state.listings == 1))
            {
                state.generation += 1;
            }
            state.listings += 1;
            (0, kinds)
        }
    };
    let fields: Option<Vec<&str>> = request
        .param("fields")
        .map(|fields| fields.split(',').collect());

    let mut items: Vec<String> = state
        .config
        .entities
        .iter()
        .enumerate()
        .filter(|(_, entity)| {
            kinds.is_empty()
                || entity
                    .get("kind")
                    .and_then(Value::as_str)
                    .is_some_and(|kind| kinds.contains(&kind.to_lowercase()))
        })
        .map(|(index, entity)| {
            let generation = if index == 0 { state.generation } else { 0 };
            let served = with_etag(entity, index, generation);
            match &fields {
                Some(fields) => project(&served, fields).to_string(),
                None => served.to_string(),
            }
        })
        .collect();
    items.extend(state.config.raw_items.iter().cloned());

    let total = items.len();
    let end = total.min(offset + limit.min(state.config.page_size));
    let page = items.get(offset..end).unwrap_or_default().join(",");
    let page_info = if end < total {
        json!({"nextCursor": format!("o={end}&k={}{CURSOR_SUFFIX}", kinds.join(","))})
    } else {
        json!({})
    };
    Response {
        status: 200,
        headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
        body: format!(
            r#"{{"items":[{page}],"totalItems":{},"pageInfo":{page_info}}}"#,
            state.config.total_items.unwrap_or(total as u64)
        ),
    }
}

fn parse_cursor(cursor: &str) -> Option<(usize, Vec<String>)> {
    let (offset, kinds) = cursor
        .strip_suffix(CURSOR_SUFFIX)?
        .strip_prefix("o=")?
        .split_once("&k=")?;
    Some((
        offset.parse().ok()?,
        kinds
            .split(',')
            .filter(|kind| !kind.is_empty())
            .map(str::to_owned)
            .collect(),
    ))
}

/// The entity as served: with a `metadata.etag` when it has a metadata object without one.
fn with_etag(entity: &Value, index: usize, generation: usize) -> Value {
    let mut served = entity.clone();
    if let Some(metadata) = served.get_mut("metadata").and_then(Value::as_object_mut) {
        metadata
            .entry("etag")
            .or_insert_with(|| Value::String(format!("etag-{index}-{generation}")));
    }
    served
}

/// The entity reduced to the dotted paths of a field selection.
fn project(entity: &Value, fields: &[&str]) -> Value {
    let mut projected = Map::new();
    for field in fields {
        let path: Vec<&str> = field.split('.').collect();
        copy_path(entity, &path, &mut projected);
    }
    Value::Object(projected)
}

/// Copies the value at `path` of `source`, when there is one, to the same path of `target`.
fn copy_path(source: &Value, path: &[&str], target: &mut Map<String, Value>) {
    let Some((key, rest)) = path.split_first() else {
        return;
    };
    let Some(value) = source.get(key) else {
        return;
    };
    if rest.is_empty() {
        target.insert((*key).to_owned(), value.clone());
    } else if let Some(inner) = target
        .entry(*key)
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
    {
        copy_path(value, rest, inner);
    }
}
