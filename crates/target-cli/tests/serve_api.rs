//! `target serve`: the scenarios of spec `http-api` that the snapshot listing, the coverage,
//! the targets and the dossier endpoints answer for, one test per scenario, named after it.
//! The service runs in process, with the routes it ships, on a data directory of fixtures;
//! where a scenario compares with a command, the binary runs on the same data directory.
//!
//! | Requirement | Tests |
//! |---|---|
//! | Read-only GET endpoint set | `entity_ref_passed_as_a_query_parameter`, `write_method_refused` |
//! | Response envelope | `envelope_states_what_was_excluded`, `same_envelope_across_endpoints` |
//! | Snapshot pinning | `pinned_view_survives_one_refresh`, `unknown_snapshot_id` |
//! | Cursor pagination bound to a snapshot | `paging_through_the_large_fixture`, `default_limit`, `cursor_of_an_evicted_snapshot`, `limit_above_the_maximum`, and `a_cursor_that_was_edited_or_belongs_to_another_list_is_refused`, `a_cursor_keeps_its_snapshot_across_a_refresh` |
//! | Target sorting with deterministic ties | `ties_ordered_by_entity_ref`, `unknown_sort_dimension`, `repeated_request_is_byte_identical` |
//! | Target facet filters | `filter_does_not_change_values`, `filter_matching_nothing`, and `filters_combine_conjunctively_and_q_reads_names_and_titles` |
//! | Targets page and facets | `small_page_of_the_large_fixture`, `facets_count_the_whole_snapshot`, `group_members_are_sampled`, and `a_page_holds_the_groups_of_its_rows_only` |
//! | Snapshot list endpoint | `two_stored_snapshots` |
//! | Dossier in Markdown over HTTP | `markdown_dossier_of_the_shared_database`, `unknown_format` |
//! | Dossier lists bounded over HTTP | `hub_dossier_of_the_large_fixture`, `list_limit_chosen`, `list_limit_outside_its_range`, and `the_list_limit_of_a_markdown_dossier_is_the_one_of_the_command` |
//! | CLI JSON and HTTP bodies are one document | `targets_of_the_diamond`, `dossier_of_the_bridge`, and `coverage_of_the_diamond` |
//! | Problem JSON errors | `unknown_entity_ref` |
//!
//! The what-if half of "Dossier and what-if of the bridge", and every scenario of the
//! graph, what-if and diff endpoints, are in `serve_graph.rs`. The scenarios that name
//! `generated-large` run on the generated catalog at 1,200 entities, which keeps `mise run
//! check` fast: they hold invariants, never values. "Small page of the large fixture" holds
//! its bound there scaled to the size, and at the full size behind `--ignored`. "Hub dossier
//! of the large fixture" holds there that every counted list is cut and every count exact;
//! its bound of 200 kB says something only at the full size, behind `--ignored` too:
//!
//! ```sh
//! cargo test --release -p target-cli --test serve_api -- --ignored
//! ```

mod serve_support;

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde_json::Value;
use target_cli::serve::state::Settings;
use target_core::dossier::DossierOptions;
use target_core::dto::targets::{SAMPLE_SIZE, TargetsPage, TargetsPageReport, TargetsReport};
use target_fixtures::generated_large::{Spec, generate};

use serve_support::{Served, assert_one_document, encoded, request, send};

/// The size the scenarios of `generated-large` run at.
const LARGE_ENTITIES: usize = 1_200;

/// The last-seen time of the first ingest of a [`Served`].
const FIRST_SEEN: &str = "1970-01-01T00:00:01.000Z";

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// The service on a generated catalog of `entities` entities.
fn generated(entities: usize) -> Served {
    let mut served = Served::with(Settings::default());
    let catalog = generate(&Spec::sized(entities)).expect("a catalog");
    let source = served.source("generated-large", &catalog.to_yaml());
    served.ingest(&source);
    served
}

/// The service on the generated catalog, shared by the tests that only read it.
fn large() -> &'static Served {
    static LARGE: OnceLock<Served> = OnceLock::new();
    LARGE.get_or_init(|| generated(LARGE_ENTITIES))
}

/// The ids of the groups that the labels of the rows of `page` name.
fn cited_groups(page: &Value) -> BTreeSet<String> {
    page["data"]["targets"]
        .as_array()
        .expect("the targets")
        .iter()
        .flat_map(|target| target["labels"].as_array().expect("labels"))
        .filter_map(|label| {
            let evidence = &label["evidence"];
            evidence["group"].as_str().or(evidence["island"].as_str())
        })
        .map(str::to_owned)
        .collect()
}

/// The ids of `data.groups`, each group holding its size and no more members than a sample.
fn page_groups(page: &Value) -> BTreeSet<String> {
    page["data"]["groups"]
        .as_array()
        .expect("the groups")
        .iter()
        .map(|group| {
            for list in ["members", "excludedTypeMembers"] {
                let sample = group[list]["sample"].as_array().expect("a sample");
                let total = group[list]["total"].as_u64().expect("a total");
                assert!(sample.len() <= SAMPLE_SIZE, "{group}");
                assert!(total >= sample.len() as u64, "{group}");
            }
            assert_eq!(group["members"]["total"], group["size"], "{group}");
            group["id"].as_str().expect("an id").to_owned()
        })
        .collect()
}

/// The most bytes of a page of five rows at 10,000 entities (bead `tgt-4.7`).
const SMALL_PAGE_BYTES: usize = 100_000;

/// "Small page of the large fixture" on `served`, a generated catalog of `entities`
/// entities: the bytes of the body, and of the body without its rows.
///
/// The rows of a page do not grow with the catalog; the facets do, with its systems and
/// owners. So the bound is held twice: on the whole body, and, scaled to the size of the
/// catalog, on everything but the rows.
async fn check_small_page(served: &Served, entities: usize) -> (usize, usize) {
    let answer = served.get("/api/v1/targets?limit=5").await;
    assert_eq!(answer.status, 200);
    let page = answer.json();
    let body = answer.body.len();
    let rows = serde_json::to_string(&page["data"]["targets"])
        .expect("rows")
        .len();
    assert_eq!(refs(&page).len(), 5);
    assert!(body < SMALL_PAGE_BYTES, "{body} bytes");
    let beside_rows = body - rows;
    let scaled = SMALL_PAGE_BYTES * entities / Spec::large().entities;
    assert!(
        beside_rows < scaled,
        "{beside_rows} bytes beside the rows at {entities} entities, over {scaled}"
    );

    assert!(page["data"].get("edges").is_none());
    // The groups of the page are the ones its five rows cite: every one, and no other.
    let cited = cited_groups(&page);
    assert!(
        !cited.is_empty(),
        "the first rows of the catalog cite a group"
    );
    assert_eq!(page_groups(&page), cited);
    (body, beside_rows)
}

fn refs(document: &Value) -> Vec<String> {
    document["data"]["targets"]
        .as_array()
        .expect("the targets")
        .iter()
        .map(|target| target["ref"].as_str().expect("a ref").to_owned())
        .collect()
}

