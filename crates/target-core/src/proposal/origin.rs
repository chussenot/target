//! The origin of a draft: the label, its evidence and the configuration, copied from the
//! dossier of the target. No metric is computed here and nothing is traversed: every value is
//! one the dossier states.
//!
//! The contract holds no floating-point number: a betweenness is copied as the text the JSON
//! dossier prints.

use target_proposal::{
    AnalysisConfiguration, BlastRadiusEvidence, DossierPointer, LabelEvidence, LabelId, Origin,
    RankEvidence, Sample, SharingEvidence, Thresholds, TransitEvidence,
};

use crate::dto::dossier::{ApiSurface, Dossier, EdgeDirection};
use crate::dto::targets::{Evidence, LabelId as TargetLabel, Sample as DossierSample};
use crate::model::EdgeClass;

/// Why the dossier gives no origin for a label.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OriginError {
    /// The target does not carry the label.
    #[error("the dossier states no label `{0}` for the target")]
    LabelNotCarried(&'static str),
    /// The evidence of the label is not the one its rule gives.
    #[error("the dossier states another evidence than the one of the label `{0}`")]
    OtherEvidence(&'static str),
    /// The API has no declared provider, several, or a provision edge the dossier leaves out.
    #[error("the dossier lists no `api-provision` edge from the API to a single provider")]
    NoProvisionEdge,
    /// The top percent is beyond what a proposal can hold.
    #[error("a top percent of {0} does not fit a proposal, which holds at most 255")]
    TopPercent(u32),
    /// A betweenness is not a finite number, so the dossier prints none.
    #[error("the dossier states a betweenness that is not a finite number")]
    Betweenness,
}

/// The label of the analysis a label of the contract is.
#[must_use]
pub const fn target_label(label: LabelId) -> TargetLabel {
    match label {
        LabelId::FanInHub => TargetLabel::FanInHub,
        LabelId::PotentialSpof => TargetLabel::PotentialSpof,
        LabelId::SharedApi => TargetLabel::SharedApi,
        LabelId::TransitPoint => TargetLabel::TransitPoint,
    }
}

/// The surface of the target itself, when the target is an API.
pub(super) fn own_api(dossier: &Dossier) -> Option<&ApiSurface> {
    dossier.surfaces.apis.iter().find(|api| api.is_target)
}

/// The origin of a draft for `label`, read from `dossier`, the dossier of the target built
/// with whole lists.
///
/// # Errors
///
/// Fails when the dossier does not state what an origin holds.
pub fn origin(dossier: &Dossier, label: LabelId) -> Result<Origin, OriginError> {
    let thresholds = &dossier.analysis.thresholds;
    let target_ref = &dossier.target.entity_ref;
    let snapshot_id = dossier.snapshot.id.as_str();
    Ok(Origin {
        snapshot_id: snapshot_id.to_owned(),
        tool_version: dossier.analysis.tool_version.clone(),
        analysis: AnalysisConfiguration {
            excluded_types: dossier.analysis.excluded_types.clone(),
            thresholds: Thresholds {
                top_percent: top_percent(thresholds.top_percent)?,
                fan_in_floor: thresholds.fan_in_floor,
                fan_out_floor: thresholds.fan_out_floor,
                transit_floor: thresholds.transit_floor,
                potential_spof_floor: thresholds.potential_spof_floor,
                separated_floor: thresholds.separated_floor,
            },
        },
        target_ref: target_ref.clone(),
        label_id: label,
        evidence: evidence(dossier, label)?,
        dossier: DossierPointer {
            target_ref: target_ref.clone(),
            snapshot_id: snapshot_id.to_owned(),
        },
    })
}

fn evidence(dossier: &Dossier, label: LabelId) -> Result<LabelEvidence, OriginError> {
    let wanted = target_label(label);
    let stated = dossier
        .why
        .iter()
        .find(|why| why.id() == wanted)
        .map(|why| &why.label.evidence)
        .ok_or(OriginError::LabelNotCarried(wanted.id()))?;
    Ok(match (label, stated) {
        (
            LabelId::FanInHub,
            Evidence::Rank {
                metric,
                value,
                floor,
                top_percent: percent,
                top_rank,
                rank,
                population,
                ids,
            },
        ) => LabelEvidence::Rank(RankEvidence {
            metric: metric.clone(),
            value: *value,
            floor: *floor,
            top_percent: top_percent(*percent)?,
            top_rank: *top_rank,
            rank: *rank,
            population: *population,
            ids: sample(ids),
        }),
        (
            LabelId::TransitPoint,
            Evidence::Transit {
                betweenness,
                before_normalization,
                floor,
                top_percent: percent,
                top_rank,
                rank,
                population,
                fan_in: Some(fan_in),
                fan_out: Some(fan_out),
                ..
            },
        ) => LabelEvidence::Transit(TransitEvidence {
            betweenness: decimal(*betweenness)?,
            before_normalization: decimal(*before_normalization)?,
            floor: *floor,
            top_percent: top_percent(*percent)?,
            top_rank: *top_rank,
            rank: *rank,
            population: *population,
            fan_in: *fan_in,
            fan_out: *fan_out,
        }),
        (
            LabelId::SharedApi,
            Evidence::Sharing {
                systems,
                owners,
                ids,
            },
        ) => LabelEvidence::Sharing(SharingEvidence {
            systems: sample(systems),
            owners: sample(owners),
            ids: sample(ids),
            provision_edge_id: provision_edge(dossier)
                .ok_or(OriginError::NoProvisionEdge)?
                .to_owned(),
        }),
        (
            LabelId::PotentialSpof,
            Evidence::BlastRadius {
                value,
                qualifier,
                floor,
                systems,
                owners,
                through_multi_provider_api,
            },
        ) => LabelEvidence::BlastRadius(BlastRadiusEvidence {
            value: *value,
            qualifier: qualifier.clone(),
            floor: *floor,
            systems: sample(systems),
            owners: sample(owners),
            through_multi_provider_api: sample(through_multi_provider_api),
        }),
        _ => return Err(OriginError::OtherEvidence(wanted.id())),
    })
}

fn sample(stated: &DossierSample) -> Sample {
    Sample {
        total: stated.total,
        sample: stated.sample.clone(),
    }
}

fn top_percent(stated: u32) -> Result<u8, OriginError> {
    u8::try_from(stated).map_err(|_| OriginError::TopPercent(stated))
}

/// A number as the JSON dossier prints it: the same serializer writes both.
pub(super) fn decimal(stated: f64) -> Result<String, OriginError> {
    if !stated.is_finite() {
        return Err(OriginError::Betweenness);
    }
    serde_json::to_string(&stated).map_err(|_| OriginError::Betweenness)
}

/// The id of the edge from the API, which is the target of the dossier, to its single declared
/// provider.
fn provision_edge(dossier: &Dossier) -> Option<&str> {
    let api = own_api(dossier)?;
    let [provider] = api.providers.ids.as_slice() else {
        return None;
    };
    // A list of one id can be the start of a longer one.
    if api.providers.count != 1 {
        return None;
    }
    dossier
        .surfaces
        .edges
        .listed
        .iter()
        .filter(|edge| edge.direction == EdgeDirection::Outgoing && edge.target == *provider)
        .flat_map(|edge| edge.classes.iter().zip(&edge.edge_ids))
        .find(|(class, _)| *class == EdgeClass::ApiProvision.as_str())
        .map(|(_, id)| id.as_str())
}
