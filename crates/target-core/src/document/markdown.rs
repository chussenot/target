//! Markdown rendering of a [`Document`].

use super::{Block, Document, Line, Span};

/// What a catalog string that holds nothing printable is written as.
const EMPTY: &str = "(empty)";

pub(super) fn render(document: &Document) -> String {
    let mut out = String::new();
    for block in &document.blocks {
        match block {
            Block::Heading { level, line } => {
                for _ in 0..(*level).clamp(1, 6) {
                    out.push('#');
                }
                out.push(' ');
                push_line(&mut out, line, false);
                out.push('\n');
            }
            Block::Paragraph(line) => {
                push_line(&mut out, line, false);
                out.push('\n');
            }
            Block::Facts(facts) => {
                for (name, value) in facts {
                    out.push_str("- **");
                    out.push_str(name);
                    out.push_str(":** ");
                    push_line(&mut out, value, false);
                    out.push('\n');
                }
            }
            Block::Table {
                headers,
                numeric,
                rows,
            } => {
                out.push('|');
                for header in headers {
                    out.push(' ');
                    out.push_str(header);
                    out.push_str(" |");
                }
                out.push_str("\n|");
                for column in 0..headers.len() {
                    let right = numeric.get(column).copied().unwrap_or(false);
                    out.push_str(if right { " ---: |" } else { " --- |" });
                }
                out.push('\n');
                for row in rows {
                    out.push('|');
                    for cell in row {
                        out.push(' ');
                        push_line(&mut out, cell, true);
                        out.push_str(" |");
                    }
                    out.push('\n');
                }
            }
            Block::List(items) => {
                for item in items {
                    out.push_str("- ");
                    push_line(&mut out, item, false);
                    out.push('\n');
                }
            }
        }
        out.push('\n');
    }
    // One newline ends the document.
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

fn push_line(out: &mut String, line: &Line, in_table: bool) {
    for span in line {
        match span {
            Span::Text(wording) => out.push_str(wording),
            Span::Catalog(value) => push_code_span(out, value, in_table),
        }
    }
}

/// Writes untrusted text as a code span. The fence is one backtick longer than the longest
/// run of backticks in the text, so the text cannot close it.
fn push_code_span(out: &mut String, value: &str, in_table: bool) {
    let clean: String = value
        .chars()
        .map(|c| {
            if c.is_control() || c == '\u{2028}' || c == '\u{2029}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    if clean.trim().is_empty() {
        out.push_str(EMPTY);
        return;
    }
    let mut longest = 0usize;
    let mut run = 0usize;
    for c in clean.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest + 1);
    // A span that starts or ends with a backtick or a space needs the padding Markdown
    // strips again.
    let pad = clean.starts_with(['`', ' ']) || clean.ends_with(['`', ' ']);

    out.push_str(&fence);
    if pad {
        out.push(' ');
    }
    let mut backslashes = 0usize;
    for c in clean.chars() {
        if in_table && c == '|' {
            // A table reads `\|` as a pipe that starts no cell, and reads backslashes in
            // pairs: the ones before the pipe are doubled so that none takes the escape.
            for _ in 0..backslashes {
                out.push('\\');
            }
            out.push_str("\\|");
        } else {
            out.push(c);
        }
        backslashes = if c == '\\' { backslashes + 1 } else { 0 };
    }
    if pad {
        out.push(' ');
    }
    out.push_str(&fence);
}
