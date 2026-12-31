//! `target serve`: the draft of an experiment proposal over HTTP, one test per scenario, named
//! after it. The service runs in process on a data directory of fixtures; where a scenario
//! compares with the command, the binary runs on the same data directory.
//!
//! | Requirement | Tests |
//! |---|---|
//! | `http-api`, Draft endpoint | `draft_of_a_hub`, `unknown_ref_and_unknown_label`, `drafts_without_a_proposals_directory`, and `a_request_names_one_ref_or_one_edge`, `a_ref_is_never_read_as_an_edge_nor_an_edge_as_a_ref`, `an_edge_outside_the_dependency_projection_is_an_invalid_request`, `a_draft_is_answered_from_the_pinned_snapshot`, `a_draft_stores_nothing` |
//! | `http-api`, Refusal answered with 200 and a typed body | `refused_draft`, `refused_draft_of_an_edge` |
//! | `http-api`, Proposal as YAML over HTTP | `yaml_draft`, `refusal_asked_as_yaml`, `unknown_format` |
//! | `http-api`, Snapshot header is not for the plugin | `yaml_body_names_its_own_snapshot` |
//! | `http-api`, Proposal commands and routes give one document | `draft_from_the_command_and_from_the_service` |
//! | `proposal-generation`, Deterministic drafts | `whole_lists` |
//! | Problem JSON errors | `no_problem_reflects_what_was_sent`, `a_configuration_no_proposal_can_hold_is_a_failure_of_the_service` |
//!
//! "Refused package" and "YAML of a stored proposal" need routes that are not built yet.
//! `405` for every other method is held for every documented route in `serve_openapi.rs`.

mod serve_support;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use target_cli::serve::state::Pinned;
use target_core::analysis::Analysis;
use target_core::config::{AnalysisConfig, Thresholds};
use target_core::dto::targets::LabelId;
use target_proposal::Proposal;

use serve_support::{Served, assert_one_document, encoded, load_latest};

const HUB: &str = "component:default/hub-selector";

const BRIDGE: &str = "component:default/l1 technical component:default/r1";

/// The last-seen time of the first ingest of a [`Served`].
const FIRST_SEEN: &str = "1970-01-01T00:00:01.000Z";

/// The request for the draft of `entity_ref`, with more of a query after it.
fn draft_of(entity_ref: &str, more: &str) -> String {
    format!("/api/v1/proposal?ref={}{more}", encoded(entity_ref))
}

fn draft_of_edge(edge: &str) -> String {
    format!("/api/v1/proposal?edge={}", encoded(edge))
}

// ---------------------------------------------------------------------------------------
// Draft endpoint
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn draft_of_a_hub() {
    let served = Served::fixtures(&["workload-hints"]);
    let answer = served
        .json("/api/v1/proposal?ref=component:default/hub-selector&label=potential-spof")
        .await;
    let data = &answer["data"];
    assert_eq!(data["outcome"], "draft");
    assert_eq!(data["label"], "potential-spof");
    assert_eq!(data["otherLabels"], serde_json::json!(["fan-in-hub"]));
    let proposal = Proposal::from_json(&data["proposal"].to_string()).expect("a proposal");
    proposal.validate().expect("a valid proposal");
    assert_eq!(data["digest"], proposal.digest().expect("a digest"));

    // The envelope of every other route.
    let targets = served.json("/api/v1/targets").await;
    assert_eq!(answer["snapshot"], targets["snapshot"]);
    assert_eq!(answer["analysis"], targets["analysis"]);

    // The other label, and the default one.
    let other = served.json(&draft_of(HUB, "&label=fan-in-hub")).await;
    assert_eq!(other["data"]["label"], "fan-in-hub");
    assert_ne!(other["data"]["digest"], data["digest"]);
    assert_eq!(served.json(&draft_of(HUB, "")).await, answer);
}

