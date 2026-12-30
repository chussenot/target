//! The what-if document as a document a person reads: the same lists, the same counts and
//! the same wording as the response it is built from, and nothing the response does not
//! hold.
//!
//! Wording (brief §6, `docs/explanation/decisions/0011-upper-bound-wording.md`): the impact of a removal is an
//! "upper bound over declared dependencies"; a node "loses a declared dependency"; what is
//! read from the catalog is "declared". The document never says what a node that is not
//! listed can do.

use crate::document::{Block, Document, Line, catalog, text};
use crate::dto::targets::{LabelId, UPPER_BOUND};
use crate::dto::whatif::{GroupChange, GroupChanges, GroupSize, WhatIfReport};

/// How many rows of a table and how many items of a list the table and Markdown formats
/// show when nothing else is asked. The JSON document always holds them all.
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

fn paragraph(wording: impl Into<String>) -> Block {
    Block::Paragraph(vec![text(wording)])
}

fn heading(level: u8, wording: impl Into<String>) -> Block {
    Block::Heading {
        level,
        line: vec![text(wording)],
    }
}

fn more(left_out: usize, total: usize, what: &str) -> Block {
    paragraph(format!(
        "{left_out} more {what} not shown ({total} in total). The JSON document lists them all."
    ))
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

fn label_names(labels: &[LabelId]) -> Line {
    if labels.is_empty() {
        return vec![text(NOTHING)];
    }
    let names: Vec<&str> = labels.iter().map(|label| label.display_text()).collect();
    vec![text(names.join(", "))]
}

fn header(report: &WhatIfReport) -> Vec<(String, Line)> {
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
            vec![
                catalog(report.snapshot.id.as_str()),
                text(" (read, never changed: the removal is made on a copy in memory)"),
            ],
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
    ];
    if let Some(thresholds) = &report.analysis.thresholds {
        facts.push((
            "Label thresholds".to_owned(),
            vec![text(format!(
                "top percent (p) {}, fan-in floor {}, fan-out floor {}, transit floor {}, \
                 Potential SPOF floor {}, separated floor (s) {}",
                thresholds.top_percent,
                thresholds.fan_in_floor,
                thresholds.fan_out_floor,
                thresholds.transit_floor,
                thresholds.potential_spof_floor,
                thresholds.separated_floor
            ))],
        ));
    }
    facts.extend([
        (
            "Removed".to_owned(),
            vec![text(format!(
                "nodes named: {}; dependency edges named: {}; dependency edges that go with \
                 the removed nodes: {}",
                data.removed.nodes.len(),
                data.removed.edges.len(),
                data.removed.edges_of_removed_nodes
            ))],
        ),
        (
            "Betweenness".to_owned(),
            vec![text(if data.betweenness.recomputed {
                "recomputed on the reduced graph"
            } else {
                "not recomputed"
            })],
        ),
    ]);
    facts
}

/// What every list of groups says once: a size is a count of members, and a member can be
/// a node of an excluded type.
const SIZES: &str = "A size counts every member, nodes of an excluded type included; those \
                     are marked.";

fn group_size(line: &mut Line, group: &GroupSize) {
    line.push(catalog(group.id.clone()));
    line.push(text(if group.excluded_type_members == 0 {
        format!(" ({} nodes)", group.size)
    } else {
        format!(
            " ({} nodes, {} of an excluded type)",
            group.size, group.excluded_type_members
        )
    }));
}