/// Every page of `uri`, which must not hold a cursor, followed to the end.
async fn pages(served: &Served, uri: &str) -> Vec<Value> {
    let mut pages = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let page = match &cursor {
            None => served.json(uri).await,
            Some(cursor) => {
                let separator = if uri.contains('?') { '&' } else { '?' };
                served
                    .json(&format!("{uri}{separator}cursor={cursor}"))
                    .await
            }
        };
        cursor = page["data"]["nextCursor"].as_str().map(str::to_owned);
        pages.push(page);
        if cursor.is_none() {
            return pages;
        }
        assert!(pages.len() < 10_000, "the cursors never end");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Read-only GET endpoint set
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn entity_ref_passed_as_a_query_parameter() {
    let served = Served::fixtures(&["linear-chain"]);
    let entity = "component:default/b";
    let uri = format!("/api/v1/dossier?ref={}", encoded(entity));
    assert!(uri.contains("component%3Adefault%2Fb"), "{uri}");
    let dossier = served.json(&uri).await;
    assert_eq!(dossier["target"]["ref"], entity);
    assert_eq!(dossier["target"]["name"], "b");
    // The same ref with its `:` and `/` as they are: both are legal in a query.
    let plain = served.json(&format!("/api/v1/dossier?ref={entity}")).await;
    assert_eq!(plain, dossier);
    // Never as a path segment.
    for path in [
        format!("/api/v1/dossier/{}", encoded(entity)),
        format!("/api/v1/targets/{}/dossier", encoded(entity)),
        format!("/api/v1/targets/{entity}/dossier"),
    ] {
        served.get(&path).await.assert_problem(404);
    }
}

#[tokio::test]
async fn write_method_refused() {
    let served = Served::fixtures(&["star"]);
    let before = served.get("/api/v1/snapshots").await;
    assert_eq!(before.status, 200);
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        for path in [
            "/api/v1/whatif",
            "/api/v1/whatif?remove=resource:default/h",
            "/api/v1/targets",
            "/api/v1/snapshots",
        ] {
            let answer = send(&served.app, request(method, path, &[])).await;
            answer.assert_problem(405);
            assert_eq!(answer.header("allow"), Some("GET"));
        }
    }
    let after = served.get("/api/v1/snapshots").await;
    assert_eq!(after.body, before.body);
}

// ---------------------------------------------------------------------------------------
// Requirement: Response envelope
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn envelope_states_what_was_excluded() {
    let served = Served::fixtures(&["library-pass-through"]);
    let document = served.json("/api/v1/targets").await;
    let analysis = &document["analysis"];
    assert_eq!(analysis["excludedTypes"], serde_json::json!(["library"]));
    assert!(
        analysis["excludedCounts"]["library"]
            .as_u64()
            .expect("a count")
            >= 1
    );
    assert_eq!(analysis["thresholds"]["topPercent"], 5);
    let snapshot = &document["snapshot"];
    assert_eq!(snapshot["id"], served.ids[0].as_str());
    assert_eq!(snapshot["firstIngestedAt"], FIRST_SEEN);
    assert_eq!(snapshot["lastSeenAt"], FIRST_SEEN);
    assert_eq!(snapshot["toolVersion"], target_core::TOOL_VERSION);
    assert!(document["data"].is_object());
}

/// The scenario names `coverage`, `targets` and `graph/overview`: the third is held in
/// `serve_graph.rs`, with every other endpoint that carries the envelope.
#[tokio::test]
async fn same_envelope_across_endpoints() {
    let served = Served::fixtures(&["diamond"]);
    let coverage = served.json("/api/v1/coverage").await;
    let targets = served.json("/api/v1/targets").await;
    let snapshots = served.json("/api/v1/snapshots").await;
    for other in [&targets, &snapshots] {
        assert_eq!(other["snapshot"], coverage["snapshot"]);
        assert_eq!(other["analysis"], coverage["analysis"]);
        assert_eq!(other["toolVersion"], coverage["toolVersion"]);
    }
    let members: BTreeSet<&str> = coverage["analysis"]
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        members,
        BTreeSet::from([
            "excludedCounts",
            "excludedTypes",
            "platformEntities",
            "thresholds"
        ])
    );
    // The dossier is the document of the command, which states the same snapshot.
    let dossier = served.json("/api/v1/dossier?ref=component:default/a").await;
    assert_eq!(dossier["snapshot"], coverage["snapshot"]);
    for member in [
        "excludedTypes",
        "excludedCounts",
        "thresholds",
        "platformEntities",
    ] {
        assert_eq!(dossier["analysis"][member], coverage["analysis"][member]);
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot pinning
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn pinned_view_survives_one_refresh() {
    let served = Served::fixtures(&["star", "cycle"]);
    let (a, b) = (served.ids[0].as_str(), served.ids[1].as_str());
    for endpoint in ["targets", "coverage", "snapshots"] {
        let pinned = served
            .json(&format!("/api/v1/{endpoint}?snapshot={a}"))
            .await;
        assert_eq!(pinned["snapshot"]["id"], a);
        let unpinned = served.json(&format!("/api/v1/{endpoint}")).await;
        assert_eq!(unpinned["snapshot"]["id"], b);
    }
    let pinned = served.json(&format!("/api/v1/targets?snapshot={a}")).await;
    assert!(refs(&pinned).contains(&"resource:default/h".to_owned()));
    let dossier = served
        .json(&format!(
            "/api/v1/dossier?ref=resource:default/h&snapshot={a}"
        ))
        .await;
    assert_eq!(dossier["snapshot"]["id"], a);
    // The hub of the star is not in the cycle.
    served
        .get("/api/v1/dossier?ref=resource:default/h")
        .await
        .assert_problem(404);
}

#[tokio::test]
async fn unknown_snapshot_id() {
    let served = Served::fixtures(&["star"]);
    let never = "ab".repeat(32);
    for endpoint in [
        "coverage",
        "targets",
        "snapshots",
        "dossier?ref=resource:default/h",
    ] {
        let separator = if endpoint.contains('?') { '&' } else { '?' };
        let document = served
            .get(&format!("/api/v1/{endpoint}{separator}snapshot={never}"))
            .await
            .assert_problem(404);
        assert_eq!(document["type"], "urn:target:problem:snapshot-not-held");
        assert!(!document.to_string().contains(&never));
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Cursor pagination bound to a snapshot
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn paging_through_the_large_fixture() {
    let served = large();
    let by_500 = pages(served, "/api/v1/targets?limit=500").await;
    let by_50 = pages(served, "/api/v1/targets?limit=50").await;
    assert!(by_500.len() > 1 && by_50.len() > by_500.len());

    let all = |pages: &[Value], limit: usize| {
        let mut all = Vec::new();
        for (position, page) in pages.iter().enumerate() {
            let page_refs = refs(page);
            assert!(page_refs.len() <= limit);
            // Every page but the last is full.
            assert!(position + 1 == pages.len() || page_refs.len() == limit);
            assert_eq!(page["snapshot"]["id"], served.ids[0].as_str());
            assert_eq!(page["data"]["matched"], pages[0]["data"]["matched"]);
            all.extend(page_refs);
        }
        all
    };
    let (large_pages, small_pages) = (all(&by_500, 500), all(&by_50, 50));
    assert_eq!(
        large_pages, small_pages,
        "the same order whatever the limit"
    );
    let matched = by_500[0]["data"]["matched"].as_u64().expect("a count");
    assert_eq!(large_pages.len() as u64, matched);
    assert_eq!(
        matched,
        by_500[0]["data"]["total"].as_u64().expect("a count")
    );
    let once: BTreeSet<&String> = large_pages.iter().collect();
    assert_eq!(once.len(), large_pages.len(), "each target once");

    // In the requested order: by blast radius, the greatest first, ties by ref.
    let rows: Vec<(u64, String)> = by_500
        .iter()
        .flat_map(|page| page["data"]["targets"].as_array().expect("targets").clone())
        .map(|target| {
            (
                target["blastRadius"]["count"].as_u64().expect("a count"),
                target["ref"].as_str().expect("a ref").to_owned(),
            )
        })
        .collect();
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].0 > pair[1].0 || (pair[0].0 == pair[1].0 && pair[0].1 < pair[1].1))
    );
}

