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

use target_proposal::{LabelId as DraftLabel, Origin};

use super::hints::{WorkloadHints, workload_hints};
use super::origin::{OriginError, origin, own_api, target_label};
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
    /// The entity whose workload the draft describes and whose answers it observes: the
    /// target, or the single declared provider of an API.
    pub observed_ref: String,
    /// What the catalog declares of the workload of [`Self::observed_ref`].
    pub workload: WorkloadHints,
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
}

impl DecisionError {
    /// Whether the request named something the snapshot does not hold (`404` over HTTP).
    /// Every other error is an invalid request (`400`).
    #[must_use]
    pub const fn is_not_found(&self) -> bool {
        match self {
            Self::Dossier(error) => error.is_not_found(),
            Self::EdgeNotFound(_) => true,
            Self::EdgeOutsideProjection { .. } | Self::Origin(_) => false,
        }
    }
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
    // A ref holds no space inside, and an edge id always does.
    if asked.trim().contains(char::is_whitespace) {
        return edge(analysis, asked, label).map(Decision::Refusal);
    }
    let options = DossierOptions {
        // The provision edge of an API is read from the edges the dossier lists.
        edge_limit: usize::MAX,
        ..DossierOptions::default()
    };
    let dossier = dossier(snapshot, analysis, asked, &options)?;
    // A target with a dossier is a node of the projection.
    let kind = analysis
        .projection()
        .index_of(&dossier.target.entity_ref)
        .map_or(NodeKind::Component, |ix| {
            analysis.projection().node(ix).kind
        });
    entity(snapshot, &dossier, kind, label)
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
        observed_ref,
        workload,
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