fn group_line(change: &GroupChange, noun: &str, limit: usize) -> Line {
    let mut line = vec![
        catalog(change.before.id.clone()),
        text(format!(" of {} nodes (", change.before.size)),
    ];
    let (shown, _) = capped(&change.members.sample, limit);
    for (position, id) in shown.iter().enumerate() {
        if position > 0 {
            line.push(text(", "));
        }
        line.push(catalog(id.clone()));
    }
    let shown = u64::try_from(shown.len()).unwrap_or(u64::MAX);
    if change.members.total > shown {
        line.push(text(format!(" and {} more", change.members.total - shown)));
    }
    if !change.excluded_type_members.is_empty() {
        line.push(text(format!(
            "; {} of an excluded type: ",
            change.excluded_type_members.total
        )));
        let (marked, _) = capped(&change.excluded_type_members.sample, limit);
        for (position, id) in marked.iter().enumerate() {
            if position > 0 {
                line.push(text(", "));
            }
            line.push(catalog(id.clone()));
        }
        let marked = u64::try_from(marked.len()).unwrap_or(u64::MAX);
        if change.excluded_type_members.total > marked {
            line.push(text(format!(
                " and {} more",
                change.excluded_type_members.total - marked
            )));
        }
    }
    line.push(text(format!(
        "), {} of them removed: ",
        change.removed_members
    )));
    match change.after.as_slice() {
        [] => line.push(text(format!("the {noun} is gone"))),
        [one] => {
            line.push(text(format!("stays one {noun}, ")));
            group_size(&mut line, one);
        }
        several => {
            line.push(text(format!("becomes {} {noun}s: ", several.len())));
            let (shown, left_out) = capped(several, limit);
            for (position, part) in shown.iter().enumerate() {
                if position > 0 {
                    line.push(text(", "));
                }
                group_size(&mut line, part);
            }
            if left_out > 0 {
                line.push(text(format!(" and {left_out} more")));
            }
        }
    }
    line
}

fn groups(
    blocks: &mut Vec<Block>,
    title: &str,
    noun: &str,
    explanation: &str,
    changes: &GroupChanges,
    limit: usize,
) {
    blocks.push(heading(2, title));
    blocks.push(paragraph(format!(
        "{explanation} {} before the removal, {} in the reduced graph. {SIZES}",
        changes.before, changes.after
    )));
    if changes.changed.is_empty() {
        blocks.push(paragraph(format!("No {noun} changes.")));
        return;
    }
    let (shown, left_out) = capped(&changes.changed, limit);
    blocks.push(Block::List(
        shown
            .iter()
            .map(|change| group_line(change, noun, limit))
            .collect(),
    ));
    if left_out > 0 {
        blocks.push(more(left_out, changes.changed.len(), "changes"));
    }
}

/// The nodes that lose a declared dependency: the lists, then the counts.
fn impact(blocks: &mut Vec<Block>, report: &WhatIfReport, limit: usize) {
    let impact = &report.data.impact;
    blocks.push(heading(
        2,
        format!(
            "Nodes that lose a declared dependency ({}, {})",
            impact.count, impact.qualifier
        ),
    ));
    blocks.push(paragraph(format!(
        "Directly: the node requires a removed node, or is the source of a removed edge. \
         Transitively: the node reaches one of those through declared dependencies. {} \
         directly, {} transitively.",
        impact.direct.len(),
        impact.transitive.len()
    )));
    let rows: Vec<Vec<Line>> = impact
        .direct
        .iter()
        .map(|id| (id, "directly"))
        .chain(impact.transitive.iter().map(|id| (id, "transitively")))
        .map(|(id, how)| vec![vec![catalog(id.clone())], vec![text(how)]])
        .collect();
    if rows.is_empty() {
        blocks.push(paragraph("No node loses a declared dependency."));
    } else {
        let (shown, left_out) = capped(&rows, limit);
        blocks.push(Block::Table {
            headers: ["Node", "Loses a declared dependency"]
                .map(str::to_owned)
                .to_vec(),
            numeric: vec![false, false],
            rows: shown.to_vec(),
        });
        if left_out > 0 {
            blocks.push(more(left_out, rows.len(), "nodes"));
        }
    }

    let mut counts: Vec<Vec<Line>> = Vec::new();
    let mut counted = |attribute: &str, value: Line, nodes: u64| {
        counts.push(vec![vec![text(attribute)], value, number(nodes)]);
    };
    for (kind, &nodes) in &impact.by_kind {
        counted("kind", vec![catalog(kind.clone())], nodes);
    }
    for (system, &nodes) in &impact.by_system {
        counted("declared system", vec![catalog(system.clone())], nodes);
    }
    if impact.undeclared_system > 0 {
        counted(
            "declared system",
            vec![text("none declared")],
            impact.undeclared_system,
        );
    }
    for (domain, &nodes) in &impact.by_domain {
        counted("declared domain", vec![catalog(domain.clone())], nodes);
    }
    for (owner, &nodes) in &impact.by_owner {
        counted("declared owner", vec![catalog(owner.clone())], nodes);
    }
    if impact.undeclared_owner > 0 {
        counted(
            "declared owner",
            vec![text("none declared")],
            impact.undeclared_owner,
        );
    }
    if !counts.is_empty() {
        blocks.push(heading(3, format!("Counts, {UPPER_BOUND}")));
        let (shown, left_out) = capped(&counts, limit);
        blocks.push(Block::Table {
            headers: ["Counted by", "Value", "Nodes"].map(str::to_owned).to_vec(),
            numeric: vec![false, false, true],
            rows: shown.to_vec(),
        });
        if left_out > 0 {
            blocks.push(more(left_out, counts.len(), "counts"));
        }
    }
    if !impact.through_excluded_type.is_empty() {
        let mut line = vec![text(
            "Nodes of an excluded type that lose a declared dependency (crossed by \
             dependency chains, in no count): ",
        )];
        refs(&mut line, &impact.through_excluded_type, limit);
        blocks.push(Block::Paragraph(line));
    }
    if !impact.through_multi_provider_api.is_empty() {
        let mut line = vec![text(
            "Through a multi-provider API, each of whose declared providers is read as \
             required: ",
        )];
        refs(&mut line, &impact.through_multi_provider_api, limit);
        blocks.push(Block::Paragraph(line));
    }
}