#[tokio::test]
async fn default_limit() {
    let page = large().json("/api/v1/targets").await;
    assert_eq!(refs(&page).len(), 50);
    let cursor = page["data"]["nextCursor"].as_str().expect("a next cursor");
    // Opaque: one word, and nothing of the snapshot id can be read in it.
    assert!(cursor.bytes().all(|byte| byte.is_ascii_alphanumeric()));
    assert!(!cursor.contains(large().ids[0].as_str()));
    let explicit = large().json("/api/v1/targets?limit=50").await;
    assert_eq!(explicit, page);
}

#[tokio::test]
async fn cursor_of_an_evicted_snapshot() {
    let mut served = Served::fixtures(&["star"]);
    let first = served.json("/api/v1/targets?limit=2").await;
    let cursor = first["data"]["nextCursor"]
        .as_str()
        .expect("a cursor")
        .to_owned();
    let uri = format!("/api/v1/targets?limit=2&cursor={cursor}");

    // One refresh: the snapshot of the cursor is the previous one, still held.
    served.ingest(&serve_support::fixture_dir("cycle"));
    let second = served.json(&uri).await;
    assert_eq!(second["snapshot"]["id"], served.ids[0].as_str());

    // Two refreshes: it is no longer held.
    served.ingest(&serve_support::fixture_dir("diamond"));
    let document = served.get(&uri).await.assert_problem(410);
    assert_eq!(document["type"], "urn:target:problem:cursor-gone");
    // The same with the snapshot named beside the cursor.
    served
        .get(&format!("{uri}&snapshot={}", served.ids[0]))
        .await
        .assert_problem(410);
}

#[tokio::test]
async fn limit_above_the_maximum() {
    let served = Served::fixtures(&["star"]);
    for limit in [
        "501",
        "0",
        "-1",
        "ten",
        "",
        "1e2",
        "99999999999999999999999",
    ] {
        let document = served
            .get(&format!("/api/v1/targets?limit={limit}"))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], "limit");
        assert!(
            document["detail"]
                .as_str()
                .expect("a detail")
                .contains("limit")
        );
    }
    assert_eq!(served.get("/api/v1/targets?limit=500").await.status, 200);
    assert_eq!(served.get("/api/v1/targets?limit=1").await.status, 200);
}

#[tokio::test]
async fn a_cursor_that_was_edited_or_belongs_to_another_list_is_refused() {
    let served = Served::fixtures(&["star"]);
    let first = served.json("/api/v1/targets?limit=2").await;
    let cursor = first["data"]["nextCursor"]
        .as_str()
        .expect("a cursor")
        .to_owned();

    let mut edited = cursor.clone().into_bytes();
    let last = edited.len() - 1;
    edited[last] = if edited[last] == b'0' { b'1' } else { b'0' };
    let edited = String::from_utf8(edited).expect("ASCII");
    let short = &cursor[..cursor.len() - 2];
    let id = served.ids[0].to_string();
    for bad in [
        edited.as_str(),
        short,
        "abc",
        "",
        "%00",
        id.as_str(),
        "..%2F..%2Fetc%2Fpasswd",
    ] {
        let document = served
            .get(&format!("/api/v1/targets?limit=2&cursor={bad}"))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], "cursor", "{bad}");
    }
    // A cursor of one list is not a cursor of another: another order, another filter.
    for other in ["sort=fan-in", "kind=component", "q=s"] {
        let document = served
            .get(&format!("/api/v1/targets?limit=2&{other}&cursor={cursor}"))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], "cursor", "{other}");
    }
    // Nor of another snapshot than the one the request pins.
    served
        .get(&format!(
            "/api/v1/targets?limit=2&cursor={cursor}&snapshot={}",
            "ab".repeat(32)
        ))
        .await
        .assert_problem(400);
    // The limit may change from one page to the next.
    let rest = served
        .json(&format!("/api/v1/targets?limit=500&cursor={cursor}"))
        .await;
    assert!(rest["data"].get("nextCursor").is_none());
    let whole = served.json("/api/v1/targets").await;
    assert_eq!([refs(&first), refs(&rest)].concat(), refs(&whole));
}

#[tokio::test]
async fn a_cursor_keeps_its_snapshot_across_a_refresh() {
    let mut served = Served::fixtures(&["star"]);
    let whole = refs(&served.json("/api/v1/targets").await);
    let first = served.json("/api/v1/targets?limit=3").await;
    served.ingest(&serve_support::fixture_dir("cycle"));
    let cursor = first["data"]["nextCursor"].as_str().expect("a cursor");
    let rest = served
        .json(&format!("/api/v1/targets?limit=500&cursor={cursor}"))
        .await;
    assert_eq!(rest["snapshot"]["id"], served.ids[0].as_str());
    assert_eq!([refs(&first), refs(&rest)].concat(), whole);
}

// ---------------------------------------------------------------------------------------
// Requirement: Target sorting with deterministic ties
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn ties_ordered_by_entity_ref() {
    let served = Served::fixtures(&["star"]);
    let rows = |document: &Value| -> Vec<(u64, String)> {
        document["data"]["targets"]
            .as_array()
            .expect("targets")
            .iter()
            .map(|target| {
                (
                    target["blastRadius"]["count"].as_u64().expect("a count"),
                    target["ref"].as_str().expect("a ref").to_owned(),
                )
            })
            .collect()
    };
    let leaves: Vec<String> = (1..=5)
        .map(|leaf| format!("component:default/s{leaf}"))
        .collect();
    let leaves_of = |rows: &[(u64, String)]| -> Vec<String> {
        rows.iter()
            .map(|(_, entity)| entity.clone())
            .filter(|entity| leaves.contains(entity))
            .collect()
    };

    let descending = rows(&served.json("/api/v1/targets?sort=-blast-radius").await);
    assert_eq!(descending[0].1, "resource:default/h", "the hub first");
    assert_eq!(leaves_of(&descending), leaves);
    assert!(
        descending
            .windows(2)
            .all(|pair| pair[0].0 > pair[1].0 || (pair[0].0 == pair[1].0 && pair[0].1 < pair[1].1))
    );
    // The default is the same order.
    assert_eq!(rows(&served.json("/api/v1/targets").await), descending);

    // Ascending: the hub last, and the leaves still in ascending ref order.
    let ascending = rows(&served.json("/api/v1/targets?sort=blast-radius").await);
    assert_eq!(ascending.last().expect("a row").1, "resource:default/h");
    assert_eq!(leaves_of(&ascending), leaves);
    assert!(
        ascending
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0 || (pair[0].0 == pair[1].0 && pair[0].1 < pair[1].1))
    );
}

