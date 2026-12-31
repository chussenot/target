//! `target serve`: the OpenAPI document held to the handlers (spec `http-api`, "OpenAPI
//! document matches the handlers"), one test per scenario, named after it, and the contract
//! tests that keep the document true. The service runs in process, with the routes it ships,
//! on a data directory of fixtures.
//!
//! | Requirement | Tests |
//! |---|---|
//! | OpenAPI document matches the handlers | `served_document_equals_the_committed_copy`, `document_lists_the_served_routes_only`, and `a_route_that_is_not_documented_and_a_path_that_is_not_served_are_both_found` |
//! | Bearer token authentication | `the_document_is_behind_the_token` |
//! | Problem JSON errors | `problem_responses_are_documented_where_they_are_returned` |
//! | Proposal schema in the OpenAPI document | `one_description_of_the_proposal` and `the_splice_changes_nothing_else` |
//!
//! The contract, beyond the scenarios:
//!
//! | What is held | Test |
//! |---|---|
//! | a real `200` of every endpoint, on every fixture, validates against its documented schema | `every_endpoint_answers_what_its_schema_documents` |
//! | the validator of this file refuses what a schema does not allow | `the_validator_refuses_what_a_schema_does_not_allow` |
//! | a documented required parameter is required | `every_required_parameter_is_required` |
//! | a documented value of a parameter is accepted and no other is | `every_documented_value_of_a_parameter_is_accepted_and_no_other` |
//! | the documented limits are the limits of the handlers | `the_documented_limits_are_those_of_the_handlers` |
//! | the security scheme covers every operation | `every_operation_requires_the_bearer_token` |
//! | every field has a type, and no schema is a free-form object | `every_schema_is_typed` |
//! | no two response types share a schema name | `no_two_types_share_a_schema_name` |
//! | the wording rules of the brief | `the_document_keeps_the_wording_rules` |
//!
//! The committed copy is `openapi/target.openapi.json`. It is never written by a test run:
//! `mise run openapi` writes it, which is this file's first test with
//! `TARGET_UPDATE_OPENAPI=1`.

mod serve_support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::Request;
use serde_json::{Value, json};
use target_cli::proposal::status::ProposalsReport;
use target_cli::serve::auth::ApiToken;
use target_cli::serve::extract::{DEFAULT_LIMIT, MAX_LIMIT};
use target_cli::serve::openapi::document_json;
use target_cli::serve::routes::dossier::{DEFAULT_LIST_LIMIT, MAX_LIST_LIMIT};
use target_cli::serve::routes::package::PackageAnswer;
use target_cli::serve::routes::proposal::StoredProposalAnswer;
use target_cli::serve::routes::results::ResultsAnswer;
use target_cli::serve::routes::{self, Routes, graph::DEFAULT_DEPTH, targets::MAX_Q_CHARS};
use target_cli::serve::state::Settings;
use target_core::dto::coverage::Coverage;
use target_core::dto::diff::DiffReport;
use target_core::dto::dossier::Dossier;
use target_core::dto::graph::{Neighborhood, Overview, PathResult};
use target_core::dto::proposal::DraftAnswer;
use target_core::dto::snapshots::SnapshotEntry;
use target_core::dto::targets::{LabelId, TargetsPage};
use target_core::dto::whatif::WhatIf;
use target_core::dto::{Envelope, VersionEnvelope};
use target_core::graph::{MAX_DEPTH, MAX_ELEMENTS};
use target_core::whatif::MAX_REMOVALS;
use target_proposal::{ExperimentResult, Proposal, RunTime};
use utoipa::ToSchema;

use serve_support::{
    Answer, Served, TempDir, encoded, fixture_dir, get_with_token, request, send, stored_dir,
};

/// The variable that makes the first test write the committed copy instead of comparing.
const UPDATE: &str = "TARGET_UPDATE_OPENAPI";

/// A token for the tests that configure one.
const TOKEN: &str = "a-token-of-the-contract-tests";

/// The route of the document.
const OPENAPI: &str = "/api/v1/openapi.json";

/// The ids of the two proposals of `fixtures/directories/stored`.
const COMPLETE: &str = "tgt-hub-selector-97126965a5";
const ONE_INFERRED: &str = "tgt-hub-name-a041c74ddf";

/// The routes of spec `http-api`, "Read-only GET endpoint set", under `/api/v1`.
const ENDPOINT_SET: [&str; 14] = [
    "/api/v1/coverage",
    "/api/v1/dossier",
    "/api/v1/graph/neighborhood",
    "/api/v1/graph/overview",
    "/api/v1/graph/path",
    "/api/v1/openapi.json",
    "/api/v1/proposal",
    "/api/v1/proposal/package",
    "/api/v1/proposals",
    "/api/v1/results",
    "/api/v1/snapshots",
    "/api/v1/snapshots/diff",
    "/api/v1/targets",
    "/api/v1/whatif",
];

// ---------------------------------------------------------------------------------------
// Helpers: the document
// ---------------------------------------------------------------------------------------

/// The committed copy.
fn committed_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../openapi/target.openapi.json")
}

/// The document the binary generates.
fn document() -> Value {
    serde_json::from_str(document_json()).expect("the document is JSON")
}

/// The paths of a document, sorted.
fn documented_paths(document: &Value) -> Vec<String> {
    document["paths"]
        .as_object()
        .expect("paths")
        .keys()
        .cloned()
        .collect()
}

/// The `GET` operation of a path.
fn operation<'a>(document: &'a Value, path: &str) -> &'a Value {
    let operation = &document["paths"][path]["get"];
    assert!(operation.is_object(), "{path} has no GET operation");
    operation
}

/// The parameters of an operation.
fn parameters<'a>(document: &'a Value, path: &str) -> Vec<&'a Value> {
    operation(document, path)["parameters"]
        .as_array()
        .map(|all| all.iter().collect())
        .unwrap_or_default()
}

/// One parameter of an operation.
fn parameter<'a>(document: &'a Value, path: &str, name: &str) -> &'a Value {
    parameters(document, path)
        .into_iter()
        .find(|parameter| parameter["name"] == name)
        .unwrap_or_else(|| panic!("{path} documents no parameter `{name}`"))
}

/// What separates the routes of a router from the paths of a document: the routes that
/// are served and not documented, then the paths that are documented and not served.
fn route_differences(routes: &Routes, document: &Value) -> (Vec<String>, Vec<String>) {
    let served: BTreeSet<String> = routes.paths().into_iter().collect();
    let documented: BTreeSet<String> = documented_paths(document).into_iter().collect();
    (
        served.difference(&documented).cloned().collect(),
        documented.difference(&served).cloned().collect(),
    )
}

// ---------------------------------------------------------------------------------------
// Helpers: a service and one request that succeeds on every route
// ---------------------------------------------------------------------------------------

/// A service that ingested `star` then `linear-chain`: the chain is served, the star is
/// stored and still held. It reads the proposals directory `stored`, `kind-test` allowed.
fn chain() -> Served {
    Served::storing(
        &["star", "linear-chain"],
        &stored_dir("stored"),
        &["kind-test"],
    )
}

/// A request that is answered `200` by the route `path` of [`chain`], as the parameters of
/// its query. A route without one fails the test that asks: a new route needs its own.
fn sample(served: &Served, path: &str) -> Vec<(String, String)> {
    let pairs: Vec<(&str, String)> = match path {
        "/api/v1/coverage"
        | "/api/v1/graph/overview"
        | "/api/v1/openapi.json"
        | "/api/v1/proposals"
        | "/api/v1/snapshots"
        | "/api/v1/targets" => Vec::new(),
        "/api/v1/dossier" | "/api/v1/graph/neighborhood" | "/api/v1/proposal" => {
            vec![("ref", "component:default/d".to_owned())]
        }
        "/api/v1/proposal/package" => vec![("id", COMPLETE.to_owned())],
        "/api/v1/results" => vec![("proposal", COMPLETE.to_owned())],
        "/api/v1/graph/path" => vec![
            ("from", "component:default/a".to_owned()),
            ("to", "component:default/d".to_owned()),
        ],
        "/api/v1/snapshots/diff" => vec![
            ("from", served.ids[0].to_string()),
            ("to", served.ids[1].to_string()),
        ],
        "/api/v1/whatif" => vec![("remove", "component:default/b".to_owned())],
        other => panic!("no sample request for the route {other}: add one to `sample`"),
    };
    pairs
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// A path and the parameters of its query, as a URI.
fn uri(path: &str, pairs: &[(String, String)]) -> String {
    if pairs.is_empty() {
        return path.to_owned();
    }
    let query: Vec<String> = pairs
        .iter()
        .map(|(name, value)| format!("{name}={}", encoded(value)))
        .collect();
    format!("{path}?{}", query.join("&"))
}

/// The same parameters with `name` set to `value`, in place of what it was.
fn with(pairs: &[(String, String)], name: &str, value: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = pairs
        .iter()
        .filter(|(given, _)| given != name)
        .cloned()
        .collect();
    pairs.push((name.to_owned(), value.to_owned()));
    pairs
}

/// The media type of an answer, without its parameters.
fn media_type(answer: &Answer) -> String {
    answer
        .header("content-type")
        .expect("a content type")
        .split(';')
        .next()
        .expect("a media type")
        .trim()
        .to_owned()
}

// ---------------------------------------------------------------------------------------
// Helpers: a validator of the JSON Schema the document uses
// ---------------------------------------------------------------------------------------

/// What a validation found, and what it went through.
#[derive(Debug, Default)]
struct Outcome {
    /// What the value holds that the schema does not allow, each with where.
    errors: Vec<String>,
    /// The names of the component schemas a value was held to.
    visited: BTreeSet<String>,
    /// The alternatives of a `oneOf` a value matched: the component schema that holds the
    /// `oneOf`, where in it (see [`alternatives_of`]), and the position of the alternative.
    alternatives: BTreeSet<(String, String, usize)>,
}

impl Outcome {
    fn merge(&mut self, other: Self) {
        self.errors.extend(other.errors);
        self.visited.extend(other.visited);
        self.alternatives.extend(other.alternatives);
    }
}

/// Holds values to the schemas of one document.
///
/// It understands the keywords the document uses and fails on any other, so that nothing
/// is skipped in silence. It is stricter than JSON Schema in one way: an object schema
/// that names its `properties` and says nothing of `additionalProperties` is closed, so a
/// member a response holds and the document does not name is an error. It does not hold a
/// string to a `pattern` other than the one of a snapshot id, nor a number to its `format`
/// beyond integer or not.
struct Validator<'a> {
    document: &'a Value,
}

