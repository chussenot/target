//! The API token of the service (spec `http-api`, "Bearer token authentication";
//! `docs/explanation/architecture.md` §8).
//!
//! The token is read from the environment variable [`API_TOKEN_ENV`] by the command line and
//! from nowhere else: no flag and no file holds it. The service keeps its SHA-256 digest and
//! not the token, so no log, no `Debug` and no response can show it. A presented credential
//! is hashed the same way and the two digests are compared in constant time: the time taken
//! says nothing of the length of the token or of how much of it was right.

use std::ffi::OsString;
use std::fmt;

use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// The environment variable that holds the API token. Unset or empty: no token is
/// configured, and the service listens on a loopback address only.
pub const API_TOKEN_ENV: &str = "TARGET_API_TOKEN";

/// The scheme of the `Authorization` header, compared without regard to case (RFC 9110).
const SCHEME: &[u8] = b"bearer";

/// The configured API token, as its digest.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiToken {
    digest: [u8; 32],
}

impl ApiToken {
    /// The token from the value of [`API_TOKEN_ENV`], as the caller read it. `None` when
    /// the variable is unset or empty.
    #[must_use]
    pub fn from_value(value: Option<OsString>) -> Option<Self> {
        let value = value.filter(|value| !value.is_empty())?;
        Some(Self {
            digest: Sha256::digest(value.as_encoded_bytes()).into(),
        })
    }

    /// Whether `presented` is the configured token.
    #[must_use]
    pub fn matches(&self, presented: &[u8]) -> bool {
        let presented: [u8; 32] = Sha256::digest(presented).into();
        bool::from(self.digest.ct_eq(&presented))
    }

    /// Whether the headers carry `Authorization: Bearer <token>` with the configured token,
    /// once and only once.
    #[must_use]
    pub fn authorizes(&self, headers: &HeaderMap) -> bool {
        let mut values = headers.get_all(AUTHORIZATION).iter();
        let (Some(value), None) = (values.next(), values.next()) else {
            return false;
        };
        let value = value.as_bytes();
        let Some((scheme, presented)) = value.split_at_checked(SCHEME.len() + 1) else {
            return false;
        };
        scheme[..SCHEME.len()].eq_ignore_ascii_case(SCHEME)
            && scheme[SCHEME.len()] == b' '
            && self.matches(presented)
    }
}

impl fmt::Debug for ApiToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiToken(hidden)")
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    const TOKEN: &str = "api-token-recognizable-value";

    fn token() -> ApiToken {
        ApiToken::from_value(Some(TOKEN.into())).expect("a token")
    }

    fn headers(values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(
                AUTHORIZATION,
                HeaderValue::from_str(value).expect("a header value"),
            );
        }
        headers
    }

    #[test]
    fn an_unset_or_empty_variable_configures_no_token() {
        assert!(ApiToken::from_value(None).is_none());
        assert!(ApiToken::from_value(Some(OsString::new())).is_none());
    }

    #[test]
    fn only_the_exact_token_as_a_bearer_credential_authorizes() {
        let token = token();
        assert!(token.authorizes(&headers(&[&format!("Bearer {TOKEN}")])));
        assert!(token.authorizes(&headers(&[&format!("bearer {TOKEN}")])));
        for refused in [
            String::new(),
            "Bearer".to_owned(),
            "Bearer ".to_owned(),
            TOKEN.to_owned(),
            format!("Basic {TOKEN}"),
            format!("Bearer  {TOKEN}"),
            format!("Bearer {TOKEN} "),
            format!("Bearer {TOKEN}x"),
            format!("Bearer {}", &TOKEN[..TOKEN.len() - 1]),
            format!("Bearer {}", TOKEN.to_uppercase()),
            format!("Bearer\t{TOKEN}"),
        ] {
            assert!(!token.authorizes(&headers(&[&refused])), "{refused:?}");
        }
        assert!(!token.authorizes(&headers(&[])));
    }

    #[test]
    fn two_authorization_headers_are_refused_even_when_one_is_right() {
        let right = format!("Bearer {TOKEN}");
        assert!(!token().authorizes(&headers(&[&right, "Bearer other"])));
        assert!(!token().authorizes(&headers(&[&right, &right])));
    }

    #[test]
    fn the_token_is_in_no_debug_output() {
        let shown = format!("{:?}", token());
        assert_eq!(shown, "ApiToken(hidden)");
    }
}
