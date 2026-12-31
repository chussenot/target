//! The errors of the service: RFC 9457 problem documents (spec `http-api`, "Problem JSON
//! errors").
//!
//! Every refusal the service writes is a [`Problem`], under `/api/` and outside it. A problem
//! holds a stable `type`, a `title` that goes with the type, the `status`, and at most a
//! `detail` and the name of the `parameter` at fault. It never holds a token, a presented
//! credential, a stack trace, a path of this machine or a catalog response body: a `detail`
//! is written by the handler that refuses, from its own words and the names of parameters.
//!
//! | Kind | Status | `type` |
//! |---|---|---|
//! | [`ProblemKind::Unauthorized`] | 401 | `urn:target:problem:unauthorized` |
//! | [`ProblemKind::MethodNotAllowed`] | 405 | `urn:target:problem:method-not-allowed` |
//! | [`ProblemKind::RouteNotFound`] | 404 | `urn:target:problem:route-not-found` |
//! | [`ProblemKind::NotFound`] | 404 | `urn:target:problem:not-found` |
//! | [`ProblemKind::ProposalNotStored`] | 404 | `urn:target:problem:proposal-not-stored` |
//! | [`ProblemKind::SnapshotNotHeld`] | 404 | `urn:target:problem:snapshot-not-held` |
//! | [`ProblemKind::CursorGone`] | 410 | `urn:target:problem:cursor-gone` |
//! | [`ProblemKind::InvalidParameter`] | 400 | `urn:target:problem:invalid-parameter` |
//! | [`ProblemKind::BodyRefused`] | 413 | `urn:target:problem:body-refused` |
//! | [`ProblemKind::NoSnapshot`] | 503 | `urn:target:problem:no-snapshot` |
//! | [`ProblemKind::Busy`] | 503 | `urn:target:problem:busy` |
//! | [`ProblemKind::Timeout`] | 503 | `urn:target:problem:timeout` |
//! | [`ProblemKind::Internal`] | 500 | `urn:target:problem:internal` |

use axum::http::header::{ALLOW, CONTENT_TYPE, RETRY_AFTER, WWW_AUTHENTICATE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

/// The media type of a problem document.
pub const PROBLEM_JSON: &str = "application/problem+json";

/// What a problem is. Each kind has one status, one `type` and one `title`, for ever.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemKind {
    /// The request under `/api/` carries no valid bearer token.
    Unauthorized,
    /// The method is not `GET`.
    MethodNotAllowed,
    /// The service has no such route.
    RouteNotFound,
    /// The snapshot holds no such entity or edge.
    NotFound,
    /// No stored proposal is served under this id.
    ProposalNotStored,
    /// The service does not hold the snapshot the request pins.
    SnapshotNotHeld,
    /// The cursor was issued for a snapshot the service no longer holds.
    CursorGone,
    /// A parameter is missing or cannot be used.
    InvalidParameter,
    /// The request carries a body. The service reads none.
    BodyRefused,
    /// No snapshot is loaded yet.
    NoSnapshot,
    /// Too many computations of this kind are running.
    Busy,
    /// The request took too long to answer.
    Timeout,
    /// The service failed. The reason is in its log, never in the response.
    Internal,
}