#[tokio::test]
async fn unknown_ref_and_unknown_label() {
    let served = Served::fixtures(&["workload-hints"]);
    let unknown = served
        .get(&draft_of("component:default/nope", ""))
        .await
        .assert_problem(404);
    assert_eq!(unknown["type"], "urn:target:problem:not-found");
    for label in ["not-a-label", "", "Potential-SPOF"] {
        let refused = served
            .get(&draft_of(HUB, &format!("&label={label}")))
            .await
            .assert_problem(400);
        assert_eq!(refused["parameter"], "label", "{label}");
    }
    // An unknown edge id, the other way round of a declared one.
    served
        .get(&draft_of_edge(
            "component:default/hub-selector technical component:default/u1",
        ))
        .await
        .assert_problem(404);
    // In the snapshot, and not a target: as for the dossier.
    for not_a_target in ["group:default/team-web", "component:default/extra-lib"] {
        let refused = served
            .get(&draft_of(not_a_target, ""))
            .await
            .assert_problem(400);
        assert_eq!(refused["parameter"], "ref", "{not_a_target}");
    }
}

/// No service has one yet: the draft needs none.
#[tokio::test]
async fn drafts_without_a_proposals_directory() {
    let served = Served::fixtures(&["workload-hints"]);
    let answer = served.get(&draft_of(HUB, "")).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    let command = served.command(&["proposal", "draft", HUB, "--format", "json"]);
    let command: Value = serde_json::from_str(&command).expect("JSON");
    assert_eq!(answer.json()["data"], command["data"]);
}

#[tokio::test]
async fn a_request_names_one_ref_or_one_edge() {
    let served = Served::fixtures(&["bridge"]);
    let l1 = "component:default/l1";
    for (query, parameter) in [
        (String::new(), None),
        ("?label=potential-spof".to_owned(), None),
        (format!("?ref={l1}&edge={}", encoded(BRIDGE)), None),
        (format!("?ref={l1}&edge="), None),
        ("?ref=".to_owned(), Some("ref")),
        ("?edge=".to_owned(), Some("edge")),
        ("?edge=%20".to_owned(), Some("edge")),
        // One target, never several.
        (format!("?ref={l1}&ref=component:default/r1"), Some("ref")),
    ] {
        let problem = served
            .get(&format!("/api/v1/proposal{query}"))
            .await
            .assert_problem(400);
        match parameter {
            Some(parameter) => assert_eq!(problem["parameter"], parameter, "{query}"),
            None => {
                let detail = problem["detail"].as_str().expect("a detail");
                assert!(
                    detail.contains("`ref`") && detail.contains("`edge`"),
                    "{query}: {detail}"
                );
            }
        }
    }
}

/// The command takes either in one argument. Over HTTP each parameter says what it names.
#[tokio::test]
async fn a_ref_is_never_read_as_an_edge_nor_an_edge_as_a_ref() {
    let served = Served::fixtures(&["bridge"]);
    served.get(&draft_of(BRIDGE, "")).await.assert_problem(404);
    served
        .get(&draft_of_edge("component:default/l1"))
        .await
        .assert_problem(404);
}

#[tokio::test]
async fn an_edge_outside_the_dependency_projection_is_an_invalid_request() {
    let served = Served::fixtures(&["shared-database"]);
    let edge = "resource:default/db ownership group:default/team-data";
    let refused = served.get(&draft_of_edge(edge)).await.assert_problem(400);
    assert_eq!(refused["parameter"], "edge");
}

#[tokio::test]
async fn a_draft_is_answered_from_the_pinned_snapshot() {
    let served = Served::fixtures(&["workload-hints", "star"]);
    served.get(&draft_of(HUB, "")).await.assert_problem(404);
    let id = served.ids[0].as_str();
    let pinned = served
        .json(&draft_of(HUB, &format!("&snapshot={id}")))
        .await;
    assert_eq!(pinned["snapshot"]["id"], id);
    assert_eq!(pinned["data"]["proposal"]["origin"]["snapshotId"], id);
    let yaml = served
        .get(&draft_of(HUB, &format!("&snapshot={id}&format=yaml")))
        .await;
    assert_eq!(yaml.header("x-target-snapshot"), Some(id));
}

