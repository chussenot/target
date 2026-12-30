//! The package: the four files somebody else applies, rendered in memory, all or none
//! (`docs/explanation/decisions/0022-operator-mode-litmus-3-33.md`).

use target_proposal::canonical_json::sha256_hex;
use target_proposal::{ApiVersion, PackageKind, PackageManifest, PackagedFile};

use crate::engine::RenderError;
use crate::exportable::Exportable;
use crate::{LITMUS_VERSION, TOOL_VERSION};

mod readme;

const README: &str = "README.md";
const MANIFEST: &str = "package.json";
const ENGINE: &str = "manifests/chaosengine.yaml";
const EXPERIMENT: &str = "manifests/chaosexperiment-pod-delete.yaml";

/// The pod-delete fault file of Litmus, byte for byte as published.
const FAULT_FILE: &str = include_str!("../../vendor/3.33.0/pod-delete-fault.yaml");

/// Where Litmus publishes it.
const FAULT_FILE_SOURCE: &str = "https://raw.githubusercontent.com/litmuschaos/chaos-charts/3.33.0/faults/kubernetes/pod-delete/fault.yaml";

/// The files of a package. There is no part of one: it is made whole, or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    files: Vec<PackageFile>,
}

/// A file of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageFile {
    /// The path in the package, with `/` between its parts.
    pub path: &'static str,
    /// The content.
    pub text: String,
}

impl Package {
    /// The four files, sorted by path.
    #[must_use]
    pub fn files(&self) -> &[PackageFile] {
        &self.files
    }
}

impl Exportable {
    /// The package: the same proposal always gives the same bytes.
    ///
    /// # Errors
    ///
    /// Fails when the proposal has no digest or a writer refuses a file.
    pub fn package(&self) -> Result<Package, RenderError> {
        let proposal = self.proposal().proposal();
        let mut files = vec![
            PackageFile {
                path: README,
                text: self.readme()?,
            },
            PackageFile {
                path: ENGINE,
                text: self.chaos_engine()?,
            },
            PackageFile {
                path: EXPERIMENT,
                text: FAULT_FILE.to_owned(),
            },
        ];
        let manifest = PackageManifest {
            api_version: ApiVersion::V1Alpha1,
            kind: PackageKind::LitmusPackage,
            proposal_id: proposal.id.clone(),
            proposal_digest: proposal.digest()?,
            tool_version: TOOL_VERSION.to_owned(),
            litmus_version: LITMUS_VERSION.to_owned(),
            litmus_mode: proposal.execution_requirements.litmus_mode,
            environment: self.proposal().workload().environment.clone(),
            files: files
                .iter()
                .map(|file| PackagedFile {
                    path: file.path.to_owned(),
                    sha256: sha256_hex(file.text.as_bytes()),
                    source: (file.path == EXPERIMENT).then(|| FAULT_FILE_SOURCE.to_owned()),
                })
                .collect(),
        };
        files.push(PackageFile {
            path: MANIFEST,
            text: manifest
                .to_json()
                .map_err(|error| RenderError::Json(error.to_string()))?,
        });
        files.sort_by_key(|file| file.path);
        Ok(Package { files })
    }
}
