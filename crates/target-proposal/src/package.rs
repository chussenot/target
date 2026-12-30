//! `package.json`: what a package an adapter wrote holds, and which proposal it is for
//! (`docs/explanation/architecture.md` §12.6).

use serde::Serialize;

use crate::contract::{ApiVersion, LitmusMode};

/// The manifest of a package: a document of TARGET, and no Kubernetes resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageManifest {
    /// The version of the contract.
    pub api_version: ApiVersion,
    /// What the document is.
    pub kind: PackageKind,
    /// The id of the proposal.
    pub proposal_id: String,
    /// The whole digest of the proposal: which version of it was exported.
    pub proposal_digest: String,
    /// The version of TARGET that wrote the package.
    pub tool_version: String,
    /// The version of Litmus the package is for.
    pub litmus_version: String,
    /// The mode of Litmus the package is for.
    pub litmus_mode: LitmusMode,
    /// The environment the package was exported for. A name: it binds the package to no cluster.
    pub environment: String,
    /// Every other file of the package, sorted by path.
    pub files: Vec<PackagedFile>,
}

/// The kinds of package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PackageKind {
    /// Files for Litmus.
    LitmusPackage,
}

/// A file of a package, identified by its content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackagedFile {
    /// The path in the package, with `/` between its parts.
    pub path: String,
    /// The SHA-256 of the bytes, in lower-case hexadecimal.
    pub sha256: String,
    /// Where the file was published, when it is carried unmodified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl PackageManifest {
    /// The document as indented JSON with a final line feed: the same manifest always gives the
    /// same bytes.
    ///
    /// # Errors
    ///
    /// Fails when the JSON writer refuses the value, which no manifest is known to cause.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let mut json = serde_json::to_string_pretty(self)?;
        json.push('\n');
        Ok(json)
    }
}