/// Every file of a directory and below, with its bytes.
fn files(directory: PathBuf) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut directories = vec![directory];
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(directory).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                directories.push(path);
            } else {
                files.insert(path.clone(), fs::read(&path).expect("a file"));
            }
        }
    }
    files
}

#[tokio::test]
async fn a_draft_stores_nothing() {
    let served = Served::fixtures(&["workload-hints"]);
    let before = files(served.dir.data_dir());
    let dossier = served.get(&format!("/api/v1/dossier?ref={HUB}")).await.body;
    for format in ["json", "yaml"] {
        let answer = served
            .get(&draft_of(HUB, &format!("&format={format}")))
            .await;
        assert_eq!(answer.status, 200);
    }
    assert_eq!(files(served.dir.data_dir()), before);
    let after = served.get(&format!("/api/v1/dossier?ref={HUB}")).await;
    assert_eq!(after.body, dossier);
}

// ---------------------------------------------------------------------------------------
// Refusal answered with 200 and a typed body
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn refused_draft() {
    let served = Served::fixtures(&["proposal-rows"]);
    let answer = served
        .json("/api/v1/proposal?ref=api:default/pay-api")
        .await;
    assert_eq!(answer["data"]["outcome"], "refusal");
    assert_eq!(answer["data"]["reason"], "multi-provider-api");
    assert_eq!(answer["data"]["targetRef"], "api:default/pay-api");
    assert!(
        answer["data"]["explanation"]
            .as_str()
            .is_some_and(|words| !words.is_empty())
    );
    assert!(answer["data"].get("proposal").is_none());
}

#[tokio::test]
async fn refused_draft_of_an_edge() {
    let served = Served::fixtures(&["bridge"]);
    let answer = served.json(&draft_of_edge(BRIDGE)).await;
    assert_eq!(answer["data"]["outcome"], "refusal");
    assert_eq!(answer["data"]["reason"], "edge-target");
    assert_eq!(answer["data"]["edgeId"], BRIDGE);
}

// ---------------------------------------------------------------------------------------
// Proposal as YAML over HTTP
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn yaml_draft() {
    let served = Served::fixtures(&["workload-hints"]);
    let answer = served
        .get(&draft_of(HUB, "&label=potential-spof&format=yaml"))
        .await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert_eq!(answer.header("content-type"), Some("application/yaml"));
    let command = served.command(&["proposal", "draft", HUB, "--label", "potential-spof"]);
    assert_eq!(answer.text(), command);
    let id = served.ids[0].as_str();
    assert_eq!(answer.header("x-target-snapshot"), Some(id));
    let proposal = Proposal::from_yaml(&answer.text()).expect("a proposal");
    assert_eq!(proposal.origin.snapshot_id, id);
}

#[tokio::test]
async fn refusal_asked_as_yaml() {
    let served = Served::fixtures(&["proposal-rows"]);
    let asked = draft_of("api:default/pay-api", "&format=yaml");
    let yaml = served.get(&asked).await;
    let json = served
        .get(&draft_of("api:default/pay-api", "&format=json"))
        .await;
    assert_eq!(yaml.status, 200);
    assert_eq!(yaml.header("content-type"), Some("application/json"));
    assert_eq!(yaml.body, json.body);
    assert_eq!(yaml.json()["data"]["reason"], "multi-provider-api");
}

#[tokio::test]
async fn unknown_format() {
    let served = Served::fixtures(&["workload-hints"]);
    for format in ["toml", "", "YAML", "md", "json&format=yaml"] {
        let refused = served
            .get(&draft_of(HUB, &format!("&format={format}")))
            .await
            .assert_problem(400);
        assert_eq!(refused["parameter"], "format", "{format}");
    }
    // An error is a problem document whatever the format asked.
    served
        .get(&draft_of("component:default/nope", "&format=yaml"))
        .await
        .assert_problem(404);
}

// ---------------------------------------------------------------------------------------
// Snapshot header is not for the plugin
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn yaml_body_names_its_own_snapshot() {
    let served = Served::fixtures(&["workload-hints"]);
    let body = served.get(&draft_of(HUB, "&format=yaml")).await.text();
    let proposal: Value = serde_saphyr::from_str(&body).expect("YAML");
    assert_eq!(proposal["origin"]["snapshotId"], served.ids[0].as_str());
}

