//! The origin of a stored proposal against the label recomputed on the served snapshot
//! (`docs/explanation/decisions/0021-lifecycle-computed-id-and-digest.md`, "Comparing an
//! origin").
//!
//! The label is the one the analysis in force gives. The configuration the origin copied is
//! compared with the one in force and never analysed with: it is text of a file anybody can
//! write, and every proposal of a directory would cost an analysis of its own. For the same
//! reason a comparison cannot fail, and what it repeats of the file is escaped and cut.
//!
//! It reads what an [`Analysis`] already holds and traverses nothing.

use std::collections::BTreeSet;
use std::fmt::Display;

use target_proposal::{AnalysisConfiguration, LabelEvidence, Origin, Sample};

use super::origin::{decimal, target_label};
use crate::analysis::Analysis;
use crate::config::AnalysisConfig;
use crate::dto::proposal::{OriginDifference, OriginFact, OriginOutcome};
use crate::dto::targets::{Evidence, Sample as StatedSample};
use crate::model::{EdgeClass, Snapshot, edge_id};
use crate::normalize::normalized_ref;
use crate::projection::NodeIx;

/// The limit every output states beside the origin fact.
pub const HINTS_NOT_COMPARED: &str = "Workload hints are not compared: the Kubernetes \
     annotations a proposal copied, its namespace or its selector, may no longer be what the \
     catalog declares while its origin is `current`.";

/// The most characters shown of one text.
const LONGEST_SHOWN: usize = 128;

/// The most items shown of one list.
const MOST_SHOWN: usize = 10;

/// Compares the origin of a proposal with what the served snapshot gives under the analysis
/// configuration in force. `None` when no snapshot is served.
#[must_use]
pub fn compare_origin(origin: &Origin, served: Option<(&Snapshot, &Analysis)>) -> OriginFact {
    let (outcome, differences) = match served {
        None => (OriginOutcome::Unknown, Vec::new()),
        Some((snapshot, analysis)) => compared(origin, snapshot, analysis),
    };
    OriginFact {
        outcome,
        proposal_snapshot_id: shown(&origin.snapshot_id),
        served_snapshot_id: served.map(|(snapshot, _)| snapshot.id.as_str().to_owned()),
        differences,
        not_compared: HINTS_NOT_COMPARED.to_owned(),
    }
}

fn compared(
    origin: &Origin,
    snapshot: &Snapshot,
    analysis: &Analysis,
) -> (OriginOutcome, Vec<OriginDifference>) {
    let written = &origin.target_ref;
    let id = normalized_ref(written).unwrap_or_else(|| written.trim().to_lowercase());
    // Any entity of the snapshot: one that is no target, or no longer one, is not gone.
    let target = analysis.projection().index_of(&id);
    if target.is_none() && !snapshot.content.nodes.iter().any(|node| node.id == id) {
        return (OriginOutcome::Gone, Vec::new());
    }

    let mut differences = Differences(Vec::new());
    configuration(&origin.analysis, analysis.config(), &mut differences);

    let label = target_label(origin.label_id);
    let carried = target.and_then(|ix| {
        let labels = &analysis.node(ix)?.labels;
        let label = labels.iter().find(|carried| carried.id == label)?;
        Some((ix, &label.evidence))
    });
    match carried {
        Some((ix, now)) => evidence(&origin.evidence, now, analysis, ix, &mut differences),
        None => differences.0.push(OriginDifference {
            field: "origin.labelId".to_owned(),
            proposal: label.id().to_owned(),
            now: None,
            explanation: format!("`{}` no longer carries `{}`", shown(&id), label.id()),
        }),
    }

    let outcome = if differences.0.is_empty() {
        OriginOutcome::Current
    } else {
        OriginOutcome::Changed
    };
    (outcome, differences.0)
}

fn configuration(
    written: &AnalysisConfiguration,
    now: &AnalysisConfig,
    differences: &mut Differences,
) {
    differences.set(
        "analysis.excludedTypes",
        &written.excluded_types,
        now.excluded_types.iter(),
    );
    let (written, now) = (&written.thresholds, &now.thresholds);
    for (name, written, now) in [
        (
            "topPercent",
            u64::from(written.top_percent),
            u64::from(now.top_percent),
        ),
        ("fanInFloor", written.fan_in_floor, now.fan_in_floor),
        ("fanOutFloor", written.fan_out_floor, now.fan_out_floor),
        ("transitFloor", written.transit_floor, now.transit_floor),
        (
            "potentialSpofFloor",
            written.potential_spof_floor,
            now.potential_spof_floor,
        ),
        (
            "separatedFloor",
            written.separated_floor,
            now.separated_floor,
        ),
    ] {
        differences.value(&format!("analysis.thresholds.{name}"), &written, &now);
    }
}

