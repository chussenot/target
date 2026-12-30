//! The answer to a request for a draft: what a draft is made from, or a typed refusal.
//!
//! | Target | Label | Answer |
//! |---|---|---|
//! | Component | `potential-spof`, `fan-in-hub`, `transit-point` | draft |
//! | API with one declared provider | `shared-api` | draft on the provider |
//! | API with several, or none | `shared-api` | `multi-provider-api`, `api-without-provider` |
//! | API | `potential-spof`, `fan-in-hub`, `transit-point` | `label-not-supported` |
//! | Resource with a declared selector | `potential-spof`, `fan-in-hub`, `transit-point` | draft |
//! | Resource with a declared selector | `shared-resource` | `label-not-supported` |
//! | Resource without one | any of these four | `resource-without-hints` |
//! | any | `cycle-member` | `cycle-member` |
//! | any | `fan-out-hub`, `cluster-coupling` | `label-not-supported` |
//! | any | none carried, or not the one asked | `no-label`, `label-not-carried` |
//! | an edge | any | `edge-target` |

use target_proposal::canonical_json::CanonicalJsonError;
use target_proposal::{LabelId as DraftLabel, Origin, ResolutionEntry};

use super::hints::{WorkloadHints, workload_hints};
use super::origin::{OriginError, origin, own_api, target_label};
use super::probe::probe_url;
use crate::analysis::Analysis;
use crate::dossier::{DossierError, DossierOptions, dossier};
use crate::dto::dossier::Dossier;
use crate::dto::proposal::{Refusal, RefusalReason};
use crate::dto::targets::LabelId;
use crate::model::Snapshot;
use crate::projection::NodeKind;
use crate::whatif::drop_reason;

/// The labels that give a draft for a Component or a Resource, the default one first.
const ABOUT_BEING_REQUIRED: [DraftLabel; 3] = [
    DraftLabel::PotentialSpof,
    DraftLabel::FanInHub,
    DraftLabel::TransitPoint,
];

/// The labels that give a draft for an API.
const ABOUT_SHARING: [DraftLabel; 1] = [DraftLabel::SharedApi];

/// What a draft is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftBasis {
    /// The origin of the draft, with the label chosen.
    pub origin: Origin,
    /// The other labels of the target that would also give a draft, the first by default
    /// first.
    pub other_labels: Vec<DraftLabel>,
    /// The declared owner of the target, by ref.
    pub owner: Option<String>,
    /// The entity whose workload the draft describes and whose answers it observes: the
    /// target, or the single declared provider of an API.
    pub observed_ref: String,
    /// What the catalog declares of the workload of [`Self::observed_ref`].
    pub workload: WorkloadHints,
    /// The entry of the URL of the one probe, with the path candidates the dossier of
    /// [`Self::observed_ref`] gives.
    pub probe_url: ResolutionEntry,
}

/// The answer to a request for a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// A draft is given.
    Draft(Box<DraftBasis>),
    /// None is, and this says why.
    Refusal(Refusal),
}

