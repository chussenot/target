//! Test only: the mock catalog of the integration tests (`tests/common`), as a program. It is
//! the stand-in catalog of the deployment smoke test (`scripts/smoke.sh`, `deploy/smoke/`):
//! a pod of the kind cluster has no Backstage to read, so `target serve` reads this instead.
//! It is never part of the `target` binary or of its image.
//!
//! ```text
//! cargo run --locked -p target-cli --example mock_catalog -- \
//!     --listen ADDRESS:PORT --entities FILE [--page-size N]
//! ```
//!
//! It answers `GET /api/catalog/entities/by-query` with the entities of one file of entity
//! YAML (a fixture's `entities.yaml`), `N` to a page at most whatever `limit` a request
//! asks, 500 without `--page-size`. A page smaller than the catalog is how the demo
//! (`scripts/demo.sh`) shows an ingest that follows cursors: the client has no page-size
//! setting of its own. With the environment variable `TARGET_CATALOG_TOKEN` set and not
//! empty, a request must carry that token or is answered `401`. It runs until it is killed.
//!
//! On standard error it writes one line when it listens, with the address it bound (port 0
//! asks the system for a free one), then one line per request received, in order:
//!
//! ```text
//! mock catalog (test only): 21 entities of FILE on http://127.0.0.1:40123, 3 to a page
//! request 0: GET /api/catalog/entities/by-query first page
//! request 1: GET /api/catalog/entities/by-query cursor
//! ```
//!
//! A line never holds a header, a token, a cursor or an entity.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

#[path = "../tests/common/mod.rs"]
mod common;

use common::{MockCatalog, MockConfig, entities_of};

const USAGE: &str =
    "usage: mock_catalog --listen ADDRESS:PORT --entities FILE [--page-size N, at least 1]";

/// The most items of a page without `--page-size`: the `limit` the catalog client asks.
const DEFAULT_PAGE_SIZE: usize = 500;

fn main() -> ExitCode {
    let mut listen: Option<SocketAddr> = None;
    let mut entities: Option<PathBuf> = None;
    let mut page_size = Some(DEFAULT_PAGE_SIZE);
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let value = arguments.next();
        match (argument.as_str(), value) {
            ("--listen", Some(value)) => listen = value.parse().ok(),
            ("--entities", Some(value)) => entities = Some(PathBuf::from(value)),
            ("--page-size", Some(value)) => {
                page_size = value.parse().ok().filter(|&size: &usize| size > 0);
            }
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(listen), Some(entities), Some(page_size)) = (listen, entities, page_size) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };

    let served = entities_of(&entities);
    let count = served.len();
    let mut config = MockConfig::serving(served).page_size(page_size);
    let token = std::env::var("TARGET_CATALOG_TOKEN").unwrap_or_default();
    if !token.is_empty() {
        config = config.token(&token);
    }
    let catalog = MockCatalog::start_on(listen, config);
    eprintln!(
        "mock catalog (test only): {count} entities of {} on {}, {page_size} to a page",
        entities.display(),
        catalog.url()
    );
    // The requests, as they come: what a reader of the log needs to count pages.
    let mut logged = 0;
    loop {
        let requests = catalog.requests();
        for (index, request) in requests.iter().enumerate().skip(logged) {
            let page = if request.param("cursor").is_some() {
                "cursor"
            } else {
                "first page"
            };
            eprintln!(
                "request {index}: {} {} {page}",
                request.method, request.path
            );
        }
        logged = requests.len();
        thread::sleep(Duration::from_millis(20));
    }
}