// ---------------------------------------------------------------------------------------
// One document from the command and from the service
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn draft_from_the_command_and_from_the_service() {
    for (fixture, asked) in [
        ("workload-hints", HUB),
        ("proposal-rows", "api:default/orders-api"),
        ("proposal-rows", "api:default/pay-api"),
        ("bridge", BRIDGE),
    ] {
        let served = Served::fixtures(&[fixture]);
        let uri = if asked == BRIDGE {
            draft_of_edge(asked)
        } else {
            draft_of(asked, "")
        };
        let answer = served.get(&uri).await;
        let command = served.command(&["proposal", "draft", asked, "--format", "json"]);
        assert_one_document(&answer.text(), &command, FIRST_SEEN);
    }
}

/// The lowest list limit cuts the lists of the dossier: the draft is made of whole ones. An API
/// is there because its provider is read from the edges the dossier lists.
#[tokio::test]
async fn whole_lists() {
    for (fixture, asked) in [
        ("workload-hints", HUB),
        ("proposal-rows", "api:default/orders-api"),
        ("bridge", "component:default/l1"),
    ] {
        let served = Served::fixtures(&[fixture]);
        let whole = served
            .get(&format!("/api/v1/dossier?ref={asked}"))
            .await
            .body;
        let cut = served
            .get(&format!("/api/v1/dossier?ref={asked}&listLimit=1"))
            .await
            .body;
        assert!(cut.len() < whole.len(), "{asked}: the limit cuts a list");

        let yaml = served
            .get(&draft_of(asked, "&listLimit=1&format=yaml"))
            .await;
        let command = served.command(&["proposal", "draft", asked]);
        assert_eq!(yaml.text(), command, "{asked}");
        let json = served.get(&draft_of(asked, "&listLimit=1")).await;
        let command = served.command(&["proposal", "draft", asked, "--format", "json"]);
        assert_one_document(&json.text(), &command, FIRST_SEEN);
    }
}

// ---------------------------------------------------------------------------------------
// Problems
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn no_problem_reflects_what_was_sent() {
    let served = Served::fixtures(&["bridge"]);
    let markup = "<script>alert(1)</script>\"'&\u{7f}\u{e9}";
    for sent in [
        encoded(markup),
        encoded(&format!("a {markup} b")),
        "a".repeat(300),
        format!("a%20b%20{}", "a".repeat(300)),
    ] {
        for uri in [
            format!("/api/v1/proposal?ref={sent}"),
            format!("/api/v1/proposal?edge={sent}"),
            format!("/api/v1/proposal?ref=component:default/l1&label={sent}"),
            format!("/api/v1/proposal?ref=component:default/l1&format={sent}"),
        ] {
            let answer = served.get(&uri).await;
            assert!(answer.status.is_client_error(), "{uri}: {}", answer.status);
            answer.assert_problem(answer.status.as_u16());
            let text = answer.text();
            for raw in ["<script>", "\u{7f}", "\u{e9}", "'&"] {
                assert!(!text.contains(raw), "`{raw}` in {text}");
            }
            assert!(!text.contains(&"a".repeat(80)), "{text}");
        }
    }
}

/// A threshold beyond 2^53 - 1 is the choice of whoever started the service, not of the client.
#[tokio::test]
async fn a_configuration_no_proposal_can_hold_is_a_failure_of_the_service() {
    let served = Served::fixtures(&["workload-hints"]);
    let current = load_latest(&served.dir.store());
    let config = AnalysisConfig::default().with_thresholds(Thresholds {
        separated_floor: u64::MAX,
        ..Thresholds::default()
    });
    let analysis = Analysis::compute(&current.snapshot.content, &config).expect("an analysis");
    served.state.promote(Pinned {
        analysis: Arc::new(analysis),
        ..current
    });
    served
        .get(&draft_of(
            HUB,
            &format!("&label={}", LabelId::PotentialSpof.id()),
        ))
        .await
        .assert_problem(500);
}