impl<'a> Validator<'a> {
    fn new(document: &'a Value) -> Self {
        Self { document }
    }

    /// Holds `value` to `schema`.
    fn validate(&self, schema: &Value, value: &Value) -> Outcome {
        let mut outcome = Outcome::default();
        self.check(schema, value, "$", ("", ""), &mut outcome);
        outcome
    }

    fn check(
        &self,
        schema: &Value,
        value: &Value,
        at: &str,
        within: (&str, &str),
        out: &mut Outcome,
    ) {
        let Some(schema) = schema.as_object() else {
            out.errors
                .push(format!("{at}: a schema that is not an object"));
            return;
        };
        if let Some(reference) = schema.get("$ref") {
            let reference = reference.as_str().expect("a $ref is a string");
            let name = reference
                .strip_prefix("#/components/schemas/")
                .unwrap_or_else(|| panic!("{at}: a $ref outside the schemas: {reference}"));
            let target = &self.document["components"]["schemas"][name];
            assert!(target.is_object(), "{at}: $ref to no schema: {name}");
            out.visited.insert(name.to_owned());
            self.check(target, value, at, (name, ""), out);
            return;
        }
        for (keyword, rule) in schema {
            match keyword.as_str() {
                // Said to people, or to a client that builds a request.
                "description" | "example" | "default" | "format" | "title" => {}
                "type" => {
                    let allowed: Vec<&str> = match rule {
                        Value::String(one) => vec![one.as_str()],
                        Value::Array(several) => several
                            .iter()
                            .map(|one| one.as_str().expect("a type name"))
                            .collect(),
                        _ => panic!("{at}: a type that is neither a name nor a list"),
                    };
                    if !allowed.iter().any(|name| is_type(value, name)) {
                        out.errors
                            .push(format!("{at}: {value} is not of type {allowed:?}"));
                    }
                }
                "enum" => {
                    if !rule.as_array().expect("an enum").contains(value) {
                        out.errors
                            .push(format!("{at}: {value} is not one of {rule}"));
                    }
                }
                "required" => {
                    if let Some(object) = value.as_object() {
                        for name in rule.as_array().expect("required names") {
                            let name = name.as_str().expect("a name");
                            if !object.contains_key(name) {
                                out.errors.push(format!("{at}: `{name}` is required"));
                            }
                        }
                    }
                }
                "properties" => {
                    let Some(object) = value.as_object() else {
                        continue;
                    };
                    let properties = rule.as_object().expect("properties");
                    for (name, member) in object {
                        match properties.get(name) {
                            Some(property) => {
                                let inside = format!("{}/{name}", within.1);
                                self.check(
                                    property,
                                    member,
                                    &format!("{at}.{name}"),
                                    (within.0, &inside),
                                    out,
                                );
                            }
                            // Closed, unless the schema says what else it holds.
                            None if !schema.contains_key("additionalProperties") => {
                                out.errors
                                    .push(format!("{at}: `{name}` is not a documented member"));
                            }
                            None => {}
                        }
                    }
                }
                "additionalProperties" => {
                    let Some(object) = value.as_object() else {
                        continue;
                    };
                    let named = schema.get("properties").and_then(Value::as_object);
                    for (name, member) in object {
                        if named.is_some_and(|named| named.contains_key(name)) {
                            continue;
                        }
                        match rule {
                            Value::Bool(false) => out
                                .errors
                                .push(format!("{at}: `{name}` is not a documented member")),
                            Value::Bool(true) => {}
                            _ => {
                                let inside = format!("{}/*", within.1);
                                self.check(
                                    rule,
                                    member,
                                    &format!("{at}.{name}"),
                                    (within.0, &inside),
                                    out,
                                );
                            }
                        }
                    }
                }
                "propertyNames" => {
                    assert_eq!(rule, &json!({"type": "string"}), "{at}: propertyNames");
                }
                "items" => {
                    if let Some(items) = value.as_array() {
                        for (position, item) in items.iter().enumerate() {
                            let inside = format!("{}[]", within.1);
                            self.check(
                                rule,
                                item,
                                &format!("{at}[{position}]"),
                                (within.0, &inside),
                                out,
                            );
                        }
                    }
                }
                "const" => {
                    if value != rule {
                        out.errors.push(format!("{at}: {value} is not {rule}"));
                    }
                }
                "minItems" => {
                    let least = rule.as_u64().expect("a count");
                    if value
                        .as_array()
                        .is_some_and(|items| (items.len() as u64) < least)
                    {
                        out.errors.push(format!("{at}: fewer than {least} items"));
                    }
                }
                "maxItems" => {
                    let most = rule.as_u64().expect("a count");
                    if value
                        .as_array()
                        .is_some_and(|items| items.len() as u64 > most)
                    {
                        out.errors.push(format!("{at}: more than {most} items"));
                    }
                }
                "minimum" | "maximum" => {
                    let bound = rule.as_f64().expect("a bound");
                    if let Some(number) = value.as_f64() {
                        let outside = if keyword == "minimum" {
                            number < bound
                        } else {
                            number > bound
                        };
                        if outside {
                            out.errors
                                .push(format!("{at}: {number} is beyond the {keyword} {bound}"));
                        }
                    }
                }
                "minLength" | "maxLength" => {
                    let bound = rule.as_u64().expect("a length");
                    if let Some(text) = value.as_str() {
                        let length = text.chars().count() as u64;
                        let outside = if keyword == "minLength" {
                            length < bound
                        } else {
                            length > bound
                        };
                        if outside {
                            out.errors
                                .push(format!("{at}: a length of {length}, {keyword} {bound}"));
                        }
                    }
                }
                // Held by the tests of the published schema, in `target-proposal`.
                "pattern" if within.0 == "ProposalProbe" => {}
                "pattern" if within.0 == "ExperimentResultRunWorkload" => {
                    let text = value.as_str().unwrap_or_default();
                    // The kind of the workload, and its name.
                    let taken = if rule == "^[A-Za-z]{1,63}$" {
                        (1..=63).contains(&text.len())
                            && text.bytes().all(|byte| byte.is_ascii_alphabetic())
                    } else {
                        target_proposal::label_selector::is_dns_subdomain(text)
                    };
                    if !taken {
                        out.errors.push(format!("{at}: `{text}` is not {rule}"));
                    }
                }
                "pattern" => {
                    assert_eq!(
                        rule, "^[0-9a-f]{64}$",
                        "{at}: a pattern this file cannot hold"
                    );
                    if let Some(text) = value.as_str() {
                        let hexadecimal = text
                            .bytes()
                            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
                        if text.len() != 64 || !hexadecimal {
                            out.errors
                                .push(format!("{at}: `{text}` is not a snapshot id"));
                        }
                    }
                }
                "oneOf" => {
                    let alternatives = rule.as_array().expect("alternatives");
                    let mut matched = Vec::new();
                    let mut refusals = Vec::new();
                    for (position, alternative) in alternatives.iter().enumerate() {
                        let mut tried = Outcome::default();
                        self.check(alternative, value, at, within, &mut tried);
                        if tried.errors.is_empty() {
                            matched.push((position, tried));
                        } else {
                            refusals.push(format!("[{position}] {}", tried.errors.join("; ")));
                        }
                    }
                    match matched.len() {
                        1 => {
                            let (position, tried) = matched.remove(0);
                            out.alternatives.insert((
                                within.0.to_owned(),
                                within.1.to_owned(),
                                position,
                            ));
                            out.merge(tried);
                        }
                        0 => out.errors.push(format!(
                            "{at}: no alternative of the oneOf holds: {}",
                            refusals.join(" | ")
                        )),
                        several => out.errors.push(format!(
                            "{at}: {several} alternatives of the oneOf hold, and one must"
                        )),
                    }
                }
                "allOf" => {
                    for part in rule.as_array().expect("parts") {
                        self.check(part, value, at, within, out);
                    }
                }
                other => panic!("{at}: the validator of this file does not know `{other}`"),
            }
        }
    }
}

