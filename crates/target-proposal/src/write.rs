//! Writing a document of the contract as YAML: the same document always gives the same bytes.

use serde::Serialize;
use serde_saphyr::ser_options;

use crate::contract::Proposal;

/// The document could not be written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the document cannot be written as YAML: {0}")]
pub struct WriteError(String);

impl Proposal {
    /// The proposal as YAML, with a final line feed: fields in the order of the contract, a
    /// long text on one line, and quotes around every text another reader could take for
    /// something else than text (`docs/explanation/decisions/0019-rust-types-are-the-schema.md`).
    ///
    /// # Errors
    ///
    /// Fails when the YAML writer refuses the value, which no proposal is known to cause.
    pub fn to_yaml(&self) -> Result<String, WriteError> {
        yaml(self)
    }
}

/// A document of the contract as YAML, with a final line feed.
pub(crate) fn yaml(document: &impl Serialize) -> Result<String, WriteError> {
    // `yaml_12` stays off: it would leave `yes`, `no`, `on` and `off` without quotes, and the Go
    // reader of kubectl takes them for booleans.
    let options = ser_options! { folded_wrap_chars: usize::MAX };
    serde_saphyr::to_string_with_options(document, options)
        .map_err(|error| WriteError(error.to_string()))
}