#[tokio::test]
async fn unknown_sort_dimension() {
    let served = Served::fixtures(&["star"]);
    for sort in ["score", "-score", "", "-", "--blast-radius", "Blast-Radius"] {
        let document = served
            .get(&format!("/api/v1/targets?sort={sort}"))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], "sort", "{sort}");
        assert!(
            document["detail"]
                .as_str()
                .expect("a detail")
                .contains("`sort`")
        );
    }
    // Every dimension the detail names is accepted, in both directions.
    for dimension in [
        "blast-radius",
        "exposure",
        "fan-in",
        "fan-out",
        "depth-above",
        "depth-below",
        "betweenness",
        "dependent-systems",
        "dependent-owners",
    ] {
        for direction in ["", "-"] {
            let document = served
                .json(&format!("/api/v1/targets?sort={direction}{dimension}"))
                .await;
            assert_eq!(document["data"]["query"]["sort"], dimension);
            assert_eq!(document["data"]["query"]["descending"], direction == "-");
        }
    }
}

#[tokio::test]
async fn repeated_request_is_byte_identical() {
    let served = Served::fixtures(&["multi-path"]);
    for uri in [
        "/api/v1/targets?sort=-betweenness",
        "/api/v1/targets?sort=fan-in&kind=component&limit=2",
        "/api/v1/coverage",
        "/api/v1/dossier?ref=component:default/m",
        "/api/v1/dossier?ref=component:default/m&format=md",
        "/api/v1/snapshots",
    ] {
        let (first, second) = (served.get(uri).await, served.get(uri).await);
        assert_eq!(first.status, 200, "{uri}");
        assert_eq!(first.body, second.body, "{uri}");
    }
}

// ---------------------------------------------------------------------------------------
// Requirement: Target facet filters
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn filter_does_not_change_values() {
    let served = Served::fixtures(&["shared-database"]);
    let filtered = served.json("/api/v1/targets?kind=resource").await;
    let whole = served.json("/api/v1/targets").await;
    let database = |document: &Value| -> Value {
        document["data"]["targets"]
            .as_array()
            .expect("targets")
            .iter()
            .find(|target| target["ref"] == "resource:default/db")
            .expect("the shared database")
            .clone()
    };
    assert_eq!(database(&filtered), database(&whole));
    assert!(
        database(&whole)["blastRadius"]["count"]
            .as_u64()
            .expect("a count")
            > 0
    );
    let rows = filtered["data"]["targets"].as_array().expect("targets");
    assert!(!rows.is_empty() && rows.iter().all(|target| target["kind"] == "resource"));
    assert_eq!(filtered["data"]["matched"], rows.len());
    for member in ["populations", "total", "labelCounts", "excludedNodes"] {
        assert_eq!(filtered["data"][member], whole["data"][member], "{member}");
    }
    assert!(filtered["data"]["matched"].as_u64() < whole["data"]["matched"].as_u64());
}

#[tokio::test]
async fn filter_matching_nothing() {
    let served = Served::fixtures(&["shared-database"]);
    for filter in [
        "owner=group:default/owns-nothing",
        "system=system:default/none",
        "domain=domain:default/none",
        "kind=group",
        "q=no-such-name",
        "label=cycle-member",
    ] {
        let document = served.json(&format!("/api/v1/targets?{filter}")).await;
        assert_eq!(
            document["data"]["targets"],
            serde_json::json!([]),
            "{filter}"
        );
        assert_eq!(document["data"]["matched"], 0);
        assert!(document["data"].get("nextCursor").is_none());
        assert!(document["data"]["total"].as_u64().expect("a count") > 0);
    }
    // A label that does not exist is not a filter that matches nothing.
    let document = served
        .get("/api/v1/targets?label=spof")
        .await
        .assert_problem(400);
    assert_eq!(document["parameter"], "label");
}

#[tokio::test]
async fn filters_combine_conjunctively_and_q_reads_names_and_titles() {
    let served = Served::fixtures(&["shared-database"]);
    let served = &served;
    let of = |filter: &'static str| async move {
        refs(&served.json(&format!("/api/v1/targets?{filter}")).await)
    };
    let orders = of("system=system:default/orders").await;
    assert_eq!(orders, ["component:default/o1", "component:default/o2"]);
    assert_eq!(of("domain=domain:default/retail").await.len(), 6);
    assert_eq!(
        of("owner=group:default/team-data").await,
        ["resource:default/db"]
    );
    // Two values of one filter are alternatives; two filters are both required.
    assert_eq!(
        of("system=system:default/orders&system=system:default/data")
            .await
            .len(),
        3
    );
    assert_eq!(
        of("system=system:default/orders&kind=resource").await,
        Vec::<String>::new()
    );
    assert_eq!(
        of("domain=domain:default/retail&kind=resource&label=potential-spof").await,
        ["resource:default/db"]
    );
    // `q`: a substring of the name, whatever the case.
    assert_eq!(of("q=O2").await, ["component:default/o2"]);
    assert_eq!(of("q=%20o2%20").await, ["component:default/o2"]);
    let extra = of("q=EXTRA").await;
    assert!(extra.len() >= 3 && extra.iter().all(|entity| entity.contains("extra")));
    assert_eq!(of("q=extra&kind=api").await, ["api:default/extra-api"]);
    // The query is stated in the document.
    let document = served.json("/api/v1/targets?q=EXTRA&kind=API").await;
    assert_eq!(document["data"]["query"]["q"], "extra");
    assert_eq!(
        document["data"]["query"]["kinds"],
        serde_json::json!(["api"])
    );
    let long = "x".repeat(129);
    let refused = served
        .get(&format!("/api/v1/targets?q={long}"))
        .await
        .assert_problem(400);
    assert_eq!(refused["parameter"], "q");
}

/// `q` reads the title too, whatever the case, and a title is catalog text: it is searched,
/// never interpreted.
#[tokio::test]
async fn q_reads_the_title() {
    let mut served = Served::with(Settings::default());
    let source = served.source(
        "titled",
        "apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: chk
  namespace: default
  title: Checkout Gateway <b>
spec:
  type: service
  lifecycle: production
  owner: group:default/team
---
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: gateway-probe
  namespace: default
spec:
  type: service
  lifecycle: production
  owner: group:default/team
",
    );
    served.ingest(&source);
    let served = &served;
    let of = |q: &'static str| async move {
        refs(
            &served
                .json(&format!("/api/v1/targets?q={}", encoded(q)))
                .await,
        )
    };
    assert_eq!(of("checkout").await, ["component:default/chk"]);
    assert_eq!(of("OUT GATE").await, ["component:default/chk"]);
    assert_eq!(of("<b>").await, ["component:default/chk"]);
    assert_eq!(
        of("gateway").await,
        ["component:default/chk", "component:default/gateway-probe"]
    );
    assert_eq!(of("chk").await, ["component:default/chk"]);
    // Neither the ref nor the kind is searched.
    assert_eq!(of("component").await, Vec::<String>::new());
    assert_eq!(of("default/").await, Vec::<String>::new());
}

