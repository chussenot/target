//! The targets document: every unmasked node of D with each dimension on its own and its
//! labels, in the order asked, and the dependency edges that carry a label (spec
//! `graph-analytics`, "Target ranking and sorting" and "Platform marking"; brief §7).
//!
//! [`report`] reads an [`Analysis`] and computes nothing of the graph: it orders and
//! filters rows. A filter selects rows and changes no value, and the platform marking
//! changes no value and no order. There is no composite score
//! (`docs/explanation/decisions/0012-ranking-without-score.md`), and no API operation is a row.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::TOOL_VERSION;
use crate::analysis::{Analysis, NodeAnalysis, SpreadSize};
use crate::dto::targets::{
    BlastRadiusCount, DepthCount, Dimension, EdgeTarget, Evidence, ExposureCount, FanCount, Group,
    GroupKind, GroupSummary, Label, LabelCount, LabelId, PlatformFilter, PlatformMarking,
    Population, Populations, Sample, Score, SharingCount, SpreadCount, Target, Targets,
    TargetsPage, TargetsPageReport, TargetsQuery, TargetsReport, UPPER_BOUND,
};
use crate::dto::{AnalysisInfo, Envelope, SnapshotInfo};
use crate::model::{Node, Snapshot};
use crate::projection::NodeIx;

mod document;

#[cfg(test)]
mod tests;

pub use document::{DEFAULT_LIST_LIMIT, document};

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

fn spread(size: SpreadSize) -> SpreadCount {
    SpreadCount {
        systems: count(size.systems),
        domains: count(size.domains),
        owners: count(size.owners),
    }
}

/// A list of refs or kinds as a filter reads it: lower case, sorted, without duplicates.
fn normalized(values: &[String]) -> Vec<String> {
    let set: BTreeSet<String> = values
        .iter()
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
        .collect();
    set.into_iter().collect()
}

/// The query as the document states it: every list in lower case, sorted, once each.
fn normalized_query(query: &TargetsQuery) -> TargetsQuery {
    let labels: BTreeSet<LabelId> = query.labels.iter().copied().collect();
    TargetsQuery {
        sort: query.sort,
        descending: query.descending,
        kinds: normalized(&query.kinds),
        systems: normalized(&query.systems),
        domains: normalized(&query.domains),
        owners: normalized(&query.owners),
        labels: labels.into_iter().collect(),
        platform: query.platform,
        q: query
            .q
            .as_ref()
            .map(|text| text.trim().to_lowercase())
            .filter(|text| !text.is_empty()),
    }
}

/// The name of a node the content does not describe: what follows the namespace in its id.
fn name_of(id: &str) -> &str {
    id.rsplit_once('/').map_or(id, |(_, name)| name)
}

fn target(analysis: &Analysis, ix: NodeIx, node: &NodeAnalysis, declared: Option<&Node>) -> Target {
    let projection = analysis.projection();
    let projected = projection.node(ix);
    Target {
        entity_ref: projected.id.clone(),
        kind: projected.kind.id().to_owned(),
        entity_type: declared.and_then(|node| node.entity_type.clone()),
        name: declared.map_or_else(
            || name_of(&projected.id).to_owned(),
            |node| node.name.clone(),
        ),
        title: declared.and_then(|node| node.title.clone()),
        owner: analysis.attributes().owner(ix).map(str::to_owned),
        system: analysis.attributes().system(ix).map(str::to_owned),
        domain: analysis.attributes().domain(ix).map(str::to_owned),
        platform: analysis.config().platform_entities.contains(&projected.id),
        blast_radius: BlastRadiusCount {
            count: count(node.blast_radius),
            qualifier: UPPER_BOUND.to_owned(),
            through_multi_provider_api: Sample::of(
                node.through_multi_provider_api
                    .iter()
                    .map(|&api| projection.node(api).id.clone()),
            ),
        },
        exposure: ExposureCount {
            count: count(node.exposure),
        },
        fan_in: FanCount {
            direct: count(node.fan_in.direct.len()),
            via_excluded: count(node.fan_in.via_excluded.len()),
            rank: count(node.fan_in_rank),
        },
        fan_out: FanCount {
            direct: count(node.fan_out.direct.len()),
            via_excluded: count(node.fan_out.via_excluded.len()),
            rank: count(node.fan_out_rank),
        },
        depth: DepthCount {
            above: count(node.depth.above),
            below: count(node.depth.below),
        },
        betweenness: Score {
            value: node.betweenness.value,
            before_normalization: node.betweenness.before_normalization,
            rank: count(node.betweenness.rank),
        },
        sharing: SharingCount {
            direct: spread(node.direct),
            transitive: spread(node.transitive),
        },
        labels: node.labels.clone(),
    }
}

