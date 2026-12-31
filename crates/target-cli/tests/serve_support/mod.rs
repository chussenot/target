//! Test support for `target serve`: a data directory holding fixtures, the service in
//! process, and the service as a process. Use it with `mod serve_support;`.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, sleep};
use std::time::{Duration, Instant, SystemTime};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use serde_json::Value;
use target_cli::catalog::FetchOptions;
use target_cli::ingest::{IngestRequest, Source, ingest};
use target_cli::serve::load::Analyst;
use target_cli::serve::logging::{LogLevel, subscriber};
use target_cli::serve::state::Pinned;
use target_cli::store::{FixedClock, SnapshotStore, Timestamp};
use target_core::config::AnalysisConfig;
use target_core::model::SnapshotId;
use target_litmus::ExportConfiguration;
use tower::ServiceExt;
use tracing_subscriber::fmt::MakeWriter;

/// How long a test waits for the service to do something before it fails.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// A directory of its own for one test, removed when the test ends.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("target-serve-test-{}-{serial}", std::process::id()));
        // Left by an earlier run of the same pid, if at all.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the temporary directory is created");
        Self(path)
    }

    /// A data directory that does not exist yet.
    pub fn data_dir(&self) -> PathBuf {
        self.0.join("data")
    }

    pub fn store(&self) -> SnapshotStore {
        SnapshotStore::open(self.data_dir())
    }

    /// Ingests `fixtures/backstage/<name>` into the data directory, at `seconds` after the epoch, and
    /// gives the id of its snapshot.
    pub fn ingest_fixture(&self, name: &str, seconds: u64) -> SnapshotId {
        let request = IngestRequest {
            source: Source::File(fixture_dir(name)),
            data_dir: self.data_dir(),
            retention: 30,
            fetch: FetchOptions::default(),
        };
        let clock = FixedClock(Timestamp::from_unix_millis(seconds * 1000).expect("a time"));
        ingest(&request, None, &clock)
            .expect("the fixture is ingested")
            .id
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/backstage")
        .join(name)
}

/// A directory of `fixtures/directories`.
pub fn stored_dir(name: &str) -> PathBuf {
    fixture_dir("../directories").join(name)
}

/// Every file of a directory and below, with its bytes and the time it was last written.
pub fn files(directory: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut files = BTreeMap::new();
    let mut directories = vec![directory.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(directory).expect("a directory") {
            let path = entry.expect("an entry").path();
            let written = fs::metadata(&path)
                .and_then(|metadata| metadata.modified())
                .expect("a time");
            if path.is_dir() {
                directories.push(path);
            } else {
                files.insert(path.clone(), (fs::read(&path).expect("a file"), written));
            }
        }
    }
    files
}

/// The latest snapshot of the store, analysed under the default configuration.
pub fn load_latest(store: &SnapshotStore) -> Pinned {
    Analyst::new(AnalysisConfig::default(), 1)
        .expect("an analyst")
        .load_latest(store)
        .expect("the latest snapshot is read")
        .expect("the store holds a snapshot")
}

// ---------------------------------------------------------------------------------------
// The service in process
// ---------------------------------------------------------------------------------------

/// What the service answered.
#[derive(Debug)]
pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn text(&self) -> String {
        String::from_utf8(self.body.clone()).expect("a UTF-8 body")
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|error| panic!("not JSON ({error}): {}", self.text()))
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(name)
            .map(|value| value.to_str().expect("a header in ASCII"))
    }

    /// Holds the answer to the form of a problem document of this status.
    pub fn assert_problem(&self, status: u16) -> Value {
        assert_eq!(self.status.as_u16(), status, "{}", self.text());
        assert_eq!(
            self.header("content-type"),
            Some("application/problem+json")
        );
        let document = self.json();
        assert_eq!(document["status"], status);
        assert!(
            document["type"]
                .as_str()
                .is_some_and(|kind| kind.starts_with("urn:target:problem:"))
        );
        assert!(
            document["title"]
                .as_str()
                .is_some_and(|title| !title.is_empty())
        );
        assert!(document.get("data").is_none());
        document
    }
}

/// A request with these headers.
pub fn request(method: &str, uri: &str, headers: &[(&str, &str)]) -> Request<Body> {
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(Body::empty()).expect("a request")
}

