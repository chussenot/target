//! The OpenAPI document of the service (spec `http-api`, "OpenAPI document matches the
//! handlers"; `docs/explanation/architecture.md` §7): generated from the handlers of [`super::routes`]
//! and from the response types of `target_core::dto`, served at `GET /api/v1/openapi.json`
//! and committed as `openapi/target.openapi.json`, from which the Backstage plugin
//! generates its types.
//!
//! A handler describes itself with `#[utoipa::path]`: its parameters, their limits, its
//! response and the problems it can answer. [`ApiDoc`] names the handlers; the schemas come
//! from the types the handlers serialize. Nothing here repeats a field of a response. The
//! schemas of a proposal are the exception: they are those of its published JSON Schema, which
//! [`super::splice`] adds.
//!
//! The document is the same bytes for the same build: maps are sorted, and it holds neither
//! a time nor the address of the service.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use utoipa::openapi::header::HeaderBuilder;
use utoipa::openapi::response::{Response, ResponseBuilder};
use utoipa::openapi::schema::{ObjectBuilder, Type};
use utoipa::openapi::security::{Http, HttpAuthScheme, SecurityScheme};
use utoipa::openapi::{ContentBuilder, OpenApi as Document, Ref, RefOr};
use utoipa::{IntoParams, IntoResponses, Modify, OpenApi};

use target_core::dto::proposal::DraftAnswer;

use super::problem::{self, PROBLEM_JSON};
use super::routes::package::PackageAnswer;
use super::routes::proposal::StoredProposalAnswer;
use super::routes::results::ResultsAnswer;
use super::routes::{
    coverage, dossier, graph, openapi, package, proposal, proposals, results, snapshots, targets,
    whatif,
};
use super::splice;

/// The name of the security scheme of the document.
pub const BEARER: &str = "bearer";

/// The OpenAPI document, assembled from the handlers.
#[derive(Debug, OpenApi)]
#[openapi(
    info(
        title = "TARGET API",
        version = "1",
        description = "Read-only access to the snapshots of a Backstage catalog and to what \
                       TARGET computes from them: coverage, targets, dossiers, graph queries \
                       and what-if results. Everything is read from declared dependencies: a \
                       blast radius is an upper bound over declared dependencies, never a \
                       measured impact. Every route answers GET only and reads no request \
                       body. Entity refs, edge ids, snapshot ids and proposal ids travel \
                       as query parameters. An error is an RFC 9457 problem document."
    ),
    paths(
        snapshots::snapshots,
        snapshots::compare,
        coverage::report,
        targets::list,
        dossier::read,
        graph::neighborhood,
        graph::path,
        graph::overview,
        whatif::compute,
        proposal::read,
        package::read,
        proposals::list,
        results::list,
        openapi::read,
    ),
    // An alternative of an answer refers to its envelope, which holds its payload written in
    // full: the payload is named here to have a schema of its own too.
    components(schemas(problem::Document, DraftAnswer, StoredProposalAnswer, PackageAnswer, ResultsAnswer)),
    security(("bearer" = [])),
    tags(
        (name = "snapshots", description = "What the data directory stores, and how two stored snapshots differ."),
        (name = "analysis", description = "What is computed from one snapshot: coverage, targets, dossiers and what-if results."),
        (name = "graph", description = "The dependency projection of one snapshot, as the Topology Explorer reads it."),
        (name = "proposals", description = "Experiment proposals for a target. TARGET drafts one and runs none."),
        (name = "contract", description = "This document."),
    ),
    modifiers(&Bearer)
)]
pub struct ApiDoc;

/// The security scheme: the API token, as a bearer token.
#[derive(Debug)]
struct Bearer;

impl Modify for Bearer {
    fn modify(&self, document: &mut Document) {
        let mut scheme = Http::new(HttpAuthScheme::Bearer);
        scheme.description = Some(
            "The API token of the service, sent as `Authorization: Bearer <token>`. Required \
             on every route under `/api/` when the service is configured with a token; a \
             service without a token listens on a loopback address only and reads no \
             `Authorization` header."
                .to_owned(),
        );
        // The licence of the source says nothing of the API.
        document.info.license = None;
        document
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme(BEARER, SecurityScheme::Http(scheme));
    }
}

/// The document the handlers and the response types give, without the schemas of a proposal:
/// [`document_json`] adds them ([`splice`]).
#[must_use]
pub fn document() -> Document {
    ApiDoc::openapi()
}

/// The document as it is served and committed: JSON, indented by two spaces, its maps
/// sorted, ended by a line feed.
#[must_use]
pub fn document_json() -> &'static str {
    static JSON: LazyLock<String> = LazyLock::new(|| {
        // Trees of strings, numbers and maps with string keys: nothing to fail on.
        let mut text = splice::with_the_contracts(&document()).unwrap_or_default();
        text.push('\n');
        text
    });
    &JSON
}

