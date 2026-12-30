//! Test only: the mock catalog of the integration tests (`tests/common`), as a program. It is
//! the stand-in catalog of the deployment smoke test (`scripts/smoke.sh`, `deploy/smoke/`):
//! a pod of the kind cluster has no Backstage to read, so `target serve` reads this instead.
//! It is never part of the `target` binary or of its image.
//!
//! ```text
//! cargo run --locked -p target-cli --example mock_catalog -- --listen ADDRESS:PORT --entities FILE
//! ```
//!
//! It answers `GET /api/catalog/entities/by-query` with the entities of one file of entity
//! YAML (a fixture's `entities.yaml`), 500 to a page. With the environment variable
//! `TARGET_CATALOG_TOKEN` set and not empty, a request must carry that token or is answered
//! `401`. It runs until it is killed.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;

#[path = "../tests/common/mod.rs"]
mod common;

use common::{MockCatalog, MockConfig, entities_of};

const USAGE: &str = "usage: mock_catalog --listen ADDRESS:PORT --entities FILE";

fn main() -> ExitCode {
    let mut listen: Option<SocketAddr> = None;
    let mut entities: Option<PathBuf> = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let value = arguments.next();
        match (argument.as_str(), value) {
            ("--listen", Some(value)) => listen = value.parse().ok(),
            ("--entities", Some(value)) => entities = Some(PathBuf::from(value)),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(listen), Some(entities)) = (listen, entities) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };

    let served = entities_of(&entities);
    let count = served.len();
    let mut config = MockConfig::serving(served).page_size(500);
    let token = std::env::var("TARGET_CATALOG_TOKEN").unwrap_or_default();
    if !token.is_empty() {
        config = config.token(&token);
    }
    let _catalog = MockCatalog::start_on(listen, config);
    eprintln!(
        "mock catalog (test only): {count} entities of {} on {listen}",
        entities.display()
    );
    loop {
        thread::park();
    }
}