fn removed(blocks: &mut Vec<Block>, report: &WhatIfReport, limit: usize) {
    let removed = &report.data.removed;
    blocks.push(heading(2, "Removed"));
    let mut items: Vec<Line> = Vec::new();
    for node in &removed.nodes {
        let mut line = vec![
            text("node "),
            catalog(node.entity_ref.clone()),
            text(" ("),
            catalog(node.kind.clone()),
        ];
        if node.excluded_type {
            line.push(text(
                ", an excluded type: crossed by dependency chains, never a target and in no \
                 count",
            ));
        }
        line.push(text(")"));
        items.push(line);
    }
    for edge in &removed.edges {
        let mut line = vec![
            text("declared edge "),
            catalog(edge.id.clone()),
            text(": "),
            catalog(edge.source.clone()),
            text(" requires "),
            catalog(edge.target.clone()),
        ];
        if edge.pair_still_joined {
            line.push(text(
                "; another declared edge still joins the two in the reduced graph",
            ));
        }
        items.push(line);
    }
    if items.is_empty() {
        blocks.push(paragraph("Nothing was removed."));
    } else {
        let (shown, left_out) = capped(&items, limit);
        blocks.push(Block::List(shown.to_vec()));
        if left_out > 0 {
            blocks.push(more(left_out, items.len(), "removed elements"));
        }
    }
}

fn changes(blocks: &mut Vec<Block>, report: &WhatIfReport, limit: usize) {
    let data = &report.data;

    blocks.push(heading(
        2,
        format!("Blast radius counts that change, {UPPER_BOUND}"),
    ));
    if data.blast_radius.changed.is_empty() {
        blocks.push(paragraph(
            "No blast radius count of a remaining target changes.",
        ));
    } else {
        let (shown, left_out) = capped(&data.blast_radius.changed, limit);
        blocks.push(Block::Table {
            headers: ["Target", "Before", "In the reduced graph"]
                .map(str::to_owned)
                .to_vec(),
            numeric: vec![false, true, true],
            rows: shown
                .iter()
                .map(|change| {
                    vec![
                        vec![catalog(change.entity_ref.clone())],
                        number(change.before),
                        number(change.after),
                    ]
                })
                .collect(),
        });
        if left_out > 0 {
            blocks.push(more(left_out, data.blast_radius.changed.len(), "targets"));
        }
    }

    blocks.push(heading(2, "Labels gained and lost"));
    let compared: Vec<&str> = data
        .labels
        .compared
        .iter()
        .map(|label| label.display_text())
        .collect();
    blocks.push(paragraph(format!(
        "Among the remaining targets and dependency edges, under the same thresholds. \
         Compared: {}.{}",
        compared.join(", "),
        if data.betweenness.recomputed {
            ""
        } else {
            " Transit point reads the betweenness, which was not recomputed: it was not \
             compared."
        }
    )));
    let mut rows: Vec<Vec<Line>> = data
        .labels
        .targets
        .iter()
        .map(|change| {
            vec![
                vec![catalog(change.entity_ref.clone())],
                label_names(&change.gained),
                label_names(&change.lost),
            ]
        })
        .collect();
    rows.extend(data.labels.edges.iter().map(|change| {
        vec![
            vec![
                catalog(change.source.clone()),
                text(" requires "),
                catalog(change.target.clone()),
            ],
            label_names(&change.gained),
            label_names(&change.lost),
        ]
    }));
    if rows.is_empty() {
        blocks.push(paragraph("No compared label is gained or lost."));
    } else {
        let (shown, left_out) = capped(&rows, limit);
        blocks.push(Block::Table {
            headers: ["Target or dependency edge", "Gained", "Lost"]
                .map(str::to_owned)
                .to_vec(),
            numeric: vec![false, false, false],
            rows: shown.to_vec(),
        });
        if left_out > 0 {
            blocks.push(more(left_out, rows.len(), "label changes"));
        }
    }
}

