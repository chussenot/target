//! The table format of `target proposal status`, from its document and from nothing else.
//!
//! The text of a file, its name included, is written on one line with nothing invisible: it
//! cannot drive a terminal, nor look like a line of the report. A sentence that names a label is
//! an item of a list, which is never wrapped.

use target_core::document::{Block, Document, Line, text};
use target_core::dto::proposal::OriginFact;
use target_core::dto::{AnalysisInfo, SnapshotInfo};

use super::{
    ProposalEntry, ProposalsReport, ReadingName, ReportReason, ResultFact, ResultVersion,
    RunTimeFact, StatusDocument, workloads_of,
};

/// The most characters shown of one text of a file.
const LONGEST_SHOWN: usize = 512;

const THREE_FACTS: &str = "Three separate facts for each proposal, computed now and stored \
                           nowhere: completeness, from the file; origin, from the snapshot; \
                           results, from the result files.";

const RESULTS_LIMIT: &str = "A result is what one run gave, once, in one environment. It changes \
                             no label, no rank and no dossier.";

pub(super) fn document(document: &StatusDocument) -> Document {
    let mut blocks = vec![heading(1, "TARGET stored proposals")];
    let data = match document {
        StatusDocument::Compared(envelope) => {
            blocks.push(Block::Facts(provenance(
                &envelope.tool_version,
                &envelope.snapshot,
                &envelope.analysis,
            )));
            &envelope.data
        }
        StatusDocument::NoSnapshot { tool_version, data } => {
            blocks.push(Block::Facts(vec![
                fact("Snapshot", "none: nothing was ingested"),
                fact("Tool version", tool_version),
            ]));
            data
        }
    };
    blocks.push(paragraph(THREE_FACTS));
    proposals(data, &mut blocks);
    if !data.results_without_proposal.is_empty() {
        blocks.push(counted_heading(
            "Results whose proposal is not listed",
            data.results_without_proposal.len(),
        ));
        blocks.push(paragraph(
            "No file has the id of their proposal, or several have it.",
        ));
        for result in &data.results_without_proposal {
            result_blocks(result, &mut blocks);
        }
    }
    if !data.duplicates.is_empty() {
        blocks.push(counted_heading("Duplicate ids", data.duplicates.len()));
        blocks.push(paragraph(
            "Several files have one id: none of them is listed as a proposal.",
        ));
        blocks.push(Block::List(
            data.duplicates
                .iter()
                .map(|duplicate| {
                    let files: Vec<String> =
                        duplicate.files.iter().map(|file| shown(file)).collect();
                    line(format!("{}: {}", shown(&duplicate.id), files.join(", ")))
                })
                .collect(),
        ));
    }
    if !data.unread.is_empty() {
        blocks.push(counted_heading("Files not read", data.unread.len()));
        blocks.push(Block::List(
            data.unread
                .iter()
                .flat_map(|unread| {
                    let file = shown(&unread.file);
                    unread
                        .reasons
                        .iter()
                        .map(move |reason| line(format!("{file}: {}", shown(&reason.message))))
                })
                .collect(),
        ));
    }
    Document { blocks }
}

fn provenance(
    tool_version: &str,
    snapshot: &SnapshotInfo,
    analysis: &AnalysisInfo,
) -> Vec<(String, Line)> {
    let excluded: Vec<String> = analysis
        .excluded_types
        .iter()
        .map(|excluded| {
            let count = analysis.excluded_counts.get(excluded).unwrap_or(&0);
            format!("{} ({count} excluded)", shown(excluded))
        })
        .collect();
    let excluded = if excluded.is_empty() {
        "none configured".to_owned()
    } else {
        excluded.join(", ")
    };
    let mut facts = vec![
        fact("Snapshot", snapshot.id.as_str()),
        fact(
            "Snapshot first ingested",
            &shown(&snapshot.first_ingested_at),
        ),
        fact("Tool version", tool_version),
        fact("Excluded component types", &excluded),
    ];
    if let Some(thresholds) = &analysis.thresholds {
        for (name, value) in [
            ("Top percent (p)", u64::from(thresholds.top_percent)),
            ("Fan-in floor", thresholds.fan_in_floor),
            ("Fan-out floor", thresholds.fan_out_floor),
            ("Transit floor", thresholds.transit_floor),
            ("Potential SPOF floor", thresholds.potential_spof_floor),
            ("Separated floor (s)", thresholds.separated_floor),
        ] {
            facts.push(fact(name, &value.to_string()));
        }
    }
    facts
}

fn proposals(data: &ProposalsReport, blocks: &mut Vec<Block>) {
    blocks.push(counted_heading("Proposals", data.proposals.len()));
    let headers = [
        "File",
        "Target",
        "Label",
        "Completeness",
        "Origin",
        "Results",
    ];
    blocks.push(Block::Table {
        headers: headers.map(ToOwned::to_owned).to_vec(),
        numeric: vec![false; headers.len()],
        rows: data.proposals.iter().map(row).collect(),
    });
    let Some(first) = data.proposals.first() else {
        return;
    };
    // The same for every origin.
    blocks.push(paragraph(&first.origin.not_compared));
    blocks.push(paragraph(RESULTS_LIMIT));
    for proposal in &data.proposals {
        detail(proposal, blocks);
    }
}