/// Sends one request to the router.
pub async fn send(app: &Router, request: Request<Body>) -> Answer {
    let response = app
        .clone()
        .oneshot(request)
        .await
        .expect("the router answers");
    let (parts, body) = response.into_parts();
    let body = axum::body::to_bytes(body, usize::MAX)
        .await
        .expect("a body");
    Answer {
        status: parts.status,
        headers: parts.headers,
        body: body.to_vec(),
    }
}

pub async fn get(app: &Router, uri: &str) -> Answer {
    send(app, request("GET", uri, &[])).await
}

pub async fn get_with_token(app: &Router, uri: &str, token: &str) -> Answer {
    send(
        app,
        request("GET", uri, &[("authorization", &format!("Bearer {token}"))]),
    )
    .await
}

/// The log of a test: what the subscriber of the service writes, kept in memory.
#[derive(Clone, Default)]
pub struct LogBuffer(Arc<Mutex<Vec<u8>>>);

impl LogBuffer {
    /// Captures, at the most verbose level, the records written on this thread until the
    /// guard is dropped.
    pub fn capture() -> (Self, tracing::subscriber::DefaultGuard) {
        // While a process has one subscriber only, `tracing` decides whether a call site is
        // of interest from the thread that reaches it first: a test thread without a
        // subscriber would switch the site off for the thread that captures. A second
        // subscriber, which does nothing and lives as long as the process, makes `tracing`
        // ask every subscriber. The binary has one subscriber for the whole process and
        // needs none of this.
        static SECOND: OnceLock<tracing::Dispatch> = OnceLock::new();
        SECOND.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::new()));
        let buffer = Self::default();
        let guard = tracing::subscriber::set_default(subscriber(LogLevel::Trace, buffer.clone()));
        (buffer, guard)
    }

    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().expect("the log").clone()).expect("a UTF-8 log")
    }

    /// Every record: each line must be one JSON object.
    pub fn records(&self) -> Vec<Value> {
        records_of(&self.text())
    }
}

/// The records of a log text: each line must be one JSON object.
pub fn records_of(text: &str) -> Vec<Value> {
    text.lines()
        .map(|line| {
            let record: Value = serde_json::from_str(line)
                .unwrap_or_else(|error| panic!("not a JSON record ({error}): {line}"));
            assert!(record.is_object(), "{line}");
            record
        })
        .collect()
}

impl Write for LogBuffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the log").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'writer> MakeWriter<'writer> for LogBuffer {
    type Writer = Self;

    fn make_writer(&'writer self) -> Self::Writer {
        self.clone()
    }
}

// ---------------------------------------------------------------------------------------
// The service as a process
// ---------------------------------------------------------------------------------------

/// A running `target serve`. Dropping it kills it.
pub struct Service {
    child: Child,
    stderr: Arc<Mutex<String>>,
    pub address: SocketAddr,
}

/// The command `target serve` on a free loopback port, with a clean environment.
pub fn serve_command(data_dir: &Path, arguments: &[&str], environment: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_target"));
    command
        .arg("serve")
        .arg("--data-dir")
        .arg(data_dir)
        .args(arguments)
        .env_remove("TARGET_ALLOWED_ENVIRONMENTS")
        .env_remove("TARGET_API_TOKEN")
        .env_remove("TARGET_CATALOG_TOKEN")
        .env_remove("TARGET_CATALOG_URL")
        .env_remove("TARGET_DATA_DIR")
        .env_remove("TARGET_PROPOSALS_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in environment {
        command.env(name, value);
    }
    command
}

