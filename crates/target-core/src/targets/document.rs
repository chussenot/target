//! The targets document as a document a person reads: the same rows, the same values and
//! the same evidence as the response it is built from, and nothing the response does not
//! hold.
//!
//! Wording (brief §6, `docs/explanation/decisions/0011-upper-bound-wording.md`): a blast radius is an "upper
//! bound over declared dependencies" wherever it is printed, the label is "Potential SPOF",
//! and what is read from the catalog is "declared".

use crate::document::{Block, Document, Line, catalog, text};
use crate::dto::targets::{
    Dimension, EdgeTarget, Evidence, FanCount, Group, GroupKind, Label, LabelId, PlatformFilter,
    Sample, Target, TargetsQuery, TargetsReport, UPPER_BOUND,
};

/// How many rows of a table, how many members of a group and how many ids of an evidence
/// line the table and Markdown formats show when nothing else is asked. The JSON document
/// holds every row and every member of a group; an evidence holds a sample in every format.
pub const DEFAULT_LIST_LIMIT: usize = 50;

/// What a cell holds when there is nothing to say.
const NOTHING: &str = "-";

/// The first `limit` items of a list, and how many are left out; zero shows them all.
fn capped<T>(items: &[T], limit: usize) -> (&[T], usize) {
    if limit == 0 || items.len() <= limit {
        (items, 0)
    } else {
        (&items[..limit], items.len() - limit)
    }
}

fn number(value: u64) -> Line {
    vec![text(value.to_string())]
}

/// Refs, separated by commas, capped.
fn refs(line: &mut Line, ids: &[String], limit: usize) {
    let (shown, left_out) = capped(ids, limit);
    for (position, id) in shown.iter().enumerate() {
        if position > 0 {
            line.push(text(", "));
        }
        line.push(catalog(id.clone()));
    }
    if left_out > 0 {
        line.push(text(format!(" and {left_out} more")));
    }
    if ids.is_empty() {
        line.push(text("none"));
    }
}

/// The refs of a sample, separated by commas, capped, and how many of the whole list are
/// not shown: the total is the one of the whole list, never the length of the sample.
fn sampled(line: &mut Line, ids: &Sample, limit: usize) {
    let (shown, _) = capped(&ids.sample, limit);
    for (position, id) in shown.iter().enumerate() {
        if position > 0 {
            line.push(text(", "));
        }
        line.push(catalog(id.clone()));
    }
    let shown = u64::try_from(shown.len()).unwrap_or(u64::MAX);
    if ids.total > shown {
        line.push(text(format!(" and {} more", ids.total - shown)));
    }
    if ids.is_empty() {
        line.push(text("none"));
    }
}

/// `<count> <noun> (<refs>)`.
fn counted_refs(line: &mut Line, noun: &str, ids: &Sample, limit: usize) {
    line.push(text(format!("{} {noun}", ids.total)));
    if !ids.is_empty() {
        line.push(text(" ("));
        sampled(line, ids, limit);
        line.push(text(")"));
    }
}

/// One group, as a line: its id, what it is, its size and its members, capped.
fn group_line(group: &Group, limit: usize) -> Line {
    let mut line = vec![
        catalog(group.id.clone()),
        text(match group.kind {
            GroupKind::Cycle => format!(
                ": declared dependencies form a cycle of {} nodes: ",
                group.size
            ),
            GroupKind::Island => format!(
                ": island of {} nodes of the declared graph, direction dropped: ",
                group.size
            ),
        }),
    ];
    refs(&mut line, &group.members, limit);
    if !group.excluded_type_members.is_empty() {
        line.push(text(format!(
            "; {} of an excluded type: ",
            group.excluded_type_members.len()
        )));
        refs(&mut line, &group.excluded_type_members, limit);
    }
    if group.through_multi_provider_api == Some(true) {
        line.push(text("; through a multi-provider API"));
    }
    line
}

const fn dimension_name(dimension: Dimension) -> &'static str {
    match dimension {
        Dimension::BlastRadius => "blast radius (upper bound over declared dependencies)",
        Dimension::Exposure => "exposure",
        Dimension::FanIn => "direct fan-in",
        Dimension::FanOut => "direct fan-out",
        Dimension::DepthAbove => "depth above",
        Dimension::DepthBelow => "depth below",
        Dimension::Betweenness => "betweenness",
        Dimension::DependentSystems => "declared systems among the transitive dependents",
        Dimension::DependentOwners => "declared owners among the transitive dependents",
    }
}