/// Every alternative of every `oneOf` of a component schema: where the `oneOf` is in the
/// schema, as the validator names it (`/member` for a member, `[]` for the items of a list,
/// `/*` for the values of a map), and the position of the alternative.
fn alternatives_of(schema: &Value, within: &str, found: &mut Vec<(String, usize)>) {
    let Some(object) = schema.as_object() else {
        return;
    };
    for (keyword, rule) in object {
        match keyword.as_str() {
            "properties" => {
                for (name, member) in rule.as_object().expect("properties") {
                    alternatives_of(member, &format!("{within}/{name}"), found);
                }
            }
            "items" => alternatives_of(rule, &format!("{within}[]"), found),
            "additionalProperties" => alternatives_of(rule, &format!("{within}/*"), found),
            "oneOf" => {
                for (position, alternative) in rule.as_array().expect("parts").iter().enumerate() {
                    found.push((within.to_owned(), position));
                    alternatives_of(alternative, within, found);
                }
            }
            "allOf" => {
                for part in rule.as_array().expect("parts") {
                    alternatives_of(part, within, found);
                }
            }
            _ => {}
        }
    }
}

fn is_type(value: &Value, name: &str) -> bool {
    match name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        other => panic!("a type the validator of this file does not know: {other}"),
    }
}

/// The schema an operation documents for a status and a media type.
fn response_schema<'a>(document: &'a Value, path: &str, status: u16, media: &str) -> &'a Value {
    let response = &operation(document, path)["responses"][status.to_string()];
    assert!(response.is_object(), "{path} documents no {status}");
    let schema = &response["content"][media]["schema"];
    assert!(
        schema.is_object(),
        "{path} documents no {media} body for its {status}"
    );
    schema
}

/// Holds an answer to what its operation documents for its status and media type, and
/// gives what the validation went through.
fn hold(document: &Value, path: &str, answer: &Answer, what: &str) -> Outcome {
    let media = media_type(answer);
    let schema = response_schema(document, path, answer.status.as_u16(), &media);
    let outcome = Validator::new(document).validate(schema, &answer.json());
    assert!(
        outcome.errors.is_empty(),
        "{what}: the {} of {path} is not what the document describes:\n{}",
        answer.status,
        outcome.errors.join("\n")
    );
    outcome
}

// ---------------------------------------------------------------------------------------
// Requirement: OpenAPI document matches the handlers
// ---------------------------------------------------------------------------------------

/// The first line two texts differ at, for a failure a person can read.
fn first_difference(served: &str, committed: &str) -> String {
    let mut committed_lines = committed.lines();
    for (number, line) in served.lines().enumerate() {
        match committed_lines.next() {
            Some(same) if same == line => {}
            other => {
                return format!(
                    "line {}:\n  generated: {line}\n  committed: {}",
                    number + 1,
                    other.unwrap_or("(nothing: the committed copy ends here)")
                );
            }
        }
    }
    "the committed copy goes on after the generated document ends".to_owned()
}

#[tokio::test]
async fn served_document_equals_the_committed_copy() {
    let served = chain();
    let answer = served.get(OPENAPI).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert_eq!(answer.header("content-type"), Some("application/json"));
    let generated = answer.text();
    // What is served is what the binary generates, and it is JSON.
    assert_eq!(generated, document_json());
    let _: Value = serde_json::from_str(&generated).expect("JSON");

    let path = committed_path();
    // Never on its own: only when asked, by `mise run openapi`.
    if std::env::var_os(UPDATE).is_some_and(|value| value == "1") {
        fs::create_dir_all(path.parent().expect("a directory")).expect("the directory");
        fs::write(&path, &generated).expect("the committed copy is written");
        return;
    }
    let committed = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "the committed OpenAPI document cannot be read at {} ({error}); write it with \
             `mise run openapi`, then commit it",
            path.display()
        )
    });
    assert!(
        generated == committed,
        "the OpenAPI document the handlers generate is not the committed copy, {}.\nA handler, \
         a parameter or a response type changed. If the change is meant, regenerate the copy \
         with `mise run openapi` ({UPDATE}=1 cargo test -p target-cli --test serve_openapi \
         served_document_equals_the_committed_copy), read the diff, and commit it: the \
         Backstage plugin generates its types from that file.\nFirst difference at {}",
        path.display(),
        first_difference(&generated, &committed)
    );
}

#[tokio::test]
async fn document_lists_the_served_routes_only() {
    let served = chain();
    let document: Value = served.json(OPENAPI).await;

    // The paths are the routes of the router, both ways, and the endpoint set of the spec.
    let routes = routes::api_v1();
    assert_eq!(
        route_differences(&routes, &document),
        (Vec::new(), Vec::new()),
        "(served and not documented, documented and not served)"
    );
    assert_eq!(documented_paths(&document), ENDPOINT_SET);
    assert_eq!(routes.paths(), ENDPOINT_SET);

    // Each with a `get` operation and no other method, and an operation id of its own.
    let mut ids = BTreeSet::new();
    for path in documented_paths(&document) {
        let item = document["paths"][&path].as_object().expect("a path item");
        assert_eq!(item.keys().collect::<Vec<_>>(), ["get"], "{path}");
        let id = item["get"]["operationId"]
            .as_str()
            .expect("an operation id");
        assert!(ids.insert(id.to_owned()), "{id} names two operations");
    }

    // What is documented is routed: the service answers every path, and no other.
    for path in documented_paths(&document) {
        let answer = served.get(&uri(&path, &sample(&served, &path))).await;
        assert_eq!(answer.status, 200, "{path}: {}", answer.text());
    }
    let unknown = served.get("/api/v1/openapi.yaml").await.assert_problem(404);
    assert_eq!(unknown["type"], "urn:target:problem:route-not-found");

    // The limits the scenario names.
    let limit = &parameter(&document, "/api/v1/targets", "limit")["schema"];
    assert_eq!(limit["default"], 50);
    assert_eq!(limit["minimum"], 1);
    assert_eq!(limit["maximum"], 500);
    let depth = &parameter(&document, "/api/v1/graph/neighborhood", "depth")["schema"];
    assert_eq!(depth["minimum"], 1);
    assert_eq!(depth["maximum"], 3);
}

