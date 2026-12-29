//! Analysis configuration: what an analysis is told beside the snapshot. It is never part
//! of a snapshot or of its id, and every output prints it (`docs/architecture.md` §4).

use std::collections::BTreeSet;

/// The component types excluded when none is configured (brief §3.2).
pub const DEFAULT_EXCLUDED_TYPES: [&str; 1] = ["library"];

/// The configuration of an analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisConfig {
    /// The component types the type filter excludes. Exact type names: `library` does not
    /// match `web-library`.
    pub excluded_types: BTreeSet<String>,
}

impl AnalysisConfig {
    /// A configuration that excludes the given component types, and those only.
    #[must_use]
    pub fn excluding<I, S>(types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            excluded_types: types.into_iter().map(Into::into).collect(),
        }
    }
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self::excluding(DEFAULT_EXCLUDED_TYPES)
    }
}