fn betweenness(blocks: &mut Vec<Block>, report: &WhatIfReport, limit: usize) {
    let betweenness = &report.data.betweenness;
    blocks.push(heading(2, "Betweenness"));
    blocks.push(paragraph(betweenness.note.clone()));
    if !betweenness.recomputed {
        return;
    }
    let after = |value: Option<f64>| {
        vec![text(value.map_or_else(
            || "removed".to_owned(),
            |value| value.to_string(),
        ))]
    };
    let mut rows: Vec<Vec<Line>> = betweenness
        .nodes
        .iter()
        .map(|change| {
            vec![
                vec![catalog(change.entity_ref.clone())],
                vec![text(change.before.to_string())],
                after(change.after),
            ]
        })
        .collect();
    rows.extend(betweenness.edges.iter().map(|change| {
        vec![
            vec![
                catalog(change.source.clone()),
                text(" requires "),
                catalog(change.target.clone()),
            ],
            vec![text(change.before.to_string())],
            after(change.after),
        ]
    }));
    if rows.is_empty() {
        blocks.push(paragraph("No rounded betweenness value changes."));
        return;
    }
    let (shown, left_out) = capped(&rows, limit);
    blocks.push(Block::Table {
        headers: [
            "Target or dependency edge",
            "Before",
            "In the reduced graph",
        ]
        .map(str::to_owned)
        .to_vec(),
        numeric: vec![false, true, true],
        rows: shown.to_vec(),
    });
    if left_out > 0 {
        blocks.push(more(left_out, rows.len(), "values"));
    }
}

/// The what-if document as a document. A table shows its first `list_limit` rows and a
/// list its first `list_limit` items, each saying how many it leaves out; zero shows them
/// all. Counts are never capped.
#[must_use]
pub fn document(report: &WhatIfReport, list_limit: usize) -> Document {
    let mut blocks = vec![
        heading(1, "TARGET what-if"),
        Block::Facts(header(report)),
        paragraph(format!(
            "What the declared dependency graph says without the removed nodes and edges. \
             Every declared dependency is read as required: a node is listed as soon as one \
             chain of declared dependencies leads from it to something removed. The lists \
             and counts are an {UPPER_BOUND}; what nobody declared is not in them."
        )),
    ];
    removed(&mut blocks, report, list_limit);
    impact(&mut blocks, report, list_limit);
    groups(
        &mut blocks,
        "Islands",
        "island",
        "An island is a connected part of the declared graph, direction dropped: \
         connectivity only.",
        &report.data.islands,
        list_limit,
    );
    groups(
        &mut blocks,
        "Cycles",
        "cycle",
        "A cycle is a group of nodes that require each other through declared dependencies.",
        &report.data.cycles,
        list_limit,
    );
    changes(&mut blocks, report, list_limit);
    betweenness(&mut blocks, report, list_limit);
    Document { blocks }
}