/// The comparison of `document_lists_the_served_routes_only` can fail, both ways: a route
/// the router serves and the document does not describe, and a path the document describes
/// and the router does not serve.
#[test]
fn a_route_that_is_not_documented_and_a_path_that_is_not_served_are_both_found() {
    let document = document();
    let with_one_more = routes::api_v1().get("/undocumented", || async { "served" });
    assert_eq!(
        route_differences(&with_one_more, &document),
        (vec!["/api/v1/undocumented".to_owned()], Vec::new())
    );

    let mut with_a_ghost = document.clone();
    with_a_ghost["paths"]["/api/v1/ghost"] = json!({"get": {}});
    assert_eq!(
        route_differences(&routes::api_v1(), &with_a_ghost),
        (Vec::new(), vec!["/api/v1/ghost".to_owned()])
    );

    // And a route that is described under another path than it is served at.
    let moved = Routes::new().get("/target", || async { "served" });
    let mut one_path = json!({"paths": {}});
    one_path["paths"]["/api/v1/targets"] = json!({"get": {}});
    assert_eq!(
        route_differences(&moved, &one_path),
        (
            vec!["/api/v1/target".to_owned()],
            vec!["/api/v1/targets".to_owned()]
        )
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Proposal schema in the OpenAPI document
// ---------------------------------------------------------------------------------------

/// The committed JSON Schema of a proposal.
fn published_schema() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../schemas/resilience-experiment-proposal.schema.json");
    serde_json::from_str(&fs::read_to_string(path).expect("the committed schema")).expect("JSON")
}

/// The schemas of the document that no derive gives: those of the proposal.
fn spliced_schemas(document: &Value) -> BTreeMap<String, Value> {
    let derived = target_cli::serve::openapi::document()
        .components
        .expect("the components")
        .schemas;
    document["components"]["schemas"]
        .as_object()
        .expect("the schemas")
        .iter()
        .filter(|(name, _)| !derived.contains_key(*name))
        .map(|(name, schema)| (name.clone(), schema.clone()))
        .collect()
}

/// The JSON Schema of a result, which no file publishes.
fn result_schema() -> Value {
    let schema = target_proposal::result_schema_json().expect("the schema of a result");
    serde_json::from_str(&schema).expect("JSON")
}

/// The definitions of a JSON Schema file, named and referred to as the document does.
fn as_components(name: &str, schema: &Value) -> BTreeMap<String, Value> {
    let text = schema
        .to_string()
        .replace("#/$defs/", &format!("#/components/schemas/{name}"));
    let mut root: Value = serde_json::from_str(&text).expect("JSON");
    let root_members = root.as_object_mut().expect("a schema");
    root_members.remove("$schema").expect("a dialect");
    let definitions = root_members.remove("$defs").expect("the definitions");
    let mut all: BTreeMap<String, Value> = definitions
        .as_object()
        .expect("the definitions")
        .iter()
        .map(|(own, definition)| (format!("{name}{own}"), definition.clone()))
        .collect();
    all.insert(name.to_owned(), root);
    all
}

#[test]
fn one_description_of_the_proposal() {
    let mut spliced = spliced_schemas(&document());
    spliced.retain(|name, _| !name.starts_with("ExperimentResult"));
    let published = published_schema();
    assert_eq!(spliced, as_components("Proposal", &published));

    // Once a field changes in one and not in the other, they are no longer equal.
    let mut renamed = published.clone();
    renamed["properties"]["surprise"] = json!({"type": "string"});
    assert_ne!(spliced, as_components("Proposal", &renamed));
    let mut retyped = published;
    retyped["$defs"]["Origin"]["properties"]["snapshotId"]["type"] = json!("integer");
    assert_ne!(spliced, as_components("Proposal", &retyped));
}

/// The document is what the handlers and the response types give, and the schemas of the
/// proposal beside them: none takes the name of another type.
#[tokio::test]
async fn routes_documented() {
    let served = chain().json(OPENAPI).await;
    for (route, parameter) in [
        ("/api/v1/proposals", "ref"),
        ("/api/v1/proposal", "id"),
        ("/api/v1/proposal/package", "id"),
        ("/api/v1/results", "proposal"),
    ] {
        let methods: Vec<&String> = served["paths"][route]
            .as_object()
            .unwrap_or_else(|| panic!("{route} is documented"))
            .keys()
            .collect();
        assert_eq!(methods, ["get"], "{route}");
        assert!(
            parameters(&served, route)
                .iter()
                .any(|documented| documented["name"] == parameter),
            "{route}: `{parameter}`"
        );
    }
}

/// `docs/reference/http-api.md` names every route of the contract.
#[test]
fn the_reference_lists_every_route() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/http-api.md");
    let page = fs::read_to_string(page).expect("the reference");
    for route in ENDPOINT_SET {
        assert!(page.contains(&format!("| `{route}` |")), "{route}");
    }
}

#[test]
fn one_description_of_a_result() {
    let mut spliced = spliced_schemas(&document());
    spliced.retain(|name, _| name.starts_with("ExperimentResult"));
    assert_eq!(spliced, as_components("ExperimentResult", &result_schema()));
}

#[test]
fn the_splice_changes_nothing_else() {
    let mut document = document();
    let spliced = spliced_schemas(&document);
    assert_eq!(
        spliced.len(),
        as_components("Proposal", &published_schema()).len()
            + as_components("ExperimentResult", &result_schema()).len()
    );
    let schemas = document["components"]["schemas"]
        .as_object_mut()
        .expect("the schemas");
    schemas.retain(|name, _| !spliced.contains_key(name));
    assert_eq!(
        document,
        serde_json::to_value(target_cli::serve::openapi::document()).expect("JSON")
    );
}

// ---------------------------------------------------------------------------------------
// Requirement: Bearer token authentication
// ---------------------------------------------------------------------------------------

fn with_token() -> Served {
    let mut served = Served::with(Settings {
        token: ApiToken::from_value(Some(TOKEN.into())),
        ..Settings::default()
    });
    served.ingest(&fixture_dir("star"));
    served.ingest(&fixture_dir("linear-chain"));
    served
}

#[tokio::test]
async fn the_document_is_behind_the_token() {
    let served = with_token();
    let refused = served.get(OPENAPI).await;
    refused.assert_problem(401);
    assert!(!refused.text().contains("openapi"));
    let wrong = get_with_token(&served.app, OPENAPI, "another-token").await;
    wrong.assert_problem(401);
    let answer = get_with_token(&served.app, OPENAPI, TOKEN).await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.text(), document_json());
}