/// Why a request has no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecisionError {
    /// The ref names no target.
    #[error(transparent)]
    Dossier(#[from] DossierError),
    /// The edge id names no edge of the snapshot.
    #[error("not found: `{0}` is not a declared edge of the snapshot")]
    EdgeNotFound(String),
    /// The edge id names an edge of the snapshot that is not in the dependency projection.
    #[error("invalid: the edge `{id}` is outside the dependency projection: {reason}")]
    EdgeOutsideProjection {
        /// The edge id.
        id: String,
        /// Why the edge is not a dependency, in words.
        reason: &'static str,
    },
    /// The dossier does not state what an origin holds.
    #[error("invalid: no origin can be made from the dossier: {0}")]
    Origin(#[from] OriginError),
    /// A proposal cannot hold a count, such as a threshold beyond 2^53 - 1.
    #[error("invalid: no proposal can be made: {0}")]
    Proposal(#[from] CanonicalJsonError),
}

impl DecisionError {
    /// Whether the request named something the snapshot does not hold (`404` over HTTP).
    /// An edge outside the projection is an invalid request (`400`). The last two are no fault of
    /// the request, but of the analysis or of its configuration (`500`).
    #[must_use]
    pub const fn is_not_found(&self) -> bool {
        match self {
            Self::Dossier(error) => error.is_not_found(),
            Self::EdgeNotFound(_) => true,
            Self::EdgeOutsideProjection { .. } | Self::Origin(_) | Self::Proposal(_) => false,
        }
    }
}

/// Whether `asked` has the form of an edge id, `source class target`, and not of an entity ref: a
/// ref holds no space inside, and an edge id always does.
#[must_use]
pub fn is_edge_id(asked: &str) -> bool {
    asked.trim().contains(char::is_whitespace)
}

/// The answer for `asked`, an entity ref or the id of a dependency edge
/// (`source class target`), under `label`, or under the default label of the target.
///
/// # Errors
///
/// Fails when `asked` names nothing of the snapshot, or nothing a dossier exists for. A target
/// or a label no draft is given for is not an error: it is a [`Decision::Refusal`].
pub fn decide(
    snapshot: &Snapshot,
    analysis: &Analysis,
    asked: &str,
    label: Option<LabelId>,
) -> Result<Decision, DecisionError> {
    if is_edge_id(asked) {
        return edge(analysis, asked, label).map(Decision::Refusal);
    }
    let dossier = whole_dossier(snapshot, analysis, asked)?;
    // A target with a dossier is a node of the projection.
    let kind = analysis
        .projection()
        .index_of(&dossier.target.entity_ref)
        .map_or(NodeKind::Component, |ix| {
            analysis.projection().node(ix).kind
        });
    entity(snapshot, analysis, &dossier, kind, label)
}

/// The dossier with whole lists: the provision edge of an API is read from the edges it lists.
fn whole_dossier(
    snapshot: &Snapshot,
    analysis: &Analysis,
    entity_ref: &str,
) -> Result<Dossier, DossierError> {
    let options = DossierOptions {
        edge_limit: usize::MAX,
        ..DossierOptions::default()
    };
    dossier(snapshot, analysis, entity_ref, &options)
}

fn edge(
    analysis: &Analysis,
    asked: &str,
    label: Option<LabelId>,
) -> Result<Refusal, DecisionError> {
    let id = asked.trim().to_lowercase();
    let projection = analysis.projection();
    if projection.edge_index_of(&id).is_none() {
        let dropped = projection.dropped().iter().find(|edge| edge.id == id);
        return Err(match dropped {
            None => DecisionError::EdgeNotFound(id),
            Some(edge) => DecisionError::EdgeOutsideProjection {
                id,
                reason: drop_reason(edge.reason),
            },
        });
    }
    Ok(Refusal {
        reason: RefusalReason::EdgeTarget,
        explanation: format!(
            "`{id}` is a declared edge. An experiment on a declared edge needs a network fault, \
             which is not built."
        ),
        target_ref: None,
        edge_id: Some(id),
        label,
        ids: Vec::new(),
    })
}

fn entity(
    snapshot: &Snapshot,
    analysis: &Analysis,
    dossier: &Dossier,
    kind: NodeKind,
    asked: Option<LabelId>,
) -> Result<Decision, DecisionError> {
    let target = dossier.target.entity_ref.as_str();
    let refused = |reason, label, explanation, ids| {
        Ok(Decision::Refusal(Refusal {
            reason,
            explanation,
            target_ref: Some(target.to_owned()),
            edge_id: None,
            label,
            ids,
        }))
    };

    let carried: Vec<LabelId> = dossier.why.iter().map(|why| why.id()).collect();
    let Some(&first) = carried.first() else {
        return refused(
            RefusalReason::NoLabel,
            asked,
            format!("`{target}` carries no label under the analysis configuration in force."),
            Vec::new(),
        );
    };
    let supported: &[DraftLabel] = match kind {
        NodeKind::Api => &ABOUT_SHARING,
        NodeKind::Component | NodeKind::Resource => &ABOUT_BEING_REQUIRED,
    };
    let giving: Vec<DraftLabel> = supported
        .iter()
        .copied()
        .filter(|&label| carried.contains(&target_label(label)))
        .collect();
    let label = asked.unwrap_or_else(|| giving.first().map_or(first, |&label| target_label(label)));
    if !carried.contains(&label) {
        let held: Vec<String> = carried
            .iter()
            .map(|label| format!("`{}`", label.id()))
            .collect();
        return refused(
            RefusalReason::LabelNotCarried,
            Some(label),
            format!(
                "`{target}` does not carry `{}`. It carries {}.",
                label.id(),
                held.join(", ")
            ),
            Vec::new(),
        );
    }

    if label == LabelId::CycleMember {
        return refused(
            RefusalReason::CycleMember,
            Some(label),
            format!(
                "`{target}` is a member of a declared cycle: whether a member can start alone \
                 is not a question a pod deletion answers."
            ),
            Vec::new(),
        );
    }
    let hints = workload_hints(snapshot, target);
    let about_the_resource = kind == NodeKind::Resource
        && (label == LabelId::SharedResource || giving.iter().any(|&l| target_label(l) == label));
    if about_the_resource && !hints.declares_selector() {
        return refused(
            RefusalReason::ResourceWithoutHints,
            Some(label),
            format!(
                "`{target}` declares no Kubernetes label selector. Deleting a pod says nothing \
                 of a resource not declared to run as pods."
            ),
            Vec::new(),
        );
    }
    let Some(&chosen) = giving.iter().find(|&&l| target_label(l) == label) else {
        return refused(
            RefusalReason::LabelNotSupported,
            Some(label),
            not_supported(target, kind, label),
            Vec::new(),
        );
    };

    let mut observed_ref = target.to_owned();
    let mut workload = hints;
    let mut url = probe_url(&dossier.surfaces, target);
    if kind == NodeKind::Api {
        let providers = own_api(dossier).map_or(&[][..], |api| api.providers.ids.as_slice());
        match providers {
            [] => {
                return refused(
                    RefusalReason::ApiWithoutProvider,
                    Some(label),
                    format!("`{target}` has no declared provider, so no workload to observe."),
                    Vec::new(),
                );
            }
            [provider] => {
                observed_ref.clone_from(provider);
                workload = workload_hints(snapshot, provider);
                // A provider of an excluded type has no dossier: the API asked is then the only
                // surface that is read.
                url = match whole_dossier(snapshot, analysis, provider) {
                    Ok(observed) => probe_url(&observed.surfaces, provider),
                    Err(DossierError::ExcludedType { .. }) => {
                        probe_url(&dossier.surfaces, provider)
                    }
                    Err(error) => return Err(error.into()),
                };
            }
            several => {
                let named: Vec<String> = several.iter().map(|id| format!("`{id}`")).collect();
                return refused(
                    RefusalReason::MultiProviderApi,
                    Some(label),
                    format!(
                        "`{target}` has {} declared providers: {}. The catalog does not say \
                         whether either one suffices.",
                        several.len(),
                        named.join(", ")
                    ),
                    several.to_vec(),
                );
            }
        }
    }
    Ok(Decision::Draft(Box::new(DraftBasis {
        origin: origin(dossier, chosen)?,
        other_labels: giving
            .into_iter()
            .filter(|&other| other != chosen)
            .collect(),
        owner: dossier.target.owner.clone(),
        observed_ref,
        workload,
        probe_url: url,
    })))
}

/// Why a label the target carries gives no draft on a target of its kind.
fn not_supported(target: &str, kind: NodeKind, label: LabelId) -> String {
    let reason = match (kind, label) {
        (_, LabelId::FanOutHub) => {
            "It is about what the target requires, not about what requires it: not a question a \
             pod deletion answers."
        }
        (_, LabelId::ClusterCoupling) => {
            "It is about the connectivity of the declared graph: not a question a pod deletion \
             answers."
        }
        (NodeKind::Api, _) => "An API gives a draft under `shared-api` alone.",
        _ => {
            "A Resource gives a draft under `potential-spof`, `fan-in-hub` or `transit-point` \
             alone."
        }
    };
    format!(
        "`{target}` carries `{}`, which gives no draft. {reason}",
        label.id()
    )
}