fn filter_line(report: &TargetsReport) -> Line {
    let query: &TargetsQuery = &report.data.query;
    let mut line: Line = Vec::new();
    let part = |line: &mut Line, name: &str, values: &[String]| {
        if values.is_empty() {
            return;
        }
        if !line.is_empty() {
            line.push(text("; "));
        }
        line.push(text(format!("{name} ")));
        for (position, value) in values.iter().enumerate() {
            if position > 0 {
                line.push(text(" or "));
            }
            line.push(catalog(value.clone()));
        }
    };
    part(&mut line, "kind", &query.kinds);
    part(&mut line, "declared system", &query.systems);
    part(&mut line, "declared domain", &query.domains);
    part(&mut line, "declared owner", &query.owners);
    if !query.labels.is_empty() {
        if !line.is_empty() {
            line.push(text("; "));
        }
        let labels: Vec<&str> = query.labels.iter().map(|label| label.id()).collect();
        line.push(text(format!("label {}", labels.join(" or "))));
    }
    let platform = match query.platform {
        PlatformFilter::All => None,
        PlatformFilter::Only => Some("platform entities only".to_owned()),
        PlatformFilter::Hide => Some(format!(
            "platform entities filtered out ({} filtered out)",
            report.data.platform.filtered_out
        )),
    };
    if let Some(platform) = platform {
        if !line.is_empty() {
            line.push(text("; "));
        }
        line.push(text(platform));
    }
    if line.is_empty() {
        line.push(text("none"));
    }
    line
}

fn header(report: &TargetsReport) -> Vec<(String, Line)> {
    let data = &report.data;
    let mut excluded: Line = Vec::new();
    for (index, excluded_type) in report.analysis.excluded_types.iter().enumerate() {
        if index > 0 {
            excluded.push(text(", "));
        }
        let matched = report
            .analysis
            .excluded_counts
            .get(excluded_type)
            .copied()
            .unwrap_or(0);
        excluded.push(catalog(excluded_type.clone()));
        excluded.push(text(format!(" ({matched} excluded)")));
    }
    if excluded.is_empty() {
        excluded.push(text("none configured: no type was excluded"));
    }

    let mut facts: Vec<(String, Line)> = vec![
        (
            "Snapshot".to_owned(),
            vec![catalog(report.snapshot.id.as_str())],
        ),
        (
            "Snapshot first ingested".to_owned(),
            vec![catalog(report.snapshot.first_ingested_at.clone())],
        ),
        (
            "Tool version".to_owned(),
            vec![text(report.tool_version.clone())],
        ),
        ("Excluded component types".to_owned(), excluded),
        (
            "Nodes of an excluded type".to_owned(),
            vec![text(format!(
                "{} (never a target, in no count)",
                data.excluded_nodes
            ))],
        ),
    ];
    if let Some(thresholds) = &report.analysis.thresholds {
        facts.extend([
            (
                "Top percent (p)".to_owned(),
                number(u64::from(thresholds.top_percent)),
            ),
            ("Fan-in floor".to_owned(), number(thresholds.fan_in_floor)),
            ("Fan-out floor".to_owned(), number(thresholds.fan_out_floor)),
            ("Transit floor".to_owned(), number(thresholds.transit_floor)),
            (
                "Potential SPOF floor".to_owned(),
                number(thresholds.potential_spof_floor),
            ),
            (
                "Separated floor (s)".to_owned(),
                number(thresholds.separated_floor),
            ),
        ]);
    }
    let mut platform: Line = Vec::new();
    match report.analysis.platform_entities.as_deref() {
        None | Some([]) => platform.push(text("none configured")),
        Some(entities) => {
            refs(&mut platform, entities, 0);
            platform.push(text(format!(
                " ({} of the targets marked)",
                data.platform.marked
            )));
            if !data.platform.not_a_target.is_empty() {
                platform.push(text("; not a target of this snapshot: "));
                refs(&mut platform, &data.platform.not_a_target, 0);
            }
        }
    }
    facts.extend([
        ("Platform entities".to_owned(), platform),
        (
            "Sorted by".to_owned(),
            vec![text(format!(
                "{}, {} first; ties by entity ref",
                dimension_name(data.query.sort),
                if data.query.descending {
                    "greatest"
                } else {
                    "smallest"
                }
            ))],
        ),
        ("Filters".to_owned(), filter_line(report)),
        (
            "Targets listed".to_owned(),
            vec![text(format!("{} of {}", data.matched, data.total))],
        ),
    ]);
    facts
}