impl ProblemKind {
    /// The status of every problem of this kind.
    #[must_use]
    pub const fn status(self) -> StatusCode {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::RouteNotFound
            | Self::NotFound
            | Self::ProposalNotStored
            | Self::SnapshotNotHeld => StatusCode::NOT_FOUND,
            Self::CursorGone => StatusCode::GONE,
            Self::InvalidParameter => StatusCode::BAD_REQUEST,
            Self::BodyRefused => StatusCode::PAYLOAD_TOO_LARGE,
            Self::NoSnapshot | Self::Busy | Self::Timeout => StatusCode::SERVICE_UNAVAILABLE,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The `type` of every problem of this kind: a URN, compared as a string and never
    /// dereferenced.
    #[must_use]
    pub const fn type_uri(self) -> &'static str {
        match self {
            Self::Unauthorized => "urn:target:problem:unauthorized",
            Self::MethodNotAllowed => "urn:target:problem:method-not-allowed",
            Self::RouteNotFound => "urn:target:problem:route-not-found",
            Self::NotFound => "urn:target:problem:not-found",
            Self::ProposalNotStored => "urn:target:problem:proposal-not-stored",
            Self::SnapshotNotHeld => "urn:target:problem:snapshot-not-held",
            Self::CursorGone => "urn:target:problem:cursor-gone",
            Self::InvalidParameter => "urn:target:problem:invalid-parameter",
            Self::BodyRefused => "urn:target:problem:body-refused",
            Self::NoSnapshot => "urn:target:problem:no-snapshot",
            Self::Busy => "urn:target:problem:busy",
            Self::Timeout => "urn:target:problem:timeout",
            Self::Internal => "urn:target:problem:internal",
        }
    }

    /// The `title` of every problem of this kind.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Unauthorized => "A valid bearer token is required",
            Self::MethodNotAllowed => "Only GET is allowed",
            Self::RouteNotFound => "No such route",
            Self::NotFound => "Not in the snapshot",
            Self::ProposalNotStored => "No stored proposal has this id",
            Self::SnapshotNotHeld => "The service does not hold this snapshot",
            Self::CursorGone => "The snapshot of this cursor is no longer held",
            Self::InvalidParameter => "A parameter is missing or invalid",
            Self::BodyRefused => "The service reads no request body",
            Self::NoSnapshot => "No snapshot is loaded yet",
            Self::Busy => "Too many computations are running",
            Self::Timeout => "The request took too long",
            Self::Internal => "The service failed",
        }
    }
}

/// One problem document, and the headers that go with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    kind: ProblemKind,
    detail: Option<String>,
    parameter: Option<String>,
    retry_after: Option<u64>,
}

/// An RFC 9457 problem document: the body of every refusal of the service, with the media
/// type `application/problem+json`. It never holds a token, a stack trace or a catalog
/// response body.
///
/// The document as it is written, and as the OpenAPI document describes it under the name
/// `Problem`.
#[derive(Serialize, utoipa::ToSchema)]
#[schema(as = Problem)]
pub struct Document<'a> {
    /// What the problem is: a URN of the form `urn:target:problem:<kind>`, the same for
    /// every problem of one kind. Compared as a string, never dereferenced.
    #[serde(rename = "type")]
    #[schema(example = "urn:target:problem:invalid-parameter")]
    type_uri: &'static str,
    /// A short sentence that goes with the type.
    title: &'static str,
    /// The HTTP status of the response.
    #[schema(minimum = 400, maximum = 599)]
    status: u16,
    /// What was wrong with this request, in the words of the service.
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<&'a str>,
    /// The name of the query parameter at fault, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    parameter: Option<&'a str>,
}

impl Problem {
    /// A problem of this kind, with no detail.
    #[must_use]
    pub const fn new(kind: ProblemKind) -> Self {
        Self {
            kind,
            detail: None,
            parameter: None,
            retry_after: None,
        }
    }

    /// The same problem with a detail. The caller writes it: it must hold no credential, no
    /// path of this machine and nothing read from a catalog response.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// A parameter that cannot be used: `400`, naming it in `parameter` and saying why in
    /// `detail`.
    #[must_use]
    pub fn invalid_parameter(name: &str, why: &str) -> Self {
        Self {
            parameter: Some(name.to_owned()),
            detail: Some(format!("`{name}`: {why}")),
            ..Self::new(ProblemKind::InvalidParameter)
        }
    }

    /// A required parameter that was not given: `400`, naming it.
    #[must_use]
    pub fn missing_parameter(name: &str) -> Self {
        Self::invalid_parameter(name, "the parameter is required")
    }

    /// Too many computations are running: `503` with `Retry-After`, in seconds.
    #[must_use]
    pub fn busy(retry_after_seconds: u64) -> Self {
        Self {
            retry_after: Some(retry_after_seconds),
            ..Self::new(ProblemKind::Busy)
        }
    }

