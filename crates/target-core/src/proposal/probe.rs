//! What the catalog says of the URL of a probe: never the URL, at most the paths a person can
//! put in it (`docs/explanation/decisions/0027-http-probes-get-only.md`).

use std::collections::BTreeSet;

use target_proposal::{ResolutionEntry, ResolutionEvidence, Source};

use crate::dto::dossier::{ApiSurface, Surfaces};
use crate::model::Operation;

/// The path of the fact in a draft, which has one probe.
pub const PROBE_URL: &str = "validation.probes[0].url";

const NO_ADDRESS: &str = "An address is never in the catalog, and none is guessed.";

const CANDIDATES: &str = "The path candidates are the declared `GET` operations that need no path \
                          parameter, of the APIs this entity alone is declared to provide.";

const NO_CANDIDATE: &str = "No path candidate is declared: no OpenAPI definition of an API this \
                            entity alone is declared to provide gives a `GET` operation that \
                            needs no path parameter.";

const NO_HEADER: &str = "A probe sends no header: an endpoint that needs a token cannot be probed.";

/// The entry of the URL of the probe that observes `observed`, read from the surfaces of a
/// dossier: its own, or those of an API it alone provides.
pub(super) fn probe_url(surfaces: &Surfaces, observed: &str) -> ResolutionEntry {
    let path_candidates: BTreeSet<&str> = surfaces
        .apis
        .iter()
        .filter(|api| provided_by_it_alone(api, observed))
        .flat_map(|api| &api.operations.operations)
        .filter_map(|operation| match operation {
            Operation::OpenApi { method, path } if method == "GET" && !path.contains('{') => {
                Some(path.as_str())
            }
            _ => None,
        })
        .collect();
    let found = if path_candidates.is_empty() {
        NO_CANDIDATE
    } else {
        CANDIDATES
    };
    ResolutionEntry {
        field: PROBE_URL.to_owned(),
        source: Source::Missing,
        rule: None,
        evidence: Some(ResolutionEvidence {
            annotation: None,
            reasoning: [NO_ADDRESS, found, NO_HEADER].map(str::to_owned).to_vec(),
            path_candidates: path_candidates.into_iter().map(str::to_owned).collect(),
        }),
        suggestion: None,
    }
}

/// With several providers, which one answers is ambiguous.
fn provided_by_it_alone(api: &ApiSurface, observed: &str) -> bool {
    api.providers.count == 1
        && api
            .providers
            .ids
            .iter()
            .all(|provider| provider == observed)
}