fn fan(fan: &FanCount) -> Line {
    if fan.via_excluded == 0 {
        number(fan.direct)
    } else {
        vec![text(format!(
            "{} (and {} via excluded types)",
            fan.direct, fan.via_excluded
        ))]
    }
}

fn label_names(labels: &[Label]) -> Line {
    if labels.is_empty() {
        return vec![text(NOTHING)];
    }
    let names: Vec<&str> = labels
        .iter()
        .map(|label| label.display_text.as_str())
        .collect();
    vec![text(names.join(", "))]
}

fn target_row(target: &Target) -> Vec<Line> {
    vec![
        vec![catalog(target.entity_ref.clone())],
        vec![catalog(target.kind.clone())],
        vec![text(if target.platform { "platform" } else { NOTHING })],
        number(target.blast_radius.count),
        number(target.exposure.count),
        fan(&target.fan_in),
        fan(&target.fan_out),
        number(target.depth.above),
        number(target.depth.below),
        vec![text(target.betweenness.value.to_string())],
        number(target.sharing.transitive.systems),
        number(target.sharing.transitive.owners),
        label_names(&target.labels),
    ]
}

/// `rank 1 of 10 (top 5 percent: rank 1 or better)`.
fn rank_text(rank: u64, population: u64, top_percent: u32, top_rank: u64) -> String {
    format!("rank {rank} of {population} (top {top_percent} percent: rank {top_rank} or better)")
}

/// One line of evidence: whom it is about, the label, and what supports it.
fn evidence_line(mut line: Line, label: &Label, limit: usize) -> Line {
    line.push(text(format!(", {}: ", label.display_text)));
    match &label.evidence {
        Evidence::Rank {
            metric,
            value,
            floor,
            top_percent,
            top_rank,
            rank,
            population,
            ids,
        } => {
            line.push(text(format!(
                "{metric} {value}, at least the floor of {floor}, {}; declared neighbours: ",
                rank_text(*rank, *population, *top_percent, *top_rank)
            )));
            sampled(&mut line, ids, limit);
        }
        Evidence::Transit {
            betweenness,
            before_normalization,
            floor,
            top_percent,
            top_rank,
            rank,
            population,
            fan_in,
            fan_out,
            edge_ids,
        } => {
            line.push(text(format!(
                "transit of declared dependency chains: betweenness {betweenness} \
                 ({before_normalization} before normalization, at least the floor of {floor}), {}",
                rank_text(*rank, *population, *top_percent, *top_rank)
            )));
            if let (Some(fan_in), Some(fan_out)) = (fan_in, fan_out) {
                line.push(text(format!("; fan-in {fan_in}, fan-out {fan_out}")));
            }
            if !edge_ids.is_empty() {
                line.push(text("; declared edges: "));
                refs(&mut line, edge_ids, limit);
            }
        }
        Evidence::Separation {
            separated,
            pieces,
            floor,
            island,
            island_size,
            edge_ids,
        } => {
            let (shown, left_out) = capped(pieces, limit);
            let mut sizes: Vec<String> = shown.iter().map(ToString::to_string).collect();
            if left_out > 0 {
                sizes.push(format!("{left_out} more"));
            }
            line.push(text(format!(
                "connectivity of the declared graph, direction dropped: separated \
                 {separated}, at least s = {floor}, pieces of {} out of the {island_size} \
                 nodes of ",
                sizes.join(" and ")
            )));
            line.push(catalog(island.clone()));
            if !edge_ids.is_empty() {
                line.push(text("; declared edges: "));
                refs(&mut line, edge_ids, limit);
            }
        }
        Evidence::Cycle {
            group,
            size,
            excluded_type_members,
            through_multi_provider_api,
        } => {
            line.push(text(format!(
                "declared dependencies form a cycle of {size} nodes, "
            )));
            line.push(catalog(group.clone()));
            if *excluded_type_members > 0 {
                line.push(text(format!(
                    "; {excluded_type_members} of an excluded type"
                )));
            }
            if *through_multi_provider_api {
                line.push(text("; through a multi-provider API"));
            }
        }
        Evidence::Sharing {
            systems,
            owners,
            ids,
        } => {
            line.push(text(if label.id == LabelId::SharedApi {
                "declared consumers: "
            } else {
                "direct dependents: "
            }));
            sampled(&mut line, ids, limit);
            line.push(text("; they span "));
            counted_refs(&mut line, "declared systems", systems, limit);
            line.push(text(" and "));
            counted_refs(&mut line, "declared owners", owners, limit);
        }
        Evidence::BlastRadius {
            value,
            qualifier,
            floor,
            systems,
            owners,
            through_multi_provider_api,
        } => {
            line.push(text(format!(
                "blast radius {value}, {qualifier}, at least the floor of {floor}; the \
                 transitive dependents span "
            )));
            counted_refs(&mut line, "declared systems", systems, limit);
            line.push(text(" and "));
            counted_refs(&mut line, "declared owners", owners, limit);
            if !through_multi_provider_api.is_empty() {
                line.push(text("; through a multi-provider API: "));
                sampled(&mut line, through_multi_provider_api, limit);
            }
        }
    }
    line
}