#[test]
fn every_operation_requires_the_bearer_token() {
    let document = document();
    let scheme = &document["components"]["securitySchemes"]["bearer"];
    assert_eq!(scheme["type"], "http");
    assert_eq!(scheme["scheme"], "bearer");
    // Required once, for the whole document, and no operation says otherwise.
    assert_eq!(document["security"], json!([{"bearer": []}]));
    for path in documented_paths(&document) {
        assert!(
            operation(&document, &path).get("security").is_none(),
            "{path} sets a security requirement of its own"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Contract: a real response validates against the documented schema
// ---------------------------------------------------------------------------------------

/// The fixtures of the repository, by name.
fn fixture_names() -> Vec<String> {
    let root = fixture_dir("star");
    let root = root.parent().expect("the fixtures directory");
    let mut names: Vec<String> = fs::read_dir(root)
        .expect("the fixtures directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.join("entities.yaml").is_file())
        // Not `real-catalog`: its analysis and its hundreds of dossiers take minutes in a test
        // build, and a schema is held as well by the small fixtures.
        .filter(|path| !path.ends_with("real-catalog"))
        .map(|path| {
            path.file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// The schema of a proposal.
const PROPOSAL_REF: &str = "#/components/schemas/Proposal";

/// The valid proposals of `fixtures/proposals`, each by its file name.
fn proposal_fixtures() -> BTreeMap<String, Value> {
    let directory = fixture_dir("star").join("../../proposals");
    let proposals: BTreeMap<String, Value> = fs::read_dir(directory)
        .expect("the proposal fixtures")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.is_file())
        .filter_map(|path| {
            let text = fs::read_to_string(&path).expect("a file");
            // JSON is YAML.
            let proposal = Proposal::from_yaml(&text).ok()?;
            proposal.validate().ok()?;
            Some((
                path.file_name()?.to_string_lossy().into_owned(),
                serde_json::to_value(proposal).expect("JSON"),
            ))
        })
        .collect();
    assert!(proposals.len() > 10, "{:?}", proposals.keys());
    proposals
}

/// A proposals directory that holds what `stored` does and more: every golden result of a run,
/// one with the time of its run, one whose proposal is not there, two files with one id, and
/// one proposal whose label is lost in another snapshot.
fn stored_in_every_shape() -> TempDir {
    let directory = TempDir::new();
    let path = directory.data_dir();
    fs::create_dir(&path).expect("a directory");
    let copy = |source: PathBuf, name: &str| {
        fs::copy(source, path.join(name)).expect("a copy");
    };
    let runs = fixture_dir("../litmus/results");
    let sources = fs::read_dir(runs)
        .expect("the golden results")
        .map(|run| run.expect("an entry").path())
        .chain([stored_dir("stored")]);
    for source in sources {
        for file in fs::read_dir(source).expect("a directory") {
            let file = file.expect("an entry").path();
            let name = file.file_name().expect("a name").to_owned();
            copy(file, name.to_str().expect("UTF-8"));
        }
    }
    // Two files with one id, and one whose label is lost in `workload-hints-changed`.
    let drafts = fixture_dir("../proposals/drafts/workload-hints");
    for name in ["one.yaml", "two.yaml"] {
        copy(drafts.join("component-default-hub-both.yaml"), name);
    }
    copy(drafts.join("component-default-hub-id.yaml"), "lost.yaml");

    let golden = stored_dir("stored").join("tgt-hub-selector-97126965a5.ca051a205c4e.result.yaml");
    let golden = ExperimentResult::from_yaml(&fs::read_to_string(golden).expect("a file"))
        .expect("a result");
    let mut timed = golden.clone();
    timed.time = RunTime::from_engine("2026-01-31T12:00:00Z").expect("a time");
    let mut alone = golden;
    alone.proposal_id = "tgt-nobody-0000000000".to_owned();
    for result in [timed, alone] {
        let name = result.file_name().expect("a name");
        fs::write(path.join(name), result.to_yaml().expect("YAML")).expect("written");
    }
    directory
}

/// The component schemas no response of `every_endpoint_answers_what_its_schema_documents`
/// is held to, and why. The test fails when this list is not exactly what it leaves out.
const NOT_EXERCISED: [(&str, &str); 2] = [
    (
        "Problem",
        "no 200 holds one: held by `problem_responses_are_documented_where_they_are_returned`",
    ),
    (
        "SchemaVersionChange",
        "a diff holds one when two snapshots differ in model schema version, and this build \
         writes one version only",
    ),
];

/// The alternatives of a `oneOf` no response of the fixtures matches: the schema, where in
/// it, the position of the alternative, and what it is.
const ALTERNATIVES_NOT_EXERCISED: [(&str, &str, usize, &str); 2] = [
    (
        "Diff",
        "/schemaVersion",
        0,
        "a SchemaVersionChange in place of null: see NOT_EXERCISED",
    ),
    (
        "ProposalFaultScope",
        "",
        1,
        "a share of the pods: no draft asks for it, and no proposal file of the fixtures",
    ),
];

#[tokio::test]
async fn every_endpoint_answers_what_its_schema_documents() {
    let document = document();
    let names = fixture_names();
    assert!(names.len() >= 10, "the fixtures are found: {names:?}");
    let mut seen = Outcome::default();
    let stored = stored_in_every_shape();
    let mut served = Served::storing(&[], &stored.data_dir(), &["kind-test"]);
    let ids = [COMPLETE, ONE_INFERRED];

    for name in &names {
        served.ingest(&fixture_dir(name));
        for path in [
            "/api/v1/coverage",
            "/api/v1/graph/overview",
            "/api/v1/proposals",
            "/api/v1/snapshots",
        ] {
            seen.merge(hold(&document, path, &served.get(path).await, name));
        }
        for id in ids {
            let one = served.get(&format!("/api/v1/proposal?id={id}")).await;
            seen.merge(hold(&document, "/api/v1/proposal", &one, id));
            for path in [
                format!("/api/v1/proposal/package?id={id}"),
                format!("/api/v1/results?proposal={id}"),
            ] {
                let route = path.split('?').next().expect("a route");
                seen.merge(hold(&document, route, &served.get(&path).await, id));
            }
            // The payload of an envelope is written in it: held to its own schema too.
            let package = served
                .json(&format!("/api/v1/proposal/package?id={id}"))
                .await;
            let payload = json!({"$ref": "#/components/schemas/PackageAnswer"});
            let held = Validator::new(&document).validate(&payload, &package["data"]);
            assert_eq!(held.errors, Vec::<String>::new(), "{id}");
            seen.merge(held);
        }
        let targets = served.get("/api/v1/targets?limit=500").await;
        seen.merge(hold(&document, "/api/v1/targets", &targets, name));
        let targets = targets.json();
        let refs: Vec<String> = targets["data"]["targets"]
            .as_array()
            .expect("the rows")
            .iter()
            .map(|row| row["ref"].as_str().expect("a ref").to_owned())
            .collect();
        assert!(!refs.is_empty(), "{name} has targets");
        // A second page, where the fixture has one: the cursor is part of the document.
        if let Some(cursor) =
            served.json("/api/v1/targets?limit=1").await["data"]["nextCursor"].as_str()
        {
            let page = served
                .get(&format!("/api/v1/targets?limit=1&cursor={cursor}"))
                .await;
            seen.merge(hold(&document, "/api/v1/targets", &page, name));
        }

        let mut edges = BTreeSet::new();
        for entity in &refs {
            let what = format!("{name}, {entity}");
            let asked = encoded(entity);
            let dossier = served.get(&format!("/api/v1/dossier?ref={asked}")).await;
            seen.merge(hold(&document, "/api/v1/dossier", &dossier, &what));

            // The Markdown form: its media type and its header are documented too.
            let markdown = served
                .get(&format!("/api/v1/dossier?ref={asked}&format=md"))
                .await;
            assert_eq!(markdown.status, 200, "{what}");
            let documented = &operation(&document, "/api/v1/dossier")["responses"]["200"];
            assert_eq!(
                documented["content"][media_type(&markdown)]["schema"]["type"],
                "string"
            );
            assert!(markdown.header("x-target-snapshot").is_some());
            assert!(documented["headers"]["X-Target-Snapshot"].is_object());

            // The draft or the refusal under every label, carried or not, and by default.
            for label in LabelId::ALL
                .iter()
                .map(|label| format!("&label={}", label.id()))
                .chain([String::new()])
            {
                let draft = served
                    .get(&format!("/api/v1/proposal?ref={asked}{label}"))
                    .await;
                seen.merge(hold(&document, "/api/v1/proposal", &draft, &what));
                // The envelope writes the answer in full: here is its own schema.
                let answer = json!({"$ref": "#/components/schemas/DraftAnswer"});
                let outcome = Validator::new(&document).validate(&answer, &draft.json()["data"]);
                assert!(outcome.errors.is_empty(), "{what}: {:?}", outcome.errors);
                seen.merge(outcome);
                if draft.json()["data"]["outcome"] != "draft" {
                    continue;
                }
                let yaml = served
                    .get(&format!("/api/v1/proposal?ref={asked}{label}&format=yaml"))
                    .await;
                assert_eq!(yaml.status, 200, "{what}");
                let documented = &operation(&document, "/api/v1/proposal")["responses"]["200"];
                assert_eq!(
                    documented["content"][media_type(&yaml)]["schema"]["type"],
                    "string"
                );
                assert!(yaml.header("x-target-snapshot").is_some());
                assert!(documented["headers"]["X-Target-Snapshot"].is_object());
            }

            for depth in [1, MAX_DEPTH] {
                let neighborhood = served
                    .get(&format!(
                        "/api/v1/graph/neighborhood?ref={asked}&depth={depth}"
                    ))
                    .await;
                seen.merge(hold(
                    &document,
                    "/api/v1/graph/neighborhood",
                    &neighborhood,
                    &what,
                ));
                for edge in neighborhood.json()["data"]["edges"]
                    .as_array()
                    .expect("the edges")
                {
                    edges.insert(edge["id"].as_str().expect("an edge id").to_owned());
                }
            }

            // Found or not, both are a `200`: one way, then the other.
            for (from, to) in [(&refs[0], entity), (entity, &refs[0])] {
                let path = served
                    .get(&format!(
                        "/api/v1/graph/path?from={}&to={}",
                        encoded(from),
                        encoded(to)
                    ))
                    .await;
                seen.merge(hold(&document, "/api/v1/graph/path", &path, &what));
            }

            for recompute in ["false", "true"] {
                let whatif = served
                    .get(&format!(
                        "/api/v1/whatif?remove={asked}&recomputeBetweenness={recompute}"
                    ))
                    .await;
                seen.merge(hold(&document, "/api/v1/whatif", &whatif, &what));
            }
        }
        for edge in &edges {
            let whatif = served
                .get(&format!(
                    "/api/v1/whatif?removeEdge={}&recomputeBetweenness=true",
                    encoded(edge)
                ))
                .await;
            seen.merge(hold(&document, "/api/v1/whatif", &whatif, edge));
            let refusal = served
                .get(&format!("/api/v1/proposal?edge={}", encoded(edge)))
                .await;
            seen.merge(hold(&document, "/api/v1/proposal", &refusal, edge));
        }
    }

    // Every stored snapshot against the one before, and against itself.
    for pair in served.ids.windows(2) {
        for (from, to) in [
            (&pair[0], &pair[1]),
            (&pair[1], &pair[0]),
            (&pair[0], &pair[0]),
        ] {
            let diff = served
                .get(&format!("/api/v1/snapshots/diff?from={from}&to={to}"))
                .await;
            seen.merge(hold(&document, "/api/v1/snapshots/diff", &diff, "a diff"));
        }
    }

    // Without a proposals directory.
    let without = Served::fixtures(&["star"]);
    let path = "/api/v1/proposals";
    seen.merge(hold(
        &document,
        path,
        &without.get(path).await,
        "no directory",
    ));

    let results = without
        .get(&format!("/api/v1/results?proposal={COMPLETE}"))
        .await;
    seen.merge(hold(&document, "/api/v1/results", &results, "no directory"));

    // The proposal files of the fixtures: a draft holds only some shapes of a proposal.
    for (name, proposal) in proposal_fixtures() {
        let outcome = Validator::new(&document).validate(&json!({"$ref": PROPOSAL_REF}), &proposal);
        assert!(outcome.errors.is_empty(), "{name}: {:?}", outcome.errors);
        seen.merge(outcome);
    }

    // The document itself: JSON, and an OpenAPI document by its first member.
    let itself = served.get(OPENAPI).await;
    seen.merge(hold(&document, OPENAPI, &itself, "the document"));
    assert!(itself.json()["openapi"].is_string());

    // What the fixtures did not exercise is said, exactly.
    let schemas = document["components"]["schemas"]
        .as_object()
        .expect("the schemas");
    // The payload of an envelope is written in it, not referred to: a response held to the
    // envelope was held to its payload.
    let mut payloads = Vec::new();
    for name in seen
        .visited
        .iter()
        .filter(|name| name.contains("Envelope_"))
    {
        let data = &schemas[name]["properties"]["data"];
        payloads.push(data);
        payloads.push(&data["items"]);
    }
    let left_out: Vec<&str> = schemas
        .iter()
        .filter(|(name, schema)| !seen.visited.contains(*name) && !payloads.contains(schema))
        .map(|(name, _)| name.as_str())
        .collect();
    let known: Vec<&str> = NOT_EXERCISED.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        left_out, known,
        "the component schemas no response was held to: update NOT_EXERCISED with the reason, \
         or exercise them"
    );
    let mut alternatives_left_out = Vec::new();
    for (name, schema) in schemas {
        let mut all = Vec::new();
        alternatives_of(schema, "", &mut all);
        for (within, position) in all {
            if !seen
                .alternatives
                .contains(&(name.clone(), within.clone(), position))
            {
                alternatives_left_out.push((name.clone(), within, position));
            }
        }
    }
    let known: Vec<(String, String, usize)> = ALTERNATIVES_NOT_EXERCISED
        .iter()
        .map(|(name, within, position, _)| ((*name).to_owned(), (*within).to_owned(), *position))
        .collect();
    assert_eq!(
        alternatives_left_out, known,
        "the alternatives of a oneOf no response matched: update ALTERNATIVES_NOT_EXERCISED \
         with what they are, or exercise them"
    );
}

/// The validation of `every_endpoint_answers_what_its_schema_documents` can fail: a real
/// response that is changed is refused, whatever the change.
#[tokio::test]
async fn the_validator_refuses_what_a_schema_does_not_allow() {
    let document = document();
    let served = Served::fixtures(&["shared-database"]);
    let schema = response_schema(&document, "/api/v1/targets", 200, "application/json");
    let validator = Validator::new(&document);
    let body = served.json("/api/v1/targets").await;
    assert!(validator.validate(schema, &body).errors.is_empty());

    let refused = |change: &dyn Fn(&mut Value), what: &str| {
        let mut changed = body.clone();
        change(&mut changed);
        let errors = validator.validate(schema, &changed).errors;
        assert!(errors.len() == 1, "{what}: {errors:?}");
        errors.join("")
    };
    let missing = refused(
        &|body| {
            body["snapshot"]
                .as_object_mut()
                .expect("the snapshot")
                .remove("toolVersion");
        },
        "a required member that is missing",
    );
    assert!(missing.contains("`toolVersion` is required"), "{missing}");
    let renamed = refused(
        &|body| body["data"]["targets"][0]["blast_radius"] = json!(1),
        "a member the document does not name",
    );
    assert!(
        renamed.contains("`blast_radius` is not a documented member"),
        "{renamed}"
    );
    let mistyped = refused(
        &|body| body["data"]["matched"] = json!("four"),
        "a member of another type",
    );
    assert!(mistyped.contains("$.data.matched"), "{mistyped}");
    let null = refused(
        &|body| body["data"]["targets"][0]["ref"] = Value::Null,
        "a null where none is documented",
    );
    assert!(null.contains("$.data.targets[0].ref"), "{null}");
    let outside = refused(
        &|body| body["data"]["query"]["sort"] = json!("score"),
        "a value outside an enum",
    );
    assert!(outside.contains("is not one of"), "{outside}");
    let negative = refused(
        &|body| body["data"]["total"] = json!(-1),
        "a count below its minimum",
    );
    assert!(negative.contains("minimum"), "{negative}");
    let id = refused(
        &|body| body["snapshot"]["id"] = json!("latest"),
        "a snapshot id that is not one",
    );
    assert!(id.contains("is not a snapshot id"), "{id}");

    // An alternative of a oneOf: an evidence with the members of no kind.
    let label = body["data"]["targets"]
        .as_array()
        .expect("the rows")
        .iter()
        .position(|row| row["labels"].as_array().is_some_and(|all| !all.is_empty()))
        .expect("a labelled target in shared-database");
    let evidence = refused(
        &|body| {
            body["data"]["targets"][label]["labels"][0]["evidence"] = json!({"kind": "rank"});
        },
        "an evidence that holds its kind and nothing else",
    );
    assert!(
        evidence.contains("no alternative of the oneOf holds"),
        "{evidence}"
    );
}

// ---------------------------------------------------------------------------------------
// Contract: the problems
// ---------------------------------------------------------------------------------------

/// The statuses an operation documents, sorted.
fn documented_statuses(document: &Value, path: &str) -> Vec<String> {
    operation(document, path)["responses"]
        .as_object()
        .expect("the responses")
        .keys()
        .cloned()
        .collect()
}

/// Holds an answer to the form of a problem of `status`, and to what `path` documents for
/// that status.
fn hold_problem(document: &Value, path: &str, answer: &Answer, status: u16, what: &str) {
    answer.assert_problem(status);
    hold(document, path, answer, what);
}

#[tokio::test]
async fn problem_responses_are_documented_where_they_are_returned() {
    let document = document();

    // Those that read no snapshot, and so cannot miss one.
    let of_no_snapshot = [OPENAPI, "/api/v1/proposal/package", "/api/v1/results"];

    // What each operation documents: every refusal it can answer, and no other.
    for path in documented_paths(&document) {
        let mut expected = vec!["200", "401", "405", "413", "500", "503"];
        if path != OPENAPI {
            // A parameter to refuse.
            expected.push("400");
        }
        if ![OPENAPI, "/api/v1/results"].contains(&path.as_str()) {
            // A snapshot, an entity or a stored proposal to miss.
            expected.push("404");
        }
        if path == "/api/v1/targets" {
            // The one list with a cursor.
            expected.push("410");
        }
        expected.sort_unstable();
        assert_eq!(documented_statuses(&document, &path), expected, "{path}");
        for (status, response) in operation(&document, &path)["responses"]
            .as_object()
            .expect("the responses")
        {
            if status == "200" {
                continue;
            }
            assert_eq!(
                response["content"]
                    .as_object()
                    .expect("a body")
                    .keys()
                    .collect::<Vec<_>>(),
                ["application/problem+json"],
                "{path} {status}"
            );
            assert_eq!(
                response["content"]["application/problem+json"]["schema"]["$ref"],
                "#/components/schemas/Problem"
            );
        }
        let responses = &operation(&document, &path)["responses"];
        assert!(responses["401"]["headers"]["WWW-Authenticate"].is_object());
        assert!(responses["405"]["headers"]["Allow"].is_object());
        assert!(responses["503"]["headers"]["Retry-After"].is_object());
    }

    // The real refusals, each held to what its operation documents.
    let served = chain();
    let paths = documented_paths(&document);
    let none = "0".repeat(64);
    for path in &paths {
        let valid = sample(&served, path);

        // 405: a write method, and the header that goes with it.
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            let answer = send(&served.app, request(method, &uri(path, &valid), &[])).await;
            hold_problem(&document, path, &answer, 405, method);
            assert_eq!(answer.header("allow"), Some("GET"));
        }

        // 413: a body.
        let with_body = Request::builder()
            .method("GET")
            .uri(uri(path, &valid))
            .header("content-length", "1")
            .body(Body::from("x"))
            .expect("a request");
        let answer = send(&served.app, with_body).await;
        hold_problem(&document, path, &answer, 413, "a body");

        if of_no_snapshot.contains(&path.as_str()) {
            // The parameter is not read: it cannot be refused, and no snapshot can be missed.
            for pairs in [
                with(&valid, "snapshot", "not-an-id"),
                with(&valid, "snapshot", &none),
            ] {
                assert_eq!(served.get(&uri(path, &pairs)).await.status, 200);
            }
            continue;
        }

        // 400: a parameter that cannot be used.
        let answer = served
            .get(&uri(path, &with(&valid, "snapshot", "not-an-id")))
            .await;
        hold_problem(&document, path, &answer, 400, "snapshot=not-an-id");
        assert_eq!(answer.json()["parameter"], "snapshot");

        // 404: a snapshot the service does not hold.
        let answer = served
            .get(&uri(path, &with(&valid, "snapshot", &none)))
            .await;
        hold_problem(&document, path, &answer, 404, "an unknown snapshot");
    }

    // 404: an entity, an edge and a stored snapshot that are not there.
    for (path, pairs) in [
        ("/api/v1/dossier", vec![("ref", "component:default/nope")]),
        (
            "/api/v1/graph/neighborhood",
            vec![("ref", "component:default/nope")],
        ),
        (
            "/api/v1/graph/path",
            vec![
                ("from", "component:default/a"),
                ("to", "component:default/nope"),
            ],
        ),
        ("/api/v1/proposal", vec![("ref", "component:default/nope")]),
        ("/api/v1/proposal", vec![("id", "tgt-nope-0000000000")]),
        (
            "/api/v1/proposal/package",
            vec![("id", "tgt-nope-0000000000")],
        ),
        ("/api/v1/proposals", vec![("ref", "component:default/nope")]),
        ("/api/v1/whatif", vec![("remove", "component:default/nope")]),
        (
            "/api/v1/whatif",
            vec![(
                "removeEdge",
                "component:default/a technical component:default/nope",
            )],
        ),
    ] {
        let pairs: Vec<(String, String)> = pairs
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        let answer = served.get(&uri(path, &pairs)).await;
        hold_problem(&document, path, &answer, 404, "not in the snapshot");
    }
    let diff = "/api/v1/snapshots/diff";
    let answer = served
        .get(&uri(diff, &with(&sample(&served, diff), "to", &none)))
        .await;
    hold_problem(
        &document,
        diff,
        &answer,
        404,
        "a snapshot that is not stored",
    );

    // 401: with a token configured, on every route, before anything is read.
    let protected = with_token();
    for path in &paths {
        let answer = protected.get(&uri(path, &sample(&protected, path))).await;
        hold_problem(&document, path, &answer, 401, "no token");
        assert_eq!(answer.header("www-authenticate"), Some("Bearer"));
    }

    // 503: before the first snapshot, on every route.
    let empty = Served::with(Settings::default());
    for path in &paths {
        let answer = empty.get(&uri(path, &sample(&served, path))).await;
        hold_problem(&document, path, &answer, 503, "no snapshot yet");
    }

    // 410: a cursor whose snapshot is no longer held, after two refreshes.
    let mut refreshed = Served::fixtures(&["star"]);
    let first = refreshed.json("/api/v1/targets?limit=2").await;
    let cursor = first["data"]["nextCursor"].as_str().expect("a cursor");
    let follow = format!("/api/v1/targets?limit=2&cursor={cursor}");
    refreshed.ingest(&fixture_dir("cycle"));
    refreshed.ingest(&fixture_dir("diamond"));
    let answer = refreshed.get(&follow).await;
    hold_problem(
        &document,
        "/api/v1/targets",
        &answer,
        410,
        "an evicted cursor",
    );
}

// ---------------------------------------------------------------------------------------
// Contract: the parameters
// ---------------------------------------------------------------------------------------

#[tokio::test]
async fn every_required_parameter_is_required() {
    let document = document();
    let served = chain();
    let mut required = 0;
    for path in documented_paths(&document) {
        let valid = sample(&served, &path);
        for parameter in parameters(&document, &path) {
            assert_eq!(
                parameter["in"], "query",
                "{path}: refs and ids travel in the query"
            );
            let name = parameter["name"].as_str().expect("a name");
            if parameter["required"] != true {
                continue;
            }
            required += 1;
            assert!(
                valid.iter().any(|(given, _)| given == name),
                "the sample request of {path} does not give the required `{name}`"
            );
            let without: Vec<(String, String)> = valid
                .iter()
                .filter(|(given, _)| given != name)
                .cloned()
                .collect();
            let refused = served.get(&uri(&path, &without)).await.assert_problem(400);
            assert_eq!(refused["parameter"], name, "{path}");
        }
        // And nothing else is: the sample gives the required parameters only, bar the
        // what-if, which requires one removal of either sort, and the draft of a proposal,
        // which requires a ref, an edge or an id.
        for (given, _) in &valid {
            let documented = parameter(&document, &path, given);
            assert!(
                documented["required"] == true
                    || ["/api/v1/proposal", "/api/v1/whatif"].contains(&path.as_str()),
                "{path}: `{given}`"
            );
        }
    }
    // ref, ref, from and to, id, proposal, from and to.
    assert_eq!(required, 8);
}

/// The values a parameter documents, when it documents them: of the parameter itself, or
/// of each of its items.
fn documented_values(parameter: &Value) -> Option<Vec<String>> {
    let schema = &parameter["schema"];
    let values = schema["enum"]
        .as_array()
        .or_else(|| schema["items"]["enum"].as_array())?;
    Some(
        values
            .iter()
            .map(|value| value.as_str().expect("a string value").to_owned())
            .collect(),
    )
}

#[tokio::test]
async fn every_documented_value_of_a_parameter_is_accepted_and_no_other() {
    let document = document();
    let served = chain();
    let mut held = BTreeSet::new();
    for path in documented_paths(&document) {
        let valid = sample(&served, &path);
        for parameter in parameters(&document, &path) {
            let name = parameter["name"].as_str().expect("a name");
            let values = match documented_values(parameter) {
                Some(values) => values,
                None if parameter["schema"]["type"] == "boolean" => {
                    vec!["true".to_owned(), "false".to_owned()]
                }
                None => continue,
            };
            held.insert(format!("{path} {name}"));
            for value in &values {
                let answer = served.get(&uri(&path, &with(&valid, name, value))).await;
                assert_eq!(
                    answer.status,
                    200,
                    "{path}: {name}={value}: {}",
                    answer.text()
                );
            }
            for other in ["not-a-documented-value", "", "TRUE"] {
                // An empty filter value is no filter: it is not a value either.
                if other.is_empty() && name == "label" {
                    continue;
                }
                let refused = served
                    .get(&uri(&path, &with(&valid, name, other)))
                    .await
                    .assert_problem(400);
                assert_eq!(refused["parameter"], name, "{path}: {name}={other}");
            }
        }
    }
    assert_eq!(
        held.into_iter().collect::<Vec<_>>(),
        [
            "/api/v1/dossier format",
            "/api/v1/graph/neighborhood classes",
            "/api/v1/graph/neighborhood direction",
            "/api/v1/proposal format",
            "/api/v1/proposal label",
            "/api/v1/targets label",
            "/api/v1/targets sort",
            "/api/v1/whatif recomputeBetweenness",
        ]
    );
}

#[tokio::test]
async fn the_documented_limits_are_those_of_the_handlers() {
    let document = document();
    let served = chain();

    // The numbers: what is documented is what the handlers hold, and they refuse beyond.
    let limit = &parameter(&document, "/api/v1/targets", "limit")["schema"];
    assert_eq!(limit["default"], DEFAULT_LIMIT);
    assert_eq!(limit["maximum"], MAX_LIMIT);
    let depth = &parameter(&document, "/api/v1/graph/neighborhood", "depth")["schema"];
    assert_eq!(depth["default"], DEFAULT_DEPTH);
    assert_eq!(depth["maximum"], MAX_DEPTH);
    let elements = &parameter(&document, "/api/v1/graph/neighborhood", "limit")["schema"];
    assert_eq!(elements["default"], MAX_ELEMENTS);
    assert_eq!(elements["maximum"], MAX_ELEMENTS);
    let list_limit = &parameter(&document, "/api/v1/dossier", "listLimit")["schema"];
    assert_eq!(list_limit["default"], DEFAULT_LIST_LIMIT);
    assert_eq!(list_limit["maximum"], MAX_LIST_LIMIT);
    let mut bounded = 0;
    for path in documented_paths(&document) {
        let valid = sample(&served, &path);
        for parameter in parameters(&document, &path) {
            let schema = &parameter["schema"];
            if schema["type"] != "integer" {
                continue;
            }
            bounded += 1;
            let name = parameter["name"].as_str().expect("a name");
            let least = schema["minimum"].as_i64().expect("a documented minimum");
            let most = schema["maximum"].as_i64().expect("a documented maximum");
            for inside in [least, most] {
                let asked = uri(&path, &with(&valid, name, &inside.to_string()));
                assert_eq!(served.get(&asked).await.status, 200, "{asked}");
            }
            for outside in [least - 1, most + 1] {
                let asked = uri(&path, &with(&valid, name, &outside.to_string()));
                let refused = served.get(&asked).await.assert_problem(400);
                assert_eq!(refused["parameter"], name, "{asked}");
            }
        }
    }
    assert_eq!(bounded, 4, "the two limits, depth and listLimit");

    // The default page: 50 rows, on a list long enough to need a second page.
    // (`default_limit` of serve_api holds the behaviour on the large fixture.)

    // The cap of a neighbourhood is said where the neighbourhood is described.
    let neighborhood = operation(&document, "/api/v1/graph/neighborhood");
    let cap = format!("At most {MAX_ELEMENTS} elements, nodes plus edges");
    assert!(
        neighborhood["description"]
            .as_str()
            .expect("a description")
            .contains(&cap),
        "the cap of {MAX_ELEMENTS} elements"
    );
    assert!(
        neighborhood["responses"]["200"]["description"]
            .as_str()
            .expect("a description")
            .contains(&MAX_ELEMENTS.to_string())
    );

    // The removals of a what-if.
    for name in ["remove", "removeEdge"] {
        let schema = &parameter(&document, "/api/v1/whatif", name)["schema"];
        assert_eq!(schema["maxItems"], MAX_REMOVALS, "{name}");
    }

    // The text searched.
    let q = &parameter(&document, "/api/v1/targets", "q")["schema"];
    assert_eq!(q["maxLength"], MAX_Q_CHARS);
    let longest = "a".repeat(MAX_Q_CHARS);
    assert_eq!(
        served
            .get(&format!("/api/v1/targets?q={longest}"))
            .await
            .status,
        200
    );
    let refused = served
        .get(&format!("/api/v1/targets?q={longest}a"))
        .await
        .assert_problem(400);
    assert_eq!(refused["parameter"], "q");

    // A snapshot id, wherever one is taken: 64 hexadecimal digits.
    for path in documented_paths(&document) {
        for parameter in parameters(&document, &path) {
            let name = parameter["name"].as_str().expect("a name");
            let is_id = name == "snapshot" || (path.ends_with("/diff") && name != "snapshot");
            assert_eq!(
                parameter["schema"]["pattern"] == "^[0-9a-f]{64}$",
                is_id,
                "{path} {name}"
            );
            if !is_id {
                continue;
            }
            let valid = sample(&served, &path);
            for not_an_id in ["a".repeat(63), "A".repeat(64), "g".repeat(64)] {
                let refused = served
                    .get(&uri(&path, &with(&valid, name, &not_an_id)))
                    .await
                    .assert_problem(400);
                assert_eq!(refused["parameter"], name, "{path}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Contract: the schemas
// ---------------------------------------------------------------------------------------

/// Every schema of a tree, with where it is: the schemas of the components, of the
/// parameters, of the bodies and of the headers, and those they hold.
fn schemas_of<'a>(value: &'a Value, at: &str, found: &mut Vec<(String, &'a Value)>) {
    fn walk<'a>(schema: &'a Value, at: &str, found: &mut Vec<(String, &'a Value)>) {
        found.push((at.to_owned(), schema));
        let Some(object) = schema.as_object() else {
            return;
        };
        for (keyword, rule) in object {
            let at = format!("{at}/{keyword}");
            match keyword.as_str() {
                "properties" => {
                    for (name, member) in rule.as_object().expect("properties") {
                        walk(member, &format!("{at}/{name}"), found);
                    }
                }
                "items" | "propertyNames" => walk(rule, &at, found),
                "additionalProperties" if rule.is_object() => walk(rule, &at, found),
                "oneOf" | "allOf" | "anyOf" => {
                    for (position, part) in rule.as_array().expect("parts").iter().enumerate() {
                        walk(part, &format!("{at}/{position}"), found);
                    }
                }
                _ => {}
            }
        }
    }
    match value {
        Value::Object(object) => {
            for (name, member) in object {
                let at = format!("{at}/{name}");
                if name == "schema" {
                    walk(member, &at, found);
                } else if at == "/components/schemas" {
                    for (name, member) in member.as_object().expect("the schemas") {
                        walk(member, &format!("{at}/{name}"), found);
                    }
                } else {
                    schemas_of(member, &at, found);
                }
            }
        }
        Value::Array(items) => {
            for (position, item) in items.iter().enumerate() {
                schemas_of(item, &format!("{at}/{position}"), found);
            }
        }
        _ => {}
    }
}

#[test]
fn every_schema_is_typed() {
    let document = document();
    let mut schemas = Vec::new();
    schemas_of(&document, "", &mut schemas);
    assert!(
        schemas.len() > 500,
        "the schemas are found: {}",
        schemas.len()
    );

    let mut free_form = Vec::new();
    for (at, schema) in &schemas {
        let object = schema
            .as_object()
            .unwrap_or_else(|| panic!("{at}: a schema that is not an object"));
        // Every field has a type: a name of one, a reference to one, or alternatives.
        assert!(
            ["type", "$ref", "oneOf", "allOf"]
                .iter()
                .any(|keyword| object.contains_key(*keyword)),
            "{at}: a schema without a type"
        );
        assert!(!object.contains_key("anyOf"), "{at}: anyOf");
        let is_object = match &schema["type"] {
            Value::String(one) => one == "object",
            Value::Array(several) => several.contains(&json!("object")),
            _ => false,
        };
        if is_object
            && !object.contains_key("properties")
            && !object
                .get("additionalProperties")
                .is_some_and(Value::is_object)
        {
            free_form.push(at.clone());
        }
        // A list says what it holds.
        if schema["type"] == "array" {
            assert!(object.contains_key("items"), "{at}: a list of anything");
        }
    }
    assert_eq!(
        free_form,
        ["/paths//api/v1/openapi.json/get/responses/200/content/application/json/schema"],
        "the free-form objects. The one meant is the body of the document itself: its schema \
         is the OpenAPI specification, not a type of this service"
    );

    // The names the plugin's types are generated under: none is a path or a placeholder.
    for name in document["components"]["schemas"]
        .as_object()
        .expect("the schemas")
        .keys()
    {
        assert!(
            name.chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
                && name
                    .chars()
                    .next()
                    .is_some_and(|first| first.is_ascii_uppercase()),
            "{name}: not a type name"
        );
    }
    // Every operation says what it is, in a sentence and in a paragraph.
    for path in documented_paths(&document) {
        let operation = operation(&document, &path);
        for member in ["summary", "description"] {
            assert!(
                operation[member]
                    .as_str()
                    .is_some_and(|text| !text.is_empty()),
                "{path}: no {member}"
            );
        }
        for parameter in parameters(&document, &path) {
            assert!(
                parameter["description"]
                    .as_str()
                    .is_some_and(|text| !text.is_empty()),
                "{path}: `{}` is not described",
                parameter["name"]
            );
        }
    }
}

/// A schema is stored under the name of its type: two types of one name would share one
/// schema, the one that happened to be collected last, without a word.
#[test]
fn no_two_types_share_a_schema_name() {
    let mut collected = Vec::new();
    <Envelope<Vec<SnapshotEntry>> as ToSchema>::schemas(&mut collected);
    <DiffReport as ToSchema>::schemas(&mut collected);
    <Envelope<Coverage> as ToSchema>::schemas(&mut collected);
    <Envelope<TargetsPage> as ToSchema>::schemas(&mut collected);
    <Dossier as ToSchema>::schemas(&mut collected);
    <Envelope<Neighborhood> as ToSchema>::schemas(&mut collected);
    <Envelope<PathResult> as ToSchema>::schemas(&mut collected);
    <Envelope<Overview> as ToSchema>::schemas(&mut collected);
    <Envelope<WhatIf> as ToSchema>::schemas(&mut collected);
    <Envelope<DraftAnswer> as ToSchema>::schemas(&mut collected);
    <Envelope<StoredProposalAnswer> as ToSchema>::schemas(&mut collected);
    <Envelope<ProposalsReport> as ToSchema>::schemas(&mut collected);
    <VersionEnvelope<PackageAnswer> as ToSchema>::schemas(&mut collected);
    <VersionEnvelope<ResultsAnswer> as ToSchema>::schemas(&mut collected);
    assert!(collected.len() > 100, "the schemas are collected");

    let mut by_name: BTreeMap<String, Value> = BTreeMap::new();
    for (name, schema) in collected {
        let schema = serde_json::to_value(&schema).expect("a schema is JSON");
        if let Some(other) = by_name.get(&name) {
            assert!(
                *other == schema,
                "two types are named `{name}` in the document: give one of them another name \
                 with #[schema(as = ...)]"
            );
        }
        by_name.insert(name, schema);
    }
    // And each is the one the document holds.
    let document = document();
    for (name, schema) in &by_name {
        assert_eq!(
            &document["components"]["schemas"][name], schema,
            "{name} is not the schema of its type"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Contract: the wording
// ---------------------------------------------------------------------------------------

/// Every text of a tree that is said to people: the descriptions, summaries and titles.
fn prose<'a>(value: &'a Value, at: &str, found: &mut Vec<(String, &'a str)>) {
    match value {
        Value::Object(object) => {
            for (name, member) in object {
                let at = format!("{at}/{name}");
                match member {
                    Value::String(text)
                        if ["description", "summary", "title"].contains(&name.as_str()) =>
                    {
                        found.push((at, text));
                    }
                    _ => prose(member, &at, found),
                }
            }
        }
        Value::Array(items) => {
            for (position, item) in items.iter().enumerate() {
                prose(item, &format!("{at}/{position}"), found);
            }
        }
        _ => {}
    }
}

#[test]
fn the_document_keeps_the_wording_rules() {
    let document = document();
    let mut texts = Vec::new();
    prose(&document, "", &mut texts);
    assert!(texts.len() > 500, "the texts are found: {}", texts.len());

    // Declared dependencies are conjunctive: nothing is said to stand in for anything.
    for (at, text) in &texts {
        let text = text.to_lowercase().replace('\n', " ");
        for banned in [
            "redundant",
            "alternative path",
            "alternate path",
            "fallback",
            "fall back",
            "failover",
        ] {
            assert!(!text.contains(banned), "{at}: \"{banned}\" in: {text}");
        }
    }
    // Nowhere else either: not in a name, a value or an example.
    let whole = document_json().to_lowercase();
    for banned in ["redundant", "alternative path", "fallback"] {
        assert!(!whole.contains(banned), "\"{banned}\" in the document");
    }

    // A blast radius is an upper bound over declared dependencies, and is said to be one
    // where the document introduces it: in its own description, and wherever an operation
    // answers one.
    let said = |text: &str| {
        text.to_lowercase()
            .replace('\n', " ")
            .contains("upper bound over declared dependencies")
    };
    assert!(said(
        document["info"]["description"].as_str().expect("text")
    ));
    for path in [
        "/api/v1/targets",
        "/api/v1/dossier",
        "/api/v1/whatif",
        "/api/v1/proposal",
    ] {
        let description = operation(&document, path)["description"]
            .as_str()
            .expect("a description");
        assert!(said(description), "{path}: {description}");
    }
    // No text calls an impact measured, certain or actual.
    for (at, text) in &texts {
        let text = text.to_lowercase().replace('\n', " ");
        if text.contains("blast radius") {
            for claim in [
                "will fail",
                "will be affected",
                "actual impact",
                "real impact",
            ] {
                assert!(!text.contains(claim), "{at}: \"{claim}\" in: {text}");
            }
        }
    }
    // What is read from the catalog is declared.
    let declared = texts
        .iter()
        .filter(|(_, text)| text.to_lowercase().contains("declared"))
        .count();
    assert!(declared > 20, "\"declared\" is said {declared} times");
}