// ---------------------------------------------------------------------------------------
// Requirement: Targets page and facets
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn small_page_of_the_large_fixture() {
    check_small_page(large(), LARGE_ENTITIES).await;
}

/// "Small page of the large fixture" on `generated-large` itself: 10,000 entities.
#[tokio::test]
#[ignore = "the full size: run with --release -- --ignored"]
async fn small_page_of_the_large_fixture_full_size() {
    let entities = Spec::large().entities;
    let (body, beside_rows) = check_small_page(&generated(entities), entities).await;
    println!("limit=5 at {entities} entities: {body} bytes, {beside_rows} beside the rows");
}

#[tokio::test]
async fn facets_count_the_whole_snapshot() {
    let served = Served::fixtures(&["shared-database"]);
    let whole = served.json("/api/v1/targets").await;
    let filtered = served.json("/api/v1/targets?kind=resource").await;
    let facets = &whole["data"]["facets"];
    assert_eq!(&filtered["data"]["facets"], facets);
    // Whatever the filter and the order, and on a page that holds one row.
    for other in [
        "/api/v1/targets?label=potential-spof&sort=fan-in",
        "/api/v1/targets?q=no-such-name",
        "/api/v1/targets?limit=1",
    ] {
        assert_eq!(
            &served.json(other).await["data"]["facets"],
            facets,
            "{other}"
        );
    }

    let count_of = |facet: &str, value: &str| -> u64 {
        facets[facet]
            .as_array()
            .expect("a facet")
            .iter()
            .find(|entry| entry["value"] == value)
            .map_or(0, |entry| entry["count"].as_u64().expect("a count"))
    };
    for facet in ["kind", "system", "domain", "owner", "label"] {
        let values = facets[facet].as_array().expect("a facet");
        assert!(!values.is_empty(), "{facet}");
        // Sorted, once each, and none that no target has.
        let names: Vec<&str> = values
            .iter()
            .map(|entry| entry["value"].as_str().expect("a value"))
            .collect();
        if facet != "label" {
            assert!(names.windows(2).all(|pair| pair[0] < pair[1]), "{names:?}");
        }
        assert!(values.iter().all(|entry| entry["count"].as_u64() > Some(0)));
    }
    let kinds: u64 = ["api", "component", "resource"]
        .into_iter()
        .map(|kind| count_of("kind", kind))
        .sum();
    assert_eq!(whole["data"]["total"], kinds);
    assert_eq!(facets["kind"].as_array().expect("kinds").len(), 3);
    assert_eq!(filtered["data"]["matched"], count_of("kind", "resource"));

    // Each count is the number of rows its value selects, and the label counts are the
    // ones of `labelCounts`.
    for (facet, value) in [
        ("system", "system:default/orders"),
        ("domain", "domain:default/retail"),
        ("owner", "group:default/team-data"),
        ("label", "potential-spof"),
    ] {
        let selected = served
            .json(&format!("/api/v1/targets?{facet}={value}"))
            .await;
        assert!(count_of(facet, value) > 0, "{facet}={value}");
        assert_eq!(
            selected["data"]["matched"],
            count_of(facet, value),
            "{facet}"
        );
    }
    for label in whole["data"]["labelCounts"].as_array().expect("labels") {
        let id = label["id"].as_str().expect("an id");
        assert_eq!(label["targets"], count_of("label", id), "{id}");
    }
}

#[tokio::test]
async fn group_members_are_sampled() {
    let served = Served::fixtures(&["cycle"]);
    let page = served.json("/api/v1/targets").await;
    let groups = page["data"]["groups"].as_array().expect("the groups");
    let cycle = groups
        .iter()
        .find(|group| group["kind"] == "cycle")
        .expect("the cycle");
    assert_eq!(cycle["id"], "cycle:component:default/x");
    assert_eq!(cycle["size"], 3);
    assert_eq!(
        cycle["members"],
        serde_json::json!({
            "total": 3,
            "sample": ["component:default/x", "component:default/y", "component:default/z"],
        })
    );
    assert_eq!(
        cycle["excludedTypeMembers"],
        serde_json::json!({"total": 0, "sample": []})
    );
    assert_eq!(page_groups(&page), cited_groups(&page));
}

/// A page never holds a group for a row of another page, and the command still lists the
/// edges and every member.
#[tokio::test]
async fn a_page_holds_the_groups_of_its_rows_only() {
    let served = Served::fixtures(&["cycle"]);
    let mut seen = BTreeSet::new();
    let mut without_group = 0;
    for page in pages(&served, "/api/v1/targets?limit=1").await {
        let cited = cited_groups(&page);
        assert_eq!(page_groups(&page), cited);
        assert!(page["data"].get("edges").is_none());
        without_group += usize::from(cited.is_empty());
        seen.extend(cited);
    }
    assert!(seen.contains("cycle:component:default/x"));
    assert!(
        without_group > 0,
        "a row outside the cycle has a page without it"
    );

    let command: Value =
        serde_json::from_str(&served.command(&["targets", "--format", "json"])).expect("JSON");
    assert!(command["data"]["edges"].is_array());
    let cycle = command["data"]["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .find(|group| group["id"] == "cycle:component:default/x")
        .expect("the cycle");
    assert_eq!(cycle["members"].as_array().expect("every member").len(), 3);
}

// ---------------------------------------------------------------------------------------
// Requirement: Snapshot list endpoint
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn two_stored_snapshots() {
    let served = Served::fixtures(&["star", "cycle"]);
    let document = served.json("/api/v1/snapshots").await;
    let entries = document["data"].as_array().expect("a list");
    assert_eq!(entries.len(), 2);
    let (cycle, star) = (&entries[0], &entries[1]);
    assert_eq!(cycle["id"], served.ids[1].as_str());
    assert_eq!(star["id"], served.ids[0].as_str());
    assert_eq!(
        (cycle["latest"].clone(), cycle["served"].clone()),
        (true.into(), true.into())
    );
    assert_eq!(
        (star["latest"].clone(), star["served"].clone()),
        (false.into(), false.into())
    );
    assert_eq!(star["firstIngestedAt"], "1970-01-01T00:00:01.000Z");
    assert_eq!(star["lastSeenAt"], "1970-01-01T00:00:01.000Z");
    assert_eq!(cycle["firstIngestedAt"], "1970-01-01T00:00:02.000Z");
    assert_eq!(cycle["lastSeenAt"], "1970-01-01T00:00:02.000Z");
    // The fields of the listing, and nothing from inside a snapshot.
    for entry in entries {
        let members: BTreeSet<&str> = entry
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            members,
            BTreeSet::from([
                "drift",
                "edges",
                "firstIngestedAt",
                "id",
                "lastSeenAt",
                "latest",
                "nodes",
                "served",
                "toolVersion"
            ])
        );
        assert_eq!(entry["toolVersion"], target_core::TOOL_VERSION);
        assert_eq!(entry["drift"], false);
        assert!(entry["nodes"].as_u64().expect("a count") > 0);
        assert!(entry["edges"].as_u64().expect("a count") > 0);
    }
    let text = document["data"].to_string();
    assert!(!text.contains("default/"), "no entity ref in the listing");
    // Pinned to the previous snapshot, the listing still marks the one served.
    let pinned = served
        .json(&format!("/api/v1/snapshots?snapshot={}", served.ids[0]))
        .await;
    assert_eq!(pinned["data"], document["data"]);
    assert_eq!(pinned["snapshot"]["id"], served.ids[0].as_str());
}