/// Every value the origin copied, in the order of the contract. No `..` on the side of the
/// contract: a value added there does not compile until it is compared.
fn evidence(
    written: &LabelEvidence,
    now: &Evidence,
    analysis: &Analysis,
    target: NodeIx,
    differences: &mut Differences,
) {
    match (written, now) {
        (
            LabelEvidence::Rank(target_proposal::RankEvidence {
                metric,
                value,
                floor,
                top_percent,
                top_rank,
                rank,
                population,
                ids,
            }),
            Evidence::Rank {
                metric: now_metric,
                value: now_value,
                floor: now_floor,
                top_percent: now_top_percent,
                top_rank: now_top_rank,
                rank: now_rank,
                population: now_population,
                ids: now_ids,
            },
        ) => {
            differences.value("evidence.metric", metric, now_metric);
            differences.value("evidence.value", value, now_value);
            differences.value("evidence.floor", floor, now_floor);
            differences.value("evidence.topPercent", top_percent, now_top_percent);
            differences.value("evidence.topRank", top_rank, now_top_rank);
            differences.value("evidence.rank", rank, now_rank);
            differences.value("evidence.population", population, now_population);
            differences.sample("evidence.ids", ids, now_ids);
        }
        (
            LabelEvidence::Transit(target_proposal::TransitEvidence {
                betweenness,
                before_normalization,
                floor,
                top_percent,
                top_rank,
                rank,
                population,
                fan_in,
                fan_out,
            }),
            Evidence::Transit {
                betweenness: now_betweenness,
                before_normalization: now_before_normalization,
                floor: now_floor,
                top_percent: now_top_percent,
                top_rank: now_top_rank,
                rank: now_rank,
                population: now_population,
                fan_in: now_fan_in,
                fan_out: now_fan_out,
                edge_ids: _,
            },
        ) => {
            for (field, written, now) in [
                ("evidence.betweenness", betweenness, now_betweenness),
                (
                    "evidence.beforeNormalization",
                    before_normalization,
                    now_before_normalization,
                ),
            ] {
                differences.optional(field, written, decimal(*now).ok().as_ref());
            }
            differences.value("evidence.floor", floor, now_floor);
            differences.value("evidence.topPercent", top_percent, now_top_percent);
            differences.value("evidence.topRank", top_rank, now_top_rank);
            differences.value("evidence.rank", rank, now_rank);
            differences.value("evidence.population", population, now_population);
            differences.optional("evidence.fanIn", fan_in, now_fan_in.as_ref());
            differences.optional("evidence.fanOut", fan_out, now_fan_out.as_ref());
        }
        (
            LabelEvidence::Sharing(target_proposal::SharingEvidence {
                systems,
                owners,
                ids,
                provision_edge_id,
            }),
            Evidence::Sharing {
                systems: now_systems,
                owners: now_owners,
                ids: now_ids,
            },
        ) => {
            differences.sample("evidence.systems", systems, now_systems);
            differences.sample("evidence.owners", owners, now_owners);
            differences.sample("evidence.ids", ids, now_ids);
            differences.optional(
                "evidence.provisionEdgeId",
                provision_edge_id,
                provision_edge(analysis, target).as_ref(),
            );
        }
        (
            LabelEvidence::BlastRadius(target_proposal::BlastRadiusEvidence {
                value,
                qualifier,
                floor,
                systems,
                owners,
                through_multi_provider_api,
            }),
            Evidence::BlastRadius {
                value: now_value,
                qualifier: now_qualifier,
                floor: now_floor,
                systems: now_systems,
                owners: now_owners,
                through_multi_provider_api: now_through_multi_provider_api,
            },
        ) => {
            differences.value("evidence.value", value, now_value);
            differences.value("evidence.qualifier", qualifier, now_qualifier);
            differences.value("evidence.floor", floor, now_floor);
            differences.sample("evidence.systems", systems, now_systems);
            differences.sample("evidence.owners", owners, now_owners);
            differences.sample(
                "evidence.throughMultiProviderApi",
                through_multi_provider_api,
                now_through_multi_provider_api,
            );
        }
        // Validation holds no evidence to its label: a file can say anything here.
        _ => differences.value("evidence.kind", &written_kind(written), &now_kind(now)),
    }
}