impl Service {
    /// Starts the service on a free loopback port and waits until it listens.
    pub fn start(data_dir: &Path, arguments: &[&str], environment: &[(&str, &str)]) -> Self {
        let mut all = vec!["--listen", "127.0.0.1:0"];
        all.extend_from_slice(arguments);
        let mut child = serve_command(data_dir, &all, environment)
            .spawn()
            .expect("the binary starts");
        let stderr = Arc::new(Mutex::new(String::new()));
        let pipe = child.stderr.take().expect("a pipe");
        {
            let stderr = Arc::clone(&stderr);
            thread::spawn(move || {
                for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                    let mut text = stderr.lock().expect("the log");
                    text.push_str(&line);
                    text.push('\n');
                }
            });
        }
        let mut service = Self {
            child,
            stderr,
            address: SocketAddr::from(([127, 0, 0, 1], 0)),
        };
        let listening =
            service.wait_for_record("listening", |record| record["message"] == "listening");
        service.address = listening["address"]
            .as_str()
            .and_then(|address| address.parse().ok())
            .expect("the address the service listens on");
        service
    }

    /// Everything the service wrote on standard error so far.
    pub fn log(&self) -> String {
        self.stderr.lock().expect("the log").clone()
    }

    /// Waits until a record of the log satisfies `wanted`, and gives it.
    pub fn wait_for_record(&mut self, what: &str, wanted: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let log = self.log();
            let complete = log.rfind('\n').map_or("", |end| &log[..end]);
            if let Some(record) = records_of(complete)
                .into_iter()
                .find(|record| wanted(record))
            {
                return record;
            }
            if let Some(status) = self.child.try_wait().expect("the process is watched") {
                panic!(
                    "the service ended ({status}) before `{what}`:\n{}",
                    self.log()
                );
            }
            assert!(
                Instant::now() < deadline,
                "no `{what}` in time:\n{}",
                self.log()
            );
            sleep(Duration::from_millis(10));
        }
    }

    /// Waits until `/readyz` answers this status.
    pub fn wait_for_readiness(&self, status: u16) {
        let deadline = Instant::now() + PATIENCE;
        while self.get("/readyz", &[]).status != status {
            assert!(
                Instant::now() < deadline,
                "`/readyz` never answered {status}:\n{}",
                self.log()
            );
            sleep(Duration::from_millis(10));
        }
    }

    /// Sends `GET <path>` with these headers and reads the whole answer.
    pub fn get(&self, path: &str, headers: &[(&str, &str)]) -> WireAnswer {
        self.send("GET", path, headers)
    }

    pub fn send(&self, method: &str, path: &str, headers: &[(&str, &str)]) -> WireAnswer {
        let mut head = format!("{method} {path} HTTP/1.1\r\nHost: target\r\nConnection: close\r\n");
        for (name, value) in headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        self.send_raw(head.as_bytes())
    }

    /// Sends these bytes and reads the whole answer.
    pub fn send_raw(&self, bytes: &[u8]) -> WireAnswer {
        let mut stream = TcpStream::connect(self.address).expect("the service accepts");
        stream.set_read_timeout(Some(PATIENCE)).expect("a timeout");
        // An answer may come, and the connection close, before everything is written.
        let _ = stream.write_all(bytes);
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        WireAnswer::parse(&String::from_utf8_lossy(&answer))
    }

    /// Sends a signal to the service: `TERM` or `INT`.
    pub fn signal(&self, signal: &str) {
        let status = Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(self.child.id().to_string())
            .status()
            .expect("kill runs");
        assert!(status.success());
    }

    /// Waits for the service to end, and gives its exit status and its whole log.
    pub fn wait(mut self) -> (ExitStatus, String) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(status) = self.child.try_wait().expect("the process is watched") {
                // The reader thread ends with the pipe: give it the last lines.
                sleep(Duration::from_millis(50));
                return (status, self.log());
            }
            assert!(
                Instant::now() < deadline,
                "the service did not end:\n{}",
                self.log()
            );
            sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// An answer read from the wire.
#[derive(Debug)]
pub struct WireAnswer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// The whole answer, head included.
    pub raw: String,
}