fn edge_name(edge: &EdgeTarget) -> Line {
    vec![
        catalog(edge.source.clone()),
        text(" requires "),
        catalog(edge.target.clone()),
    ]
}

/// The targets document as a document. A table shows its first `list_limit` rows, a group
/// its first `list_limit` members and an evidence line the first `list_limit` ids of its
/// samples, each saying how many it leaves out; zero shows all the response holds. Counts
/// are never capped.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn document(report: &TargetsReport, list_limit: usize) -> Document {
    let data = &report.data;
    let mut blocks = vec![
        Block::Heading {
            level: 1,
            line: vec![text("TARGET targets")],
        },
        Block::Facts(header(report)),
    ];
    let paragraph = |wording: String| Block::Paragraph(vec![text(wording)]);
    let more = |left_out: usize, total: usize, what: &str| {
        paragraph(format!(
            "{left_out} more {what} not shown ({total} in total). The JSON document lists \
             them all."
        ))
    };

    blocks.push(paragraph(format!(
        "A target is a Component, API or Resource of the declared dependency graph whose type \
         is not excluded. Each dimension has its own column; no column combines them. A blast \
         radius is an {UPPER_BOUND}: every declared dependency is read as required, and what \
         nobody declared is not in it. An API operation is not a row: it has the position of \
         its API. A rank is 1 plus the number of members with a strictly greater value, \
         among {} nodes (top {} percent: rank {} or better) and {} dependency edges (rank {} \
         or better). A platform entity is marked by the operator: the mark changes no value, \
         no rank, no label and no order.",
        data.populations.nodes.size,
        report
            .analysis
            .thresholds
            .map_or(0, |thresholds| thresholds.top_percent),
        data.populations.nodes.top_rank,
        data.populations.edges.size,
        data.populations.edges.top_rank,
    )));

    // Label counts, over the whole snapshot.
    blocks.push(Block::Heading {
        level: 2,
        line: vec![text("Labels")],
    });
    blocks.push(paragraph(
        "How many targets and dependency edges of the snapshot carry each label. Filters do \
         not change these counts."
            .to_owned(),
    ));
    blocks.push(Block::Table {
        headers: ["Label", "Identifier", "Targets", "Dependency edges"]
            .map(str::to_owned)
            .to_vec(),
        numeric: vec![false, false, true, true],
        rows: data
            .label_counts
            .iter()
            .map(|label| {
                vec![
                    vec![text(label.display_text.clone())],
                    vec![text(label.id.id())],
                    number(label.targets),
                    number(label.edges),
                ]
            })
            .collect(),
    });
    blocks.push(Block::List(
        LabelId::ALL
            .into_iter()
            .map(|label| vec![text(format!("{}: {}", label.display_text(), label.rule()))])
            .collect(),
    ));

    // The targets.
    blocks.push(Block::Heading {
        level: 2,
        line: vec![text(format!("Targets ({})", data.matched))],
    });
    let (shown, left_out) = capped(&data.targets, list_limit);
    blocks.push(Block::Table {
        headers: [
            "Target",
            "Kind",
            "Platform",
            "Blast radius, upper bound over declared dependencies",
            "Exposure",
            "Fan-in",
            "Fan-out",
            "Depth above",
            "Depth below",
            "Betweenness",
            "Dependent systems",
            "Dependent owners",
            "Labels",
        ]
        .map(str::to_owned)
        .to_vec(),
        numeric: vec![
            false, false, false, true, true, true, true, true, true, true, true, true, false,
        ],
        rows: shown.iter().map(target_row).collect(),
    });
    if left_out > 0 {
        blocks.push(more(left_out, data.targets.len(), "targets"));
    }

    blocks.push(Block::Heading {
        level: 3,
        line: vec![text("Label evidence")],
    });
    let evidence: Vec<Line> = shown
        .iter()
        .flat_map(|target| {
            target.labels.iter().map(|label| {
                evidence_line(vec![catalog(target.entity_ref.clone())], label, list_limit)
            })
        })
        .collect();
    if evidence.is_empty() {
        blocks.push(paragraph(
            "No target listed above carries a label.".to_owned(),
        ));
    } else {
        blocks.push(Block::List(evidence));
    }

    // The dependency edges that carry a label.
    blocks.push(Block::Heading {
        level: 2,
        line: vec![text(format!(
            "Dependency edges that carry a label ({})",
            data.edges.len()
        ))],
    });
    blocks.push(paragraph(
        "One row per pair of nodes joined by declared dependency edges, whatever their \
         classes. The filters by kind, system, domain, owner and platform entity select \
         targets only."
            .to_owned(),
    ));
    let (shown, left_out) = capped(&data.edges, list_limit);
    blocks.push(Block::Table {
        headers: [
            "Requires",
            "Required",
            "Declared edges",
            "Edge betweenness",
            "Rank",
            "Labels",
        ]
        .map(str::to_owned)
        .to_vec(),
        numeric: vec![false, false, false, true, true, false],
        rows: shown
            .iter()
            .map(|edge| {
                let mut edge_ids: Line = Vec::new();
                refs(&mut edge_ids, &edge.edge_ids, list_limit);
                vec![
                    vec![catalog(edge.source.clone())],
                    vec![catalog(edge.target.clone())],
                    edge_ids,
                    vec![text(edge.betweenness.value.to_string())],
                    number(edge.betweenness.rank),
                    label_names(&edge.labels),
                ]
            })
            .collect(),
    });
    if left_out > 0 {
        blocks.push(more(left_out, data.edges.len(), "dependency edges"));
    }
    let evidence: Vec<Line> = shown
        .iter()
        .flat_map(|edge| {
            edge.labels
                .iter()
                .map(|label| evidence_line(edge_name(edge), label, list_limit))
        })
        .collect();
    if !evidence.is_empty() {
        blocks.push(Block::Heading {
            level: 3,
            line: vec![text("Edge label evidence")],
        });
        blocks.push(Block::List(evidence));
    }

    // The groups the evidence names, each once.
    if !data.groups.is_empty() {
        blocks.push(Block::Heading {
            level: 2,
            line: vec![text(format!(
                "Cycles and islands named by the evidence ({})",
                data.groups.len()
            ))],
        });
        blocks.push(paragraph(
            "Each group is listed once, under the id the evidence gives. An island describes \
             connectivity of the declared graph only."
                .to_owned(),
        ));
        let (shown, left_out) = capped(&data.groups, list_limit);
        blocks.push(Block::List(
            shown
                .iter()
                .map(|group| group_line(group, list_limit))
                .collect(),
        ));
        if left_out > 0 {
            blocks.push(more(left_out, data.groups.len(), "groups"));
        }
    }

    Document { blocks }
}