/// The order of two targets on one dimension, the smallest value first.
fn by_dimension(dimension: Dimension, a: &Target, b: &Target) -> Ordering {
    match dimension {
        Dimension::BlastRadius => a.blast_radius.count.cmp(&b.blast_radius.count),
        Dimension::Exposure => a.exposure.count.cmp(&b.exposure.count),
        Dimension::FanIn => a.fan_in.direct.cmp(&b.fan_in.direct),
        Dimension::FanOut => a.fan_out.direct.cmp(&b.fan_out.direct),
        Dimension::DepthAbove => a.depth.above.cmp(&b.depth.above),
        Dimension::DepthBelow => a.depth.below.cmp(&b.depth.below),
        Dimension::Betweenness => a.betweenness.value.total_cmp(&b.betweenness.value),
        Dimension::DependentSystems => a
            .sharing
            .transitive
            .systems
            .cmp(&b.sharing.transitive.systems),
        Dimension::DependentOwners => a
            .sharing
            .transitive
            .owners
            .cmp(&b.sharing.transitive.owners),
    }
}

/// Whether `value` passes a filter: the filter is empty, or the value is one it names.
fn passes(filter: &[String], value: Option<&str>) -> bool {
    filter.is_empty() || value.is_some_and(|value| filter.iter().any(|kept| kept == value))
}

/// Whether a target passes every filter but the platform one.
fn selected(query: &TargetsQuery, target: &Target) -> bool {
    passes(&query.kinds, Some(&target.kind))
        && passes(&query.systems, target.system.as_deref())
        && passes(&query.domains, target.domain.as_deref())
        && passes(&query.owners, target.owner.as_deref())
        && (query.labels.is_empty()
            || target
                .labels
                .iter()
                .any(|label| query.labels.contains(&label.id)))
        && query.q.as_ref().is_none_or(|text| {
            // The query is in lower case already: see `normalized_query`.
            target.name.to_lowercase().contains(text)
                || target
                    .title
                    .as_ref()
                    .is_some_and(|title| title.to_lowercase().contains(text))
        })
}

/// The groups that the evidence of `labels` names, each once, by id: the cycles and the
/// islands of the analysis whose id an evidence holds. This is where the members of a
/// group are listed, so that no evidence repeats them.
fn groups<'a>(analysis: &Analysis, labels: impl Iterator<Item = &'a Label>) -> Vec<Group> {
    let named: BTreeSet<&str> = labels
        .filter_map(|label| match &label.evidence {
            Evidence::Cycle { group, .. } => Some(group.as_str()),
            Evidence::Separation { island, .. } => Some(island.as_str()),
            Evidence::Rank { .. }
            | Evidence::Transit { .. }
            | Evidence::Sharing { .. }
            | Evidence::BlastRadius { .. } => None,
        })
        .collect();
    if named.is_empty() {
        return Vec::new();
    }
    let projection = analysis.projection();
    let structure = analysis.structure();
    let group = |kind: GroupKind, members: &[NodeIx], through: Option<bool>| {
        let id = Group::id_of(kind, &projection.node(*members.first()?).id);
        named.contains(id.as_str()).then(|| Group {
            id,
            kind,
            size: count(members.len()),
            members: members
                .iter()
                .map(|&member| projection.node(member).id.clone())
                .collect(),
            excluded_type_members: members
                .iter()
                .filter(|&&member| projection.is_masked(member))
                .map(|&member| projection.node(member).id.clone())
                .collect(),
            through_multi_provider_api: through,
        })
    };
    let mut groups: Vec<Group> = structure
        .cycles()
        .iter()
        .filter_map(|cycle| {
            group(
                GroupKind::Cycle,
                &cycle.members,
                Some(cycle.through_multi_provider_api),
            )
        })
        .chain(
            structure
                .islands()
                .iter()
                .filter_map(|island| group(GroupKind::Island, &island.members, None)),
        )
        .collect();
    groups.sort_by(|a, b| a.id.cmp(&b.id));
    groups
}

/// The targets of `snapshot`, read from `analysis`, the analysis of that snapshot, in the
/// order and under the filters of `query`.
#[must_use]
pub fn report(snapshot: &Snapshot, analysis: &Analysis, query: &TargetsQuery) -> TargetsReport {
    Envelope {
        tool_version: TOOL_VERSION.to_owned(),
        snapshot: SnapshotInfo::of(snapshot),
        analysis: AnalysisInfo::with_labels(analysis.config(), snapshot),
        data: targets(snapshot, analysis, query),
    }
}