    /// The kind of the problem.
    #[must_use]
    pub const fn kind(&self) -> ProblemKind {
        self.kind
    }

    /// The status of the problem.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.kind.status()
    }

    /// The document, as JSON text.
    #[must_use]
    pub fn body(&self) -> String {
        let document = Document {
            type_uri: self.kind.type_uri(),
            title: self.kind.title(),
            status: self.kind.status().as_u16(),
            detail: self.detail.as_deref(),
            parameter: self.parameter.as_deref(),
        };
        // Strings and a number: serialization has nothing to fail on. Should it, the three
        // required members are still written.
        serde_json::to_string(&document).unwrap_or_else(|_| {
            format!(
                r#"{{"type":"{}","title":"{}","status":{}}}"#,
                self.kind.type_uri(),
                self.kind.title(),
                self.kind.status().as_u16()
            )
        })
    }
}

impl From<ProblemKind> for Problem {
    fn from(kind: ProblemKind) -> Self {
        Self::new(kind)
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let mut response = (self.status(), self.body()).into_response();
        let headers = response.headers_mut();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static(PROBLEM_JSON));
        match self.kind {
            ProblemKind::Unauthorized => {
                headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
            }
            ProblemKind::MethodNotAllowed => {
                headers.insert(ALLOW, HeaderValue::from_static("GET"));
            }
            _ => {}
        }
        if let Some(seconds) = self.retry_after {
            headers.insert(RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
    }
}

impl IntoResponse for ProblemKind {
    fn into_response(self) -> Response {
        Problem::new(self).into_response()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    const KINDS: [ProblemKind; 13] = [
        ProblemKind::Unauthorized,
        ProblemKind::MethodNotAllowed,
        ProblemKind::RouteNotFound,
        ProblemKind::NotFound,
        ProblemKind::ProposalNotStored,
        ProblemKind::SnapshotNotHeld,
        ProblemKind::CursorGone,
        ProblemKind::InvalidParameter,
        ProblemKind::BodyRefused,
        ProblemKind::NoSnapshot,
        ProblemKind::Busy,
        ProblemKind::Timeout,
        ProblemKind::Internal,
    ];

    #[test]
    fn every_kind_writes_type_title_and_its_own_status() {
        let mut types = std::collections::BTreeSet::new();
        for kind in KINDS {
            let document: Value =
                serde_json::from_str(&Problem::new(kind).body()).expect("a JSON document");
            assert_eq!(document["type"], kind.type_uri());
            assert_eq!(document["title"], kind.title());
            assert_eq!(document["status"], kind.status().as_u16());
            assert!(document.get("detail").is_none());
            assert!(kind.type_uri().starts_with("urn:target:problem:"));
            assert!(kind.status().is_client_error() || kind.status().is_server_error());
            types.insert(kind.type_uri());
        }
        assert_eq!(types.len(), KINDS.len(), "every type is distinct");
    }

    #[test]
    fn an_invalid_parameter_is_named() {
        let problem = Problem::invalid_parameter("limit", "a number from 1 to 500");
        let document: Value = serde_json::from_str(&problem.body()).expect("a JSON document");
        assert_eq!(document["status"], 400);
        assert_eq!(document["parameter"], "limit");
        assert_eq!(document["detail"], "`limit`: a number from 1 to 500");
        let missing: Value =
            serde_json::from_str(&Problem::missing_parameter("to").body()).expect("a document");
        assert_eq!(missing["parameter"], "to");
    }

    #[test]
    fn the_headers_go_with_the_kind() {
        let unauthorized = ProblemKind::Unauthorized.into_response();
        assert_eq!(unauthorized.headers()[CONTENT_TYPE], PROBLEM_JSON);
        assert_eq!(unauthorized.headers()[WWW_AUTHENTICATE], "Bearer");
        let refused = ProblemKind::MethodNotAllowed.into_response();
        assert_eq!(refused.headers()[ALLOW], "GET");
        let busy = Problem::busy(2).into_response();
        assert_eq!(busy.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(busy.headers()[RETRY_AFTER], "2");
    }
}