// ---------------------------------------------------------------------------------------
// Requirement: Dossier in Markdown over HTTP
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn markdown_dossier_of_the_shared_database() {
    let served = Served::fixtures(&["shared-database"]);
    let answer = served
        .get("/api/v1/dossier?ref=resource:default/db&format=md")
        .await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert!(
        answer
            .header("content-type")
            .is_some_and(|media| media == "text/markdown" || media.starts_with("text/markdown;"))
    );
    assert_eq!(
        answer.header("x-target-snapshot"),
        Some(served.ids[0].as_str())
    );
    let command = served.command(&["dossier", "resource:default/db", "--format", "md"]);
    assert_eq!(answer.text(), command);
    assert!(command.starts_with("# TARGET dossier"));
    // `format=json` is the default.
    let json = served
        .get("/api/v1/dossier?ref=resource:default/db&format=json")
        .await;
    assert_eq!(
        json.body,
        served
            .get("/api/v1/dossier?ref=resource:default/db")
            .await
            .body
    );
    assert_eq!(json.header("content-type"), Some("application/json"));
}

#[tokio::test]
async fn unknown_format() {
    let served = Served::fixtures(&["shared-database"]);
    for format in ["pdf", "", "MD", "table", "json&format=md"] {
        let document = served
            .get(&format!(
                "/api/v1/dossier?ref=resource:default/db&format={format}"
            ))
            .await
            .assert_problem(400);
        assert_eq!(document["parameter"], "format", "{format}");
    }
    // Errors stay problem documents whatever the format asked.
    served
        .get("/api/v1/dossier?ref=resource:default/none&format=md")
        .await
        .assert_problem(404);
    served
        .get("/api/v1/dossier?format=md")
        .await
        .assert_problem(400);
}

// ---------------------------------------------------------------------------------------
// Requirement: Dossier lists bounded over HTTP
// ---------------------------------------------------------------------------------------

/// The most bytes of the dossier of a hub, by default.
const HUB_DOSSIER_BYTES: usize = 200_000;

/// Every list of `document` that stands beside its count: where it is, the count, and the
/// items held.
fn counted_lists(document: &Value, at: &str, found: &mut Vec<(String, u64, Vec<Value>)>) {
    match document {
        Value::Object(members) => {
            for (name, value) in members {
                let at = format!("{at}/{name}");
                let counted = ["ids", "entities", "operations"].contains(&name.as_str())
                    && members.contains_key("count");
                if counted {
                    found.push((
                        at,
                        members["count"].as_u64().expect("a count"),
                        value.as_array().expect("a list").clone(),
                    ));
                } else {
                    counted_lists(value, &at, found);
                }
            }
        }
        Value::Array(items) => {
            for (position, item) in items.iter().enumerate() {
                counted_lists(item, &format!("{at}/{position}"), found);
            }
        }
        _ => {}
    }
}

/// "Hub dossier of the large fixture" on `served`, a generated catalog of `entities`
/// entities: the bytes of the body by default, and of the whole document of the command.
async fn check_hub_dossier(served: &Served, entities: usize) -> (usize, usize) {
    let first = served
        .json("/api/v1/targets?sort=-blast-radius&limit=1")
        .await;
    let hub = refs(&first)[0].clone();
    let radius = first["data"]["targets"][0]["blastRadius"]["count"]
        .as_u64()
        .expect("a blast radius");
    let answer = served.get(&format!("/api/v1/dossier?ref={hub}")).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    let body = answer.body.len();
    assert!(
        body < HUB_DOSSIER_BYTES,
        "{body} bytes at {entities} entities"
    );

    let whole: Value =
        serde_json::from_str(&served.command(&["dossier", &hub, "--format", "json"]))
            .expect("the document of the command");
    let (mut cut, mut all) = (Vec::new(), Vec::new());
    counted_lists(&answer.json(), "", &mut cut);
    counted_lists(&whole, "", &mut all);
    assert_eq!(cut.len(), all.len());
    let mut shortened = 0;
    for ((at, count, held), (whole_at, whole_count, whole_items)) in cut.iter().zip(&all) {
        assert_eq!(at, whole_at);
        assert!(held.len() <= 20, "{at} holds {} items", held.len());
        assert_eq!(count, whole_count, "{at}");
        // The lists of the command are whole: its counts are their sizes.
        assert_eq!(*whole_count, whole_items.len() as u64, "{at}");
        assert_eq!(
            held.as_slice(),
            &whole_items[..whole_items.len().min(20)],
            "{at}"
        );
        shortened += usize::from(held.len() < whole_items.len());
    }
    assert!(
        shortened > 0,
        "the dossier of the hub has a list over 20 items"
    );
    // The blast radius is the count beside the transitive dependents, exact.
    let transitive = &answer.json()["impact"]["transitive"];
    assert_eq!(transitive["count"], radius);
    assert!(radius > 20, "the hub is required by {radius} entities");
    assert_eq!(
        transitive["entities"].as_array().expect("entities").len(),
        20
    );
    (
        body,
        serde_json::to_string(&whole).expect("a document").len(),
    )
}

#[tokio::test]
async fn hub_dossier_of_the_large_fixture() {
    check_hub_dossier(large(), LARGE_ENTITIES).await;
}

/// "Hub dossier of the large fixture" on `generated-large` itself: 10,000 entities.
#[tokio::test]
#[ignore = "the full size: run with --release -- --ignored"]
async fn hub_dossier_of_the_large_fixture_full_size() {
    let entities = Spec::large().entities;
    let (body, whole) = check_hub_dossier(&generated(entities), entities).await;
    println!("the hub dossier at {entities} entities: {body} bytes, {whole} with whole lists");
}