fn targets(snapshot: &Snapshot, analysis: &Analysis, query: &TargetsQuery) -> Targets {
    let query = normalized_query(query);
    let projection = analysis.projection();
    let thresholds = &analysis.config().thresholds;
    let declared: BTreeMap<&str, &Node> = snapshot
        .content
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();

    // Every target, in the order of the entity refs: a stable sort then keeps ties there.
    let all: Vec<Target> = analysis
        .targets()
        .map(|(ix, node)| {
            let declared = declared.get(projection.node(ix).id.as_str()).copied();
            target(analysis, ix, node, declared)
        })
        .collect();
    let total = all.len();
    let marked = all.iter().filter(|target| target.platform).count();
    let not_a_target = analysis
        .config()
        .platform_entities
        .iter()
        .filter(|entity| analysis.node_by_id(entity).is_none())
        .cloned()
        .collect();

    let mut filtered_out = 0;
    let mut rows: Vec<Target> = all
        .into_iter()
        .filter(|target| selected(&query, target))
        .filter(|target| match query.platform {
            PlatformFilter::All => true,
            PlatformFilter::Only => target.platform,
            PlatformFilter::Hide => {
                if target.platform {
                    filtered_out += 1;
                }
                !target.platform
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        let order = by_dimension(query.sort, a, b);
        if query.descending {
            order.reverse()
        } else {
            order
        }
    });

    let mut edges: Vec<EdgeTarget> = analysis
        .labelled_pairs()
        .filter(|(_, labels)| {
            query.labels.is_empty() || labels.iter().any(|label| query.labels.contains(&label.id))
        })
        .filter_map(|(ix, labels)| {
            let pair = projection.pair(ix);
            let score = analysis.betweenness().pair(ix)?;
            Some(EdgeTarget {
                source: projection.node(pair.source).id.clone(),
                target: projection.node(pair.target).id.clone(),
                edge_ids: projection.edge_ids(ix).map(str::to_owned).collect(),
                betweenness: Score {
                    value: score.value,
                    before_normalization: score.before_normalization,
                    rank: count(score.rank?),
                },
                labels: labels.to_vec(),
            })
        })
        .collect();
    // The pairs come in the order of source then target: ties stay there.
    edges.sort_by(|a, b| b.betweenness.value.total_cmp(&a.betweenness.value));

    let groups = groups(
        analysis,
        rows.iter()
            .flat_map(|target| &target.labels)
            .chain(edges.iter().flat_map(|edge| &edge.labels)),
    );

    let populations = analysis.populations();
    let population = |size: usize| Population {
        size: count(size),
        top_rank: count(thresholds.top_rank(size)),
    };
    Targets {
        query,
        populations: Populations {
            nodes: population(populations.nodes),
            edges: population(populations.edges),
        },
        excluded_nodes: count(projection.masked_count()),
        total: count(total),
        matched: count(rows.len()),
        platform: PlatformMarking {
            marked: count(marked),
            not_a_target,
            filtered_out,
        },
        label_counts: LabelId::ALL
            .into_iter()
            .map(|label| {
                let tally = analysis.tally(label);
                LabelCount {
                    id: label,
                    display_text: label.display_text().to_owned(),
                    targets: count(tally.nodes),
                    edges: count(tally.pairs),
                }
            })
            .collect(),
        targets: rows,
        edges,
        groups,
    }
}

/// One page of `report`, the targets of `analysis`: the rows from `offset`, at most `limit`
/// of them, the groups the labels of those rows name, each with a sample of its members,
/// and the facets of the snapshot. No dependency edge, and no cursor: the caller, which
/// knows what a cursor binds, sets it.
#[must_use]
pub fn page(
    report: TargetsReport,
    analysis: &Analysis,
    offset: usize,
    limit: usize,
) -> TargetsPageReport {
    let Envelope {
        tool_version,
        snapshot,
        analysis: info,
        data,
    } = report;
    let rows: Vec<Target> = data.targets.into_iter().skip(offset).take(limit).collect();
    let groups = groups(analysis, rows.iter().flat_map(|target| &target.labels))
        .into_iter()
        .map(GroupSummary::from)
        .collect();
    Envelope {
        tool_version,
        snapshot,
        analysis: info,
        data: TargetsPage {
            query: data.query,
            populations: data.populations,
            excluded_nodes: data.excluded_nodes,
            total: data.total,
            matched: data.matched,
            platform: data.platform,
            label_counts: data.label_counts,
            facets: analysis.facets().clone(),
            targets: rows,
            groups,
            next_cursor: None,
        },
    }
}