impl WireAnswer {
    fn parse(raw: &str) -> Self {
        let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((raw, ""));
        let mut lines = head.lines();
        let status = lines
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|status| status.parse().ok())
            .unwrap_or(0);
        let headers = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.trim().to_lowercase(), value.trim().to_owned()))
            .collect();
        Self {
            status,
            headers,
            body: body.to_owned(),
            raw: raw.to_owned(),
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

// ---------------------------------------------------------------------------------------
// The data endpoints: a service on fixtures, and the command beside it
// ---------------------------------------------------------------------------------------

/// The service in process on a data directory of its own, with the routes it ships.
pub struct Served {
    pub dir: TempDir,
    pub state: target_cli::serve::state::AppState,
    pub app: Router,
    /// The ids of the snapshots ingested, in the order they were.
    pub ids: Vec<SnapshotId>,
}

impl Served {
    /// A service on an empty data directory, under these settings; the store is set here.
    pub fn with(mut settings: target_cli::serve::state::Settings) -> Self {
        let dir = TempDir::new();
        settings.store = Some(dir.store());
        let state = target_cli::serve::state::AppState::with(settings);
        let app = target_cli::serve::app(state.clone());
        Self {
            dir,
            state,
            app,
            ids: Vec::new(),
        }
    }

    /// A service that ingested these fixtures one after the other, each served in turn: the
    /// last is the one served, the one before it is still held.
    pub fn fixtures(names: &[&str]) -> Self {
        let mut served = Self::with(target_cli::serve::state::Settings::default());
        for name in names {
            served.ingest(&fixture_dir(name));
        }
        served
    }

    /// The same, reading the stored proposals of `directory` and exporting for the environments
    /// `allowed`.
    pub fn storing(names: &[&str], directory: &Path, allowed: &[&str]) -> Self {
        let mut served = Self::with(target_cli::serve::state::Settings {
            proposals_dir: Some(directory.to_path_buf()),
            export: ExportConfiguration {
                allowed_environments: allowed.iter().map(|&name| name.to_owned()).collect(),
            },
            ..Default::default()
        });
        for name in names {
            served.ingest(&fixture_dir(name));
        }
        served
    }

    /// Ingests the entity file of `source`, one second after the ingest before, and serves
    /// its snapshot.
    pub fn ingest(&mut self, source: &Path) -> SnapshotId {
        let request = IngestRequest {
            source: Source::File(source.to_path_buf()),
            data_dir: self.dir.data_dir(),
            retention: 30,
            fetch: FetchOptions::default(),
        };
        let seconds = self.ids.len() as u64 + 1;
        let clock = FixedClock(Timestamp::from_unix_millis(seconds * 1000).expect("a time"));
        let id = ingest(&request, None, &clock).expect("an ingest").id;
        self.state.promote(load_latest(&self.dir.store()));
        self.ids.push(id.clone());
        id
    }

    /// Writes `yaml` as the entity file of a directory of its own, and gives the directory.
    pub fn source(&self, name: &str, yaml: &str) -> PathBuf {
        let source = self.dir.0.join(name);
        fs::create_dir_all(&source).expect("a directory");
        fs::write(source.join("entities.yaml"), yaml).expect("an entity file");
        source
    }

    pub async fn get(&self, uri: &str) -> Answer {
        get(&self.app, uri).await
    }

    /// The body of a `200`, as JSON.
    pub async fn json(&self, uri: &str) -> Value {
        let answer = self.get(uri).await;
        assert_eq!(answer.status, 200, "{uri}: {}", answer.text());
        assert_eq!(answer.header("content-type"), Some("application/json"));
        answer.json()
    }

    /// The standard output of `target <arguments> --data-dir <the data directory>`, which
    /// must succeed.
    pub fn command(&self, arguments: &[&str]) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_target"))
            .args(arguments)
            .arg("--data-dir")
            .arg(self.dir.data_dir())
            .env_remove("TARGET_ALLOWED_ENVIRONMENTS")
            .env_remove("TARGET_API_TOKEN")
            .env_remove("TARGET_APP_BASE_URL")
            .env_remove("TARGET_CATALOG_TOKEN")
            .env_remove("TARGET_CATALOG_URL")
            .env_remove("TARGET_DATA_DIR")
            .env_remove("TARGET_PROPOSALS_DIR")
            .output()
            .expect("the binary runs");
        assert!(
            output.status.success(),
            "{arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("a UTF-8 output")
    }
}

/// A query value, percent-encoded: everything but ASCII letters, digits, `-`, `.`, `_`
/// and `~`.
pub fn encoded(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// A JSON text without the whitespace between its tokens: what `serde_json` writes compact
/// for a document it wrote pretty. The bytes inside strings are kept.
pub fn compact(json: &str) -> String {
    let mut text = String::with_capacity(json.len());
    let (mut in_string, mut escaped) = (false, false);
    for character in json.chars() {
        if in_string {
            text.push(character);
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                in_string = false;
            }
        } else if character == '"' {
            in_string = true;
            text.push(character);
        } else if !character.is_whitespace() {
            text.push(character);
        }
    }
    text
}

/// Holds an HTTP body and the JSON output of the matching command to be one document: the
/// same members with the same values in the same order, `snapshot.lastSeenAt` apart, which
/// only the service writes and which is taken out of the body here. Every `lastSeenAt` of
/// the body must be `last_seen`.
pub fn assert_one_document(body: &str, command_output: &str, last_seen: &str) {
    let member = format!(r#""lastSeenAt":"{last_seen}","#);
    assert!(body.contains(&member), "no `{member}` in {body}");
    let without = body.replace(&member, "");
    assert!(!without.contains("lastSeenAt"), "{without}");
    assert!(!command_output.contains("lastSeenAt"));
    assert_eq!(without, compact(command_output));
}
