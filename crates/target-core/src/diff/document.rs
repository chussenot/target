//! The diff document as a document a person reads: the same lists and the same counts as
//! the response it is built from, and nothing the response does not hold.
//!
//! Wording: a record is "added", "removed" or "changed" between two snapshots. The document
//! says what the catalog declared at two moments; it says nothing of impact.

use crate::document::{Block, Document, Line, catalog, text};
use crate::dto::SnapshotInfo;
use crate::dto::diff::{DiffReport, RecordChanges};
use crate::model::Finding;

/// How many items of each list the table and Markdown formats show when nothing else is
/// asked. The JSON document always holds them all.
pub const DEFAULT_LIST_LIMIT: usize = 50;

/// The first `limit` items of a list, and how many are left out; zero shows them all.
fn capped<T>(items: &[T], limit: usize) -> (&[T], usize) {
    if limit == 0 || items.len() <= limit {
        (items, 0)
    } else {
        (&items[..limit], items.len() - limit)
    }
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

fn number(value: usize) -> Line {
    vec![text(value.to_string())]
}

fn snapshot(info: &SnapshotInfo) -> Line {
    vec![
        catalog(info.id.as_str()),
        text(", first ingested "),
        catalog(info.first_ingested_at.clone()),
        text(", from "),
        catalog(info.catalog_url.clone()),
    ]
}

/// One list of a section: its heading with the count, then its items, capped.
fn list(blocks: &mut Vec<Block>, title: &str, items: Vec<Line>, limit: usize) {
    if items.is_empty() {
        return;
    }
    blocks.push(heading(3, format!("{title} ({})", items.len())));
    let (shown, left_out) = capped(&items, limit);
    blocks.push(Block::List(shown.to_vec()));
    if left_out > 0 {
        blocks.push(paragraph(format!(
            "{left_out} more not shown ({} in total). The JSON document lists them all.",
            items.len()
        )));
    }
}

fn records(blocks: &mut Vec<Block>, title: &str, changes: &RecordChanges, limit: usize) {
    blocks.push(heading(2, title));
    if changes.is_empty() {
        blocks.push(paragraph("None added, removed or changed."));
        return;
    }
    let ids =
        |ids: &[String]| -> Vec<Line> { ids.iter().map(|id| vec![catalog(id.clone())]).collect() };
    list(blocks, "Added", ids(&changes.added), limit);
    list(blocks, "Removed", ids(&changes.removed), limit);
    list(
        blocks,
        "Changed",
        changes
            .changed
            .iter()
            .map(|record| {
                // Field names are the tool's own: the names of the model.
                vec![
                    catalog(record.id.clone()),
                    text(format!(": {}", record.fields.join(", "))),
                ]
            })
            .collect(),
        limit,
    );
}

fn finding(finding: &Finding) -> Line {
    vec![
        catalog(finding.kind.clone()),
        text(" on "),
        catalog(finding.subject.clone()),
        text(": "),
        catalog(finding.detail.clone()),
    ]
}

/// The diff as a document. A list shows its first `list_limit` items and says how many it
/// leaves out; zero shows them all. Counts are never capped.
#[must_use]
pub fn document(report: &DiffReport, list_limit: usize) -> Document {
    let data = &report.data;
    let mut blocks = vec![
        heading(1, "TARGET snapshot diff"),
        Block::Facts(vec![
            ("Snapshot A (from)".to_owned(), snapshot(&report.from)),
            ("Snapshot B (to)".to_owned(), snapshot(&report.to)),
            (
                "Tool version".to_owned(),
                vec![text(report.tool_version.clone())],
            ),
        ]),
        paragraph(
            "Set arithmetic on ids. Added: present only in B. Removed: present only in A. \
             Changed: present in both with a different record; the names of the fields that \
             differ are listed. The diff compares what the two snapshots hold of the catalog: \
             it analyses neither.",
        ),
    ];
    if data.same_snapshot {
        blocks.push(paragraph(
            "A and B are the same snapshot: every list is empty.",
        ));
    }

    let row = |name: &str, added: usize, removed: usize, changed: Option<usize>| {
        vec![
            vec![text(name)],
            number(added),
            number(removed),
            changed.map_or_else(|| vec![text("-")], number),
        ]
    };
    let of = |changes: &RecordChanges| {
        (
            changes.added.len(),
            changes.removed.len(),
            Some(changes.changed.len()),
        )
    };
    let (nodes, edges, definitions) = (of(&data.nodes), of(&data.edges), of(&data.definitions));
    blocks.push(Block::Table {
        headers: ["Records", "Added", "Removed", "Changed"]
            .map(str::to_owned)
            .to_vec(),
        numeric: vec![false, true, true, true],
        rows: vec![
            row("Nodes", nodes.0, nodes.1, nodes.2),
            row("Edges", edges.0, edges.1, edges.2),
            row(
                "API definition records",
                definitions.0,
                definitions.1,
                definitions.2,
            ),
            row(
                "Findings",
                data.findings.added.len(),
                data.findings.removed.len(),
                None,
            ),
        ],
    });

    records(&mut blocks, "Nodes", &data.nodes, list_limit);
    records(&mut blocks, "Edges", &data.edges, list_limit);
    records(
        &mut blocks,
        "API definition records",
        &data.definitions,
        list_limit,
    );

    blocks.push(heading(2, "Findings"));
    if data.findings.is_empty() {
        blocks.push(paragraph("None added or removed."));
    } else {
        list(
            &mut blocks,
            "Added",
            data.findings.added.iter().map(finding).collect(),
            list_limit,
        );
        list(
            &mut blocks,
            "Removed",
            data.findings.removed.iter().map(finding).collect(),
            list_limit,
        );
    }

    blocks.push(heading(2, "Entities seen per kind"));
    if data.kind_counts.is_empty() {
        blocks.push(paragraph("No count differs."));
    } else {
        blocks.push(Block::Table {
            headers: ["Kind", "In A", "In B"].map(str::to_owned).to_vec(),
            numeric: vec![false, true, true],
            rows: data
                .kind_counts
                .iter()
                .map(|change| {
                    vec![
                        vec![catalog(change.kind.clone())],
                        vec![text(change.from.to_string())],
                        vec![text(change.to.to_string())],
                    ]
                })
                .collect(),
        });
    }
    if let Some(version) = data.schema_version {
        blocks.push(paragraph(format!(
            "The model schema version differs: {} in A, {} in B.",
            version.from, version.to
        )));
    }
    Document { blocks }
}