/// The kind of an evidence, as the contract writes it.
const fn written_kind(evidence: &LabelEvidence) -> &'static str {
    match evidence {
        LabelEvidence::Rank(_) => "rank",
        LabelEvidence::Transit(_) => "transit",
        LabelEvidence::Sharing(_) => "sharing",
        LabelEvidence::BlastRadius(_) => "blastRadius",
    }
}

const fn now_kind(evidence: &Evidence) -> &'static str {
    match evidence {
        Evidence::Rank { .. } => "rank",
        Evidence::Transit { .. } => "transit",
        Evidence::Sharing { .. } => "sharing",
        Evidence::BlastRadius { .. } => "blastRadius",
        Evidence::Separation { .. } => "separation",
        Evidence::Cycle { .. } => "cycle",
    }
}

/// The id of the edge from an API to its single declared provider, when it has one.
fn provision_edge(analysis: &Analysis, api: NodeIx) -> Option<String> {
    let projection = analysis.projection();
    let [provider] = projection.declared_providers(api) else {
        return None;
    };
    let id = edge_id(&projection.node(api).id, EdgeClass::ApiProvision, provider);
    projection.edge_index_of(&id).map(|_| id)
}

/// The differences found, in the order of the contract. A field is given without the
/// `origin.` it starts with.
struct Differences(Vec<OriginDifference>);

impl Differences {
    fn value(&mut self, field: &str, written: &impl Display, now: &impl Display) {
        self.optional(field, written, Some(now));
    }

    fn optional(&mut self, field: &str, written: &impl Display, now: Option<&impl Display>) {
        let written = written.to_string();
        let now = now.map(ToString::to_string);
        if now.as_ref() == Some(&written) {
            return;
        }
        let written = shown(&written);
        let now = now.as_deref().map(shown);
        let is_now = now
            .as_ref()
            .map_or_else(|| "absent".to_owned(), |now| format!("`{now}`"));
        self.0.push(OriginDifference {
            explanation: format!(
                "`origin.{field}` is `{written}` in the proposal and {is_now} now"
            ),
            field: format!("origin.{field}"),
            proposal: written,
            now,
        });
    }

    /// The count of a sample, then its ids. A count alone says nothing of who left, and the
    /// ids nothing of what is beyond them.
    fn sample(&mut self, field: &str, written: &Sample, now: &StatedSample) {
        self.value(&format!("{field}.total"), &written.total, &now.total);
        self.set(&format!("{field}.sample"), &written.sample, &now.sample);
    }

    /// Two lists, whatever their order: a difference holds the items of one side alone.
    fn set<'a>(
        &mut self,
        field: &str,
        written: &'a [String],
        now: impl IntoIterator<Item = &'a String>,
    ) {
        let written: BTreeSet<&str> = written.iter().map(String::as_str).collect();
        let now: BTreeSet<&str> = now.into_iter().map(String::as_str).collect();
        if written == now {
            return;
        }
        let beside = if written.is_disjoint(&now) {
            ""
        } else {
            ", beside what both hold"
        };
        let only_written: Vec<&str> = written.difference(&now).copied().collect();
        let only_now: Vec<&str> = now.difference(&written).copied().collect();
        self.0.push(OriginDifference {
            field: format!("origin.{field}"),
            explanation: format!(
                "`origin.{field}` holds {} in the proposal and {} now{beside}",
                listed(&only_written, "`"),
                listed(&only_now, "`")
            ),
            proposal: listed(&only_written, ""),
            now: Some(listed(&only_now, "")),
        });
    }
}

/// The first items of a list between quotes, and how many more there are.
fn listed(items: &[&str], quote: &str) -> String {
    if items.is_empty() {
        return "nothing".to_owned();
    }
    let mut text = items
        .iter()
        .take(MOST_SHOWN)
        .map(|item| format!("{quote}{}{quote}", shown(item)))
        .collect::<Vec<String>>()
        .join(", ");
    if items.len() > MOST_SHOWN {
        text.push_str(&format!(" and {} more", items.len() - MOST_SHOWN));
    }
    text
}

/// Text of a file nobody checked: on one line, with nothing invisible, and cut when long.
fn shown(text: &str) -> String {
    let mut shown: String = text
        .chars()
        .take(LONGEST_SHOWN)
        .flat_map(char::escape_debug)
        .collect();
    if text.chars().nth(LONGEST_SHOWN).is_some() {
        shown.push('…');
    }
    shown
}