#[tokio::test]
async fn list_limit_chosen() {
    let served = Served::fixtures(&["shared-database"]);
    let whole: Value = serde_json::from_str(&served.command(&[
        "dossier",
        "resource:default/db",
        "--format",
        "json",
    ]))
    .expect("the document of the command");
    let all = whole["impact"]["direct"]["ids"].as_array().expect("ids");
    assert_eq!(all.len(), 4);

    let cut = served
        .json("/api/v1/dossier?ref=resource:default/db&listLimit=3")
        .await;
    assert_eq!(cut["impact"]["direct"]["count"], 4);
    assert_eq!(
        cut["impact"]["direct"]["ids"].as_array().expect("ids"),
        &all[..3]
    );
    // A limit no list reaches leaves the document of the command.
    let answer = served
        .get("/api/v1/dossier?ref=resource:default/db&listLimit=500")
        .await;
    let command = served.command(&["dossier", "resource:default/db", "--format", "json"]);
    assert_one_document(&answer.text(), &command, FIRST_SEEN);
}

#[tokio::test]
async fn list_limit_outside_its_range() {
    let served = Served::fixtures(&["shared-database"]);
    for refused in ["0", "501", "-1", "ten", "", "1.5", "3&listLimit=4"] {
        for format in ["json", "md"] {
            let document = served
                .get(&format!(
                    "/api/v1/dossier?ref=resource:default/db&format={format}&listLimit={refused}"
                ))
                .await
                .assert_problem(400);
            assert_eq!(document["parameter"], "listLimit", "{refused}");
        }
    }
    for held in ["1", "500"] {
        let answer = served
            .get(&format!(
                "/api/v1/dossier?ref=resource:default/db&listLimit={held}"
            ))
            .await;
        assert_eq!(answer.status, 200, "{held}");
    }
}

