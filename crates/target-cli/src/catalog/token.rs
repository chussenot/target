//! The catalog token: read from the environment, sent in one header, shown nowhere.

use std::ffi::OsString;
use std::fmt;

use reqwest::header::HeaderValue;

use super::CatalogError;

/// The environment variable that holds the catalog token. No flag and no file does.
pub const CATALOG_TOKEN_ENV: &str = "TARGET_CATALOG_TOKEN";

/// The static token of the catalog (`docs/explanation/decisions/0004-catalog-access.md`).
///
/// The type has no `Display` and no accessor, and its `Debug` prints no part of the value:
/// the only way out is the `Authorization` header this module builds.
#[derive(Clone)]
pub struct CatalogToken {
    header: HeaderValue,
}

impl CatalogToken {
    /// The token held by [`CATALOG_TOKEN_ENV`].
    ///
    /// # Errors
    ///
    /// [`CatalogError::MissingToken`] when the variable is unset or empty,
    /// [`CatalogError::InvalidToken`] when its value cannot be sent in a header.
    pub fn from_environment() -> Result<Self, CatalogError> {
        Self::from_value(std::env::var_os(CATALOG_TOKEN_ENV))
    }

    /// The token from the value of [`CATALOG_TOKEN_ENV`], as the caller read it.
    ///
    /// # Errors
    ///
    /// As [`CatalogToken::from_environment`].
    pub fn from_value(value: Option<OsString>) -> Result<Self, CatalogError> {
        let value = value
            .filter(|value| !value.is_empty())
            .ok_or(CatalogError::MissingToken)?;
        let value = value
            .into_string()
            .map_err(|_| CatalogError::InvalidToken)?;
        let mut header = HeaderValue::from_str(&format!("Bearer {value}"))
            .map_err(|_| CatalogError::InvalidToken)?;
        // Keeps the value out of the `Debug` of the header and of anything that holds it.
        header.set_sensitive(true);
        Ok(Self { header })
    }

    /// The value of the `Authorization` header.
    pub(super) fn authorization(&self) -> HeaderValue {
        self.header.clone()
    }
}

impl fmt::Debug for CatalogToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CatalogToken(hidden)")
    }
}
