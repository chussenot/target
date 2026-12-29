//! The extractors the handlers share: the query parameters, the snapshot a request is
//! answered from, and the page of a list. Each refuses with a [`Problem`], never with the
//! plain text of the framework.
//!
//! | Extractor | Reads | Refuses with |
//! |---|---|---|
//! | [`Params`] | the query string, decoded | `400` when it cannot be decoded |
//! | [`Pinned`] | `snapshot=<id>`, else the served snapshot | `503` before the first snapshot, `400` for what is not an id, `404` for an id the service does not hold |
//! | [`PageParams`] | `limit` and `cursor` | `400` for a `limit` outside 1 to 500 |
//!
//! Authentication is not an extractor: it is a layer over everything under `/api/`
//! (`super::middleware::authenticate`), so that no handler can be written without it.

use axum::extract::{FromRequestParts, Query};
use axum::http::request::Parts;

use target_core::model::SnapshotId;

use super::problem::{Problem, ProblemKind};
use super::state::AppState;

pub use super::state::Pinned;

/// The name of the parameter that pins a request to a snapshot.
pub const SNAPSHOT_PARAM: &str = "snapshot";
/// The name of the parameter that bounds a page.
pub const LIMIT_PARAM: &str = "limit";
/// The name of the parameter that continues a list.
pub const CURSOR_PARAM: &str = "cursor";

/// The items of a page when `limit` is not given.
pub const DEFAULT_LIMIT: usize = 50;
/// The most items of a page.
pub const MAX_LIMIT: usize = 500;

/// The query parameters of a request, decoded, in the order sent. Entity refs, edge ids and
/// snapshot ids travel here and never in the path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Params(Vec<(String, String)>);

impl Params {
    /// The parameters of a list of pairs.
    #[must_use]
    pub fn new(pairs: Vec<(String, String)>) -> Self {
        Self(pairs)
    }

    /// Every value of the parameter `name`, in the order sent.
    #[must_use]
    pub fn all(&self, name: &str) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
            .collect()
    }

    /// The value of a parameter that takes one.
    ///
    /// # Errors
    ///
    /// A `400` naming the parameter when it is given more than once.
    pub fn one(&self, name: &str) -> Result<Option<&str>, Problem> {
        match self.all(name).as_slice() {
            [] => Ok(None),
            [value] => Ok(Some(value)),
            _ => Err(Problem::invalid_parameter(
                name,
                "the parameter is given more than once",
            )),
        }
    }

    /// The value of a parameter that is required and takes one.
    ///
    /// # Errors
    ///
    /// A `400` naming the parameter when it is missing, empty or given more than once.
    pub fn required(&self, name: &str) -> Result<&str, Problem> {
        match self.one(name)? {
            Some(value) if !value.is_empty() => Ok(value),
            _ => Err(Problem::missing_parameter(name)),
        }
    }
}

impl<S: Sync> FromRequestParts<S> for Params {
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Query::<Vec<(String, String)>>::try_from_uri(&parts.uri)
            .map(|Query(pairs)| Self(pairs))
            .map_err(|_| {
                Problem::new(ProblemKind::InvalidParameter)
                    .with_detail("the query string cannot be decoded")
            })
    }
}

impl FromRequestParts<AppState> for Pinned {
    type Rejection = Problem;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Before anything is read from the request: nothing can be answered yet.
        let current = state.current().ok_or(ProblemKind::NoSnapshot)?;
        let params = Params::from_request_parts(parts, state).await?;
        let Some(wanted) = params.one(SNAPSHOT_PARAM)? else {
            return Ok(current);
        };
        let id: SnapshotId = wanted.parse().map_err(|_| {
            Problem::invalid_parameter(SNAPSHOT_PARAM, "not a snapshot id: 64 hexadecimal digits")
        })?;
        state
            .held(&id)
            .ok_or_else(|| ProblemKind::SnapshotNotHeld.into())
    }
}

/// The page a list request asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageParams {
    /// The most items of the page: [`DEFAULT_LIMIT`] when not given.
    pub limit: usize,
    /// The cursor, as the client sent it. It is opaque to the client and bound to a
    /// snapshot: the list endpoint decodes it.
    pub cursor: Option<String>,
}

impl PageParams {
    /// The page the parameters ask for.
    ///
    /// # Errors
    ///
    /// A `400` naming `limit` when it is not a number from 1 to [`MAX_LIMIT`], and one
    /// naming the parameter when `limit` or `cursor` is given more than once.
    pub fn of(params: &Params) -> Result<Self, Problem> {
        let limit = match params.one(LIMIT_PARAM)? {
            None => DEFAULT_LIMIT,
            Some(value) => match value.parse::<usize>() {
                Ok(limit) if (1..=MAX_LIMIT).contains(&limit) => limit,
                _ => {
                    return Err(Problem::invalid_parameter(
                        LIMIT_PARAM,
                        "a number from 1 to 500",
                    ));
                }
            },
        };
        Ok(Self {
            limit,
            cursor: params.one(CURSOR_PARAM)?.map(str::to_owned),
        })
    }
}

impl<S: Sync> FromRequestParts<S> for PageParams {
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Self::of(&Params::from_request_parts(parts, state).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(pairs: &[(&str, &str)]) -> Params {
        Params::new(
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        )
    }

    #[test]
    fn a_parameter_is_read_once_or_as_a_list() {
        let params = params(&[("remove", "a"), ("ref", "x"), ("remove", "b")]);
        assert_eq!(params.all("remove"), ["a", "b"]);
        assert_eq!(params.one("ref").expect("given once"), Some("x"));
        assert_eq!(params.one("absent").expect("not given"), None);
        assert_eq!(params.required("ref").expect("given"), "x");
        let twice = params.one("remove").expect_err("given twice");
        assert_eq!(twice.status(), 400);
        assert!(twice.body().contains(r#""parameter":"remove""#));
        let missing = params.required("to").expect_err("missing");
        assert!(missing.body().contains(r#""parameter":"to""#));
    }

    #[test]
    fn the_limit_defaults_to_50_and_is_refused_outside_1_to_500() {
        assert_eq!(
            PageParams::of(&params(&[])).expect("no parameter"),
            PageParams {
                limit: 50,
                cursor: None
            }
        );
        let page = PageParams::of(&params(&[("limit", "500"), ("cursor", "abc")])).expect("valid");
        assert_eq!((page.limit, page.cursor.as_deref()), (500, Some("abc")));
        assert_eq!(
            PageParams::of(&params(&[("limit", "1")]))
                .expect("valid")
                .limit,
            1
        );
        for refused in ["0", "501", "-1", "ten", "", "1.5"] {
            let problem = PageParams::of(&params(&[("limit", refused)])).expect_err(refused);
            assert_eq!(problem.status(), 400);
            assert!(problem.body().contains(r#""parameter":"limit""#));
        }
    }
}