fn row(proposal: &ProposalEntry) -> Vec<Line> {
    let results: Vec<String> = proposal
        .results
        .iter()
        .map(|result| match result.version {
            Some(ResultVersion::Another) => format!("{} (another version)", result.reading.id()),
            _ => result.reading.id().to_owned(),
        })
        .collect();
    vec![
        line(shown(&proposal.file)),
        line(shown(&proposal.target_ref)),
        line(proposal.label_id.display_text()),
        line(proposal.completeness.outcome.name()),
        line(proposal.origin.outcome.id()),
        line(if results.is_empty() {
            "none".to_owned()
        } else {
            results.join(", ")
        }),
    ]
}

fn detail(proposal: &ProposalEntry, blocks: &mut Vec<Block>) {
    blocks.push(heading(2, &shown(&proposal.file)));
    blocks.push(Block::Facts(vec![
        fact("Id", &shown(&proposal.id)),
        fact("Digest", &proposal.digest),
        fact("Title", &shown(&proposal.title)),
    ]));

    let completeness = &proposal.completeness;
    blocks.push(heading(
        3,
        &format!("Completeness: {}", completeness.outcome.name()),
    ));
    if !completeness.reasons.is_empty() {
        blocks.push(reasons(&completeness.reasons));
    }

    origin(&proposal.origin, blocks);

    blocks.push(heading(3, &format!("Results: {}", proposal.results.len())));
    for result in &proposal.results {
        result_blocks(result, blocks);
    }
}

fn origin(origin: &OriginFact, blocks: &mut Vec<Block>) {
    blocks.push(heading(3, &format!("Origin: {}", origin.outcome.id())));
    blocks.push(Block::Facts(vec![
        // Escaped by the comparison.
        fact("Snapshot of the proposal", &origin.proposal_snapshot_id),
        fact(
            "Snapshot compared",
            origin.served_snapshot_id.as_deref().unwrap_or("none"),
        ),
    ]));
    if !origin.differences.is_empty() {
        blocks.push(Block::List(
            origin
                .differences
                .iter()
                .map(|difference| line(difference.explanation.clone()))
                .collect(),
        ));
    }
}

fn result_blocks(result: &ResultFact, blocks: &mut Vec<Block>) {
    let digest = shown(&result.proposal_digest);
    let version = match result.version {
        Some(ResultVersion::This) => fact("Version", "this one"),
        Some(ResultVersion::Another) => {
            fact("Version", &format!("another, with the digest {digest}"))
        }
        None => fact(
            "Proposal",
            &format!("{}, with the digest {digest}", shown(&result.proposal_id)),
        ),
    };
    let time = match &result.time {
        RunTimeFact::ChaosEngine { at } => format!("{}, from the ChaosEngine", shown(at)),
        RunTimeFact::NotKnown => "not known".to_owned(),
    };
    blocks.push(Block::Facts(vec![
        fact("Result file", &shown(&result.file)),
        version,
        fact("Time of the run", &time),
        fact("Litmus verdict", &shown(&result.verdict)),
        fact("Litmus selected", &workloads_of(&result.workloads)),
    ]));
    let said = said_by_the_summary(result.reading);
    let explanation = result.explanation.iter().filter(|text| **text != said);
    blocks.push(Block::List(
        std::iter::once(&result.summary)
            .chain(explanation)
            .map(|text| line(shown(text)))
            .collect(),
    ));
}

/// The sentence `target result attach` begins an explanation with: the summary says it, and names
/// the environment.
fn said_by_the_summary(reading: ReadingName) -> String {
    format!(
        "The outcome {}. It was observed once, in one environment.",
        reading.words()
    )
}

fn reasons(reasons: &[ReportReason]) -> Block {
    Block::List(
        reasons
            .iter()
            .map(|reason| line(shown(&reason.message)))
            .collect(),
    )
}

fn line(wording: impl Into<String>) -> Line {
    vec![text(wording)]
}

fn fact(name: &str, value: &str) -> (String, Line) {
    (name.to_owned(), line(value))
}

fn heading(level: u8, wording: &str) -> Block {
    Block::Heading {
        level,
        line: line(wording),
    }
}

fn counted_heading(wording: &str, count: usize) -> Block {
    heading(2, &format!("{wording} ({count})"))
}

fn paragraph(wording: &str) -> Block {
    Block::Paragraph(line(wording))
}

/// Text of a file nobody checked: on one line, with nothing invisible, and cut when long. Quotes
/// and backslashes stay: a reason was escaped once already.
fn shown(text: &str) -> String {
    let mut shown = String::new();
    for character in text.chars().take(LONGEST_SHOWN) {
        if matches!(character, '\'' | '"' | '\\') {
            shown.push(character);
        } else {
            shown.extend(character.escape_debug());
        }
    }
    if text.chars().nth(LONGEST_SHOWN).is_some() {
        shown.push('…');
    }
    shown
}