/// With `format=md`, `listLimit` is the list limit of the command: the Markdown is rendered
/// from the whole dossier and says what each list leaves out.
#[tokio::test]
async fn the_list_limit_of_a_markdown_dossier_is_the_one_of_the_command() {
    let served = Served::fixtures(&["shared-database"]);
    let answer = served
        .get("/api/v1/dossier?ref=resource:default/db&format=md&listLimit=2")
        .await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    let command = served.command(&[
        "dossier",
        "resource:default/db",
        "--format",
        "md",
        "--list-limit",
        "2",
    ]);
    assert_eq!(answer.text(), command);
    assert_ne!(
        command,
        served.command(&["dossier", "resource:default/db", "--format", "md"])
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: CLI JSON and HTTP bodies are one document
// ---------------------------------------------------------------------------------------

/// "Targets of the diamond": the body is the document of the command, apart from the
/// members that spec `http-api`, "Targets page and facets", names. The body must be,
/// byte for byte, the output of the command with `snapshot.lastSeenAt` and `data.facets`
/// added, `data.edges` taken out and `data.groups` replaced by the groups of the body,
/// each of which must be a group of the command with the same id, kind and size.
fn assert_one_targets_document(body: &str, command_output: &str, last_seen: &str) {
    let page: TargetsPageReport = serde_json::from_str(body).expect("a page");
    let command: TargetsReport = serde_json::from_str(command_output).expect("a document");
    assert!(!command_output.contains("lastSeenAt"));
    assert!(!command_output.contains("\"facets\""));
    assert!(!command_output.contains("nextCursor"));
    assert_eq!(page.snapshot.last_seen_at.as_deref(), Some(last_seen));
    assert_eq!(page.data.next_cursor, None, "the whole list in one page");

    for group in &page.data.groups {
        let whole = command
            .data
            .groups
            .iter()
            .find(|whole| whole.id == group.id)
            .unwrap_or_else(|| panic!("{} is not a group of the command", group.id));
        assert_eq!((whole.kind, whole.size), (group.kind, group.size));
        assert_eq!(group.members.total, whole.size);
        assert!(whole.members.starts_with(&group.members.sample));
    }

    let mut expected = command;
    expected.snapshot.last_seen_at = page.snapshot.last_seen_at.clone();
    let expected = TargetsPageReport {
        tool_version: expected.tool_version,
        snapshot: expected.snapshot,
        analysis: expected.analysis,
        data: TargetsPage {
            query: expected.data.query,
            populations: expected.data.populations,
            excluded_nodes: expected.data.excluded_nodes,
            total: expected.data.total,
            matched: expected.data.matched,
            platform: expected.data.platform,
            label_counts: expected.data.label_counts,
            facets: page.data.facets.clone(),
            targets: expected.data.targets,
            groups: page.data.groups.clone(),
            next_cursor: None,
        },
    };
    assert_eq!(body, serde_json::to_string(&expected).expect("JSON"));
}

#[tokio::test]
async fn targets_of_the_diamond() {
    let served = Served::fixtures(&["diamond"]);
    let answer = served.get("/api/v1/targets").await;
    assert_eq!(answer.status, 200);
    let command = served.command(&["targets", "--format", "json"]);
    assert_one_targets_document(&answer.text(), &command, FIRST_SEEN);
    // With an order and filters: the same query on both sides.
    let answer = served
        .get("/api/v1/targets?sort=fan-in&kind=component&owner=group:default/team-diamond")
        .await;
    let command = served.command(&[
        "targets",
        "--format",
        "json",
        "--sort",
        "fan-in",
        "--ascending",
        "--kind",
        "component",
        "--owner",
        "group:default/team-diamond",
    ]);
    assert_one_targets_document(&answer.text(), &command, FIRST_SEEN);
}

#[tokio::test]
async fn coverage_of_the_diamond() {
    let served = Served::fixtures(&["diamond"]);
    let answer = served.get("/api/v1/coverage").await;
    assert_eq!(answer.status, 200);
    let command = served.command(&["coverage", "--format", "json"]);
    assert_one_document(&answer.text(), &command, FIRST_SEEN);
}

/// The dossier half of "Dossier and what-if of the bridge". The what-if half is in
/// `serve_graph.rs`.
#[tokio::test]
async fn dossier_of_the_bridge() {
    let served = Served::fixtures(&["bridge"]);
    let answer = served.get("/api/v1/dossier?ref=component:default/l1").await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    let command = served.command(&["dossier", "component:default/l1", "--format", "json"]);
    assert_one_document(&answer.text(), &command, FIRST_SEEN);
}

/// `--app-base-url` of `serve`: the dossier links to the entity page, as the command does
/// with the same flag.
#[tokio::test]
async fn the_dossier_links_to_the_entity_page_when_the_app_base_url_is_configured() {
    let mut served = Served::with(Settings {
        dossier: DossierOptions {
            app_base_url: Some("https://backstage.example.org".to_owned()),
            ..DossierOptions::default()
        },
        ..Settings::default()
    });
    served.ingest(&serve_support::fixture_dir("bridge"));
    let answer = served.get("/api/v1/dossier?ref=component:default/l1").await;
    let url = answer.json()["target"]["entityPage"]["url"]
        .as_str()
        .expect("a link")
        .to_owned();
    assert!(url.starts_with("https://backstage.example.org/"), "{url}");
    let command = served.command(&[
        "dossier",
        "component:default/l1",
        "--format",
        "json",
        "--app-base-url",
        "https://backstage.example.org",
    ]);
    assert_one_document(&answer.text(), &command, FIRST_SEEN);
    let markdown = served
        .get("/api/v1/dossier?ref=component:default/l1&format=md")
        .await;
    assert!(markdown.text().contains(&url));
}

// ---------------------------------------------------------------------------------------
// Requirement: Problem JSON errors
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn unknown_entity_ref() {
    let served = Served::fixtures(&["diamond"]);
    let answer = served
        .get("/api/v1/dossier?ref=component:default/does-not-exist")
        .await;
    let document = answer.assert_problem(404);
    assert_eq!(document["type"], "urn:target:problem:not-found");
    // In the snapshot, and not a target: an invalid request, with the reason.
    let group = served
        .get("/api/v1/dossier?ref=group:default/team-diamond")
        .await
        .assert_problem(400);
    assert_eq!(group["parameter"], "ref");
    assert!(
        group["detail"]
            .as_str()
            .expect("a detail")
            .contains("not a target")
    );
    let missing = served.get("/api/v1/dossier").await.assert_problem(400);
    assert_eq!(missing["parameter"], "ref");
    let twice = served
        .get("/api/v1/dossier?ref=component:default/a&ref=component:default/b")
        .await
        .assert_problem(400);
    assert_eq!(twice["parameter"], "ref");
}

// ---------------------------------------------------------------------------------------
// What a request cannot make the service do
// ---------------------------------------------------------------------------------------

/// A `detail` repeats at most a bounded, escaped part of what the client sent.
#[tokio::test]
async fn no_error_reflects_what_was_sent_beyond_a_bounded_escaped_echo() {
    let served = Served::fixtures(&["diamond"]);
    let markup = "<script>alert(1)</script>\"'&\u{7f}\u{e9}";
    let long = format!("component:default/{}", "a".repeat(300));
    for sent in [markup, long.as_str()] {
        let value = encoded(sent);
        for uri in [
            format!("/api/v1/dossier?ref={value}"),
            format!("/api/v1/dossier?ref=component:default/a&format={value}"),
            format!("/api/v1/targets?sort={value}"),
            format!("/api/v1/targets?label={value}"),
            format!("/api/v1/targets?limit={value}"),
            format!("/api/v1/targets?cursor={value}"),
            format!("/api/v1/targets?snapshot={value}"),
            format!("/api/v1/coverage?snapshot={value}"),
            format!("/api/v1/snapshots?snapshot={value}"),
            format!("/api/v1/targets?{value}={value}&limit=0"),
        ] {
            let answer = served.get(&uri).await;
            assert!(answer.status.is_client_error(), "{uri}: {}", answer.status);
            let document = answer.assert_problem(answer.status.as_u16());
            let text = answer.text();
            for raw in [
                "<script>",
                "</script>",
                "alert(1)<",
                "\u{7f}",
                "\u{e9}",
                "'&",
            ] {
                assert!(!text.contains(raw), "`{raw}` in {text}");
            }
            assert!(!text.contains(&"a".repeat(80)), "{text}");
            let detail = document["detail"].as_str().unwrap_or_default();
            assert!(detail.chars().count() <= 400, "{detail}");
        }
    }
    // What is repeated of an unknown ref is cut and marked.
    let document = served
        .get(&format!("/api/v1/dossier?ref={}", encoded(&long)))
        .await
        .assert_problem(404);
    let detail = document["detail"].as_str().expect("a detail");
    assert!(detail.contains("component:default/aaaa") && detail.contains("..."));
    // And of markup, its code points.
    let document = served
        .get(&format!(
            "/api/v1/dossier?ref={}",
            encoded("component:default/<b>")
        ))
        .await
        .assert_problem(404);
    assert!(
        document["detail"]
            .as_str()
            .expect("a detail")
            .contains("component:default/\\u{3c}b\\u{3e}")
    );
}

#[tokio::test]
async fn a_parameter_longer_than_the_limit_is_refused() {
    let served = Served::fixtures(&["diamond"]);
    let long = "a".repeat(513);
    for (uri, parameter) in [
        (format!("/api/v1/dossier?ref={long}"), Some("ref")),
        (format!("/api/v1/targets?q={long}"), Some("q")),
        (format!("/api/v1/targets?owner={long}"), Some("owner")),
        (format!("/api/v1/targets?cursor={long}"), Some("cursor")),
        (
            format!("/api/v1/coverage?snapshot={long}"),
            Some("snapshot"),
        ),
        (format!("/api/v1/coverage?unknown={long}"), Some("unknown")),
        (format!("/api/v1/coverage?%3Cb%3E={long}"), None),
    ] {
        let document = served.get(&uri).await.assert_problem(400);
        assert_eq!(document["parameter"].as_str(), parameter, "{uri}");
        assert!(!document.to_string().contains(&long));
        assert!(!document.to_string().contains("<b>"));
    }
    // At the limit, the value is read: an unknown ref, not an invalid request.
    let at_limit = format!("component:default/{}", "a".repeat(512 - 18));
    served
        .get(&format!("/api/v1/dossier?ref={at_limit}"))
        .await
        .assert_problem(404);
    // More parameters than a request may hold.
    let many: Vec<String> = (0..129).map(|_| "kind=component".to_owned()).collect();
    served
        .get(&format!("/api/v1/targets?{}", many.join("&")))
        .await
        .assert_problem(400);
}

/// Over HTTP `snapshot` is an id and nothing else: never `latest`, never a path, so no
/// request makes the service read a file a caller names.
#[tokio::test]
async fn the_snapshot_parameter_is_an_id_never_a_path() {
    let served = Served::fixtures(&["diamond"]);
    let file = served.dir.store().snapshot_path(&served.ids[0]);
    assert!(file.is_file());
    let file = file.to_str().expect("a path").to_owned();
    let relative = format!("./{}.json", served.ids[0]);
    for value in [
        file.as_str(),
        relative.as_str(),
        "latest",
        "/etc/passwd",
        "../../../etc/passwd",
        "..%2F..%2Fetc%2Fpasswd",
        "file:///etc/passwd",
        &served.ids[0].as_str()[..63],
        &served.ids[0].as_str().to_uppercase(),
    ] {
        for endpoint in [
            "targets",
            "coverage",
            "snapshots",
            "dossier?ref=component:default/a",
        ] {
            let separator = if endpoint.contains('?') { '&' } else { '?' };
            let uri = format!("/api/v1/{endpoint}{separator}snapshot={}", encoded(value));
            let document = served.get(&uri).await.assert_problem(400);
            assert_eq!(document["parameter"], "snapshot", "{uri}");
            assert!(!document.to_string().contains("passwd"));
            assert!(!document.to_string().contains("root:"));
        }
    }
}

/// Before the first snapshot every data endpoint answers `503`, whatever the request asks.
#[tokio::test]
async fn no_snapshot_yet() {
    let served = Served::with(Settings::default());
    for uri in [
        "/api/v1/targets",
        "/api/v1/targets?limit=0",
        "/api/v1/targets?cursor=abc",
        "/api/v1/coverage",
        "/api/v1/snapshots",
        "/api/v1/dossier",
        "/api/v1/dossier?ref=component:default/a&format=pdf",
    ] {
        let document = served.get(uri).await.assert_problem(503);
        assert_eq!(document["type"], "urn:target:problem:no-snapshot", "{uri}");
    }
}
