//! A dossier with its lists cut (spec `http-api`, "Dossier lists bounded over HTTP").
//!
//! The dossier of a hub lists the thousands of entities of its blast radius. A service
//! answers with the first of them and the exact count: every list that stands beside its
//! count, an [`Ids`], an [`Entities`] or an [`Operations`], is cut at the limit, and the
//! count is left as it is. A list without a count is whole, since nothing beside it
//! could say what was left out: the labels, the surfaces, the questions, the unknowns and
//! the ids each of them names.
//!
//! The Markdown of a dossier is never rendered from a cut dossier: [`super::document`]
//! takes the whole one and its own list limit, and says what each list leaves out.

use crate::dto::dossier::{Dossier, Entities, Ids, Operations};

fn ids(list: &mut Ids, limit: usize) {
    list.ids.truncate(limit);
}

fn entities(list: &mut Entities, limit: usize) {
    list.entities.truncate(limit);
}

fn operations(list: &mut Operations, limit: usize) {
    list.operations.truncate(limit);
}

/// `dossier` with every list that stands beside its count cut at its first `list_limit`
/// items. The counts are those of the whole lists.
#[must_use]
pub fn bounded(mut dossier: Dossier, list_limit: usize) -> Dossier {
    for why in &mut dossier.why {
        ids(&mut why.supporting.nodes, list_limit);
        ids(&mut why.supporting.systems, list_limit);
        ids(&mut why.supporting.owners, list_limit);
    }

    let impact = &mut dossier.impact;
    ids(&mut impact.direct, list_limit);
    ids(&mut impact.via_excluded_type, list_limit);
    entities(&mut impact.transitive, list_limit);
    ids(&mut impact.systems, list_limit);
    ids(&mut impact.domains, list_limit);
    ids(&mut impact.owners, list_limit);
    ids(&mut impact.through_excluded_type, list_limit);
    for api in &mut impact.through_multi_provider_api {
        ids(&mut api.providers, list_limit);
    }

    let exposure = &mut dossier.exposure;
    ids(&mut exposure.direct, list_limit);
    ids(&mut exposure.via_excluded_type, list_limit);
    entities(&mut exposure.transitive, list_limit);
    ids(&mut exposure.shared_resources, list_limit);
    ids(&mut exposure.through_excluded_type, list_limit);

    for api in &mut dossier.surfaces.apis {
        ids(&mut api.providers, list_limit);
        entities(&mut api.consumers, list_limit);
        operations(&mut api.operations, list_limit);
    }
    for resource in &mut dossier.surfaces.resources {
        entities(&mut resource.required_by, list_limit);
    }

    let confidence = &mut dossier.confidence;
    ids(&mut confidence.definitions_parsed.apis, list_limit);
    ids(&mut confidence.definitions_parsed.not_parsed, list_limit);
    ids(&mut confidence.neighbors_declaring.neighbors, list_limit);
    ids(&mut confidence.neighbors_declaring.declaring, list_limit);

    dossier
}