/// The parameter every data endpoint takes.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SnapshotParam {
    /// The id of the snapshot to answer from: 64 lower-case hexadecimal characters, never
    /// `latest` and never a path. The service holds the snapshot it serves and the one it
    /// served before. Without the parameter the served snapshot answers.
    #[param(pattern = "^[0-9a-f]{64}$", min_length = 64, max_length = 64)]
    pub snapshot: Option<String>,
}

/// One refusal: a problem document.
fn refusal(description: &str) -> ResponseBuilder {
    ResponseBuilder::new().description(description).content(
        PROBLEM_JSON,
        ContentBuilder::new()
            .schema(Some(Ref::from_schema_name("Problem")))
            .build(),
    )
}

fn text_header(description: &str) -> utoipa::openapi::header::Header {
    HeaderBuilder::new()
        .schema(Some(ObjectBuilder::new().schema_type(Type::String)))
        .description(Some(description))
        .build()
}

fn responses(all: Vec<(&str, Response)>) -> BTreeMap<String, RefOr<Response>> {
    all.into_iter()
        .map(|(status, response)| (status.to_owned(), RefOr::T(response)))
        .collect()
}

/// What every route under `/api/v1` can refuse with, whatever it is asked: `401`, `405`,
/// `413`, `500` and `503`.
#[derive(Debug)]
pub struct Refused;

impl IntoResponses for Refused {
    fn responses() -> BTreeMap<String, RefOr<Response>> {
        responses(vec![
            (
                "401",
                refusal(
                    "The service is configured with an API token and the request carries no \
                     `Authorization: Bearer` header with exactly that token. Answered before \
                     anything is read from the request: it says nothing of what exists.",
                )
                .header("WWW-Authenticate", text_header("Always `Bearer`."))
                .build(),
            ),
            (
                "405",
                refusal(
                    "The method is not `GET`. Documented here once for every other method: \
                     the service has no write endpoint and changes no state.",
                )
                .header("Allow", text_header("Always `GET`."))
                .build(),
            ),
            (
                "413",
                refusal("The request carries a body. The service reads none.").build(),
            ),
            (
                "500",
                refusal("The service failed. The reason is in its log, never in the response.")
                    .build(),
            ),
            (
                "503",
                refusal(
                    "No snapshot is loaded yet, the request took too long, or too many \
                     computations of this kind are running. The `type` says which.",
                )
                .header(
                    "Retry-After",
                    HeaderBuilder::new()
                        .schema(Some(
                            ObjectBuilder::new()
                                .schema_type(Type::Integer)
                                .minimum(Some(0)),
                        ))
                        .description(Some(
                            "Seconds to wait before asking again. Present when too many \
                             computations are running.",
                        ))
                        .build(),
                )
                .build(),
            ),
        ])
    }
}

/// `400`: a parameter is missing or cannot be used.
#[derive(Debug)]
pub struct Invalid;

impl IntoResponses for Invalid {
    fn responses() -> BTreeMap<String, RefOr<Response>> {
        responses(vec![(
            "400",
            refusal(
                "A required parameter is missing, a parameter is outside its limits, is given \
                 more than once where one value is taken, or cannot be decoded. `parameter` \
                 names it and `detail` says why.",
            )
            .build(),
        )])
    }
}

/// `404`: the snapshot, or what the request names in it, is not there.
#[derive(Debug)]
pub struct Missing;

impl IntoResponses for Missing {
    fn responses() -> BTreeMap<String, RefOr<Response>> {
        responses(vec![(
            "404",
            refusal(
                "The service does not hold the snapshot `snapshot` names, or the snapshot \
                 holds no such entity, edge or stored snapshot. The `type` says which.",
            )
            .build(),
        )])
    }
}

/// `404` of a route that also answers a stored proposal.
#[derive(Debug)]
pub struct MissingOrNotStored;

impl IntoResponses for MissingOrNotStored {
    fn responses() -> BTreeMap<String, RefOr<Response>> {
        responses(vec![(
            "404",
            refusal(
                "The service does not hold the snapshot `snapshot` names, or the snapshot \
                 holds no such entity, edge or stored snapshot. The `type` says which. Or no \
                 stored proposal is served under `id`.",
            )
            .build(),
        )])
    }
}

/// `404` of a route that reads a stored proposal and no snapshot.
#[derive(Debug)]
pub struct NotStored;

impl IntoResponses for NotStored {
    fn responses() -> BTreeMap<String, RefOr<Response>> {
        responses(vec![(
            "404",
            refusal("No stored proposal is served under `id`.").build(),
        )])
    }
}

/// `410`: the cursor outlived its snapshot.
#[derive(Debug)]
pub struct CursorGone;

impl IntoResponses for CursorGone {
    fn responses() -> BTreeMap<String, RefOr<Response>> {
        responses(vec![(
            "410",
            refusal(
                "The cursor was issued for a snapshot the service no longer holds. Start \
                 again without a cursor.",
            )
            .build(),
        )])
    }
}
