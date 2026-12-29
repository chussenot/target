//! The table format: a [`Document`] as aligned text for a terminal. The Markdown format of
//! the same document is `Document::to_markdown`, in `target-core`.
//!
//! Catalog text is untrusted here too: control characters, escape sequences among them,
//! become spaces before anything is printed.

use target_core::document::{Block, Document, Line, Span};

/// The width paragraphs are wrapped at.
const WIDTH: usize = 100;

/// The document as text: underlined headings, wrapped paragraphs, aligned tables.
#[must_use]
pub fn to_text(document: &Document) -> String {
    let mut out = String::new();
    for block in &document.blocks {
        match block {
            Block::Heading { level, line } => {
                let heading = flat(line);
                out.push_str(&heading);
                out.push('\n');
                let underline = match level {
                    1 => Some('='),
                    2 => Some('-'),
                    _ => None,
                };
                if let Some(underline) = underline {
                    for _ in 0..heading.chars().count() {
                        out.push(underline);
                    }
                    out.push('\n');
                }
            }
            Block::Paragraph(line) => wrap(&mut out, &flat(line)),
            Block::Facts(facts) => {
                let width = facts
                    .iter()
                    .map(|(name, _)| name.chars().count())
                    .max()
                    .unwrap_or(0);
                for (name, value) in facts {
                    out.push_str(name);
                    out.push(':');
                    pad(&mut out, width - name.chars().count() + 1);
                    out.push_str(&flat(value));
                    out.push('\n');
                }
            }
            Block::Table {
                headers,
                numeric,
                rows,
            } => table(&mut out, headers, numeric, rows),
            Block::List(items) => {
                for item in items {
                    out.push_str("  - ");
                    out.push_str(&flat(item));
                    out.push('\n');
                }
            }
        }
        out.push('\n');
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

/// A line as plain text, catalog text made safe for a terminal.
fn flat(line: &Line) -> String {
    let mut flat = String::new();
    for span in line {
        match span {
            Span::Text(wording) => flat.push_str(wording),
            Span::Catalog(value) => {
                flat.extend(value.chars().map(|c| if c.is_control() { ' ' } else { c }));
            }
        }
    }
    flat
}

fn pad(out: &mut String, width: usize) {
    for _ in 0..width {
        out.push(' ');
    }
}

fn wrap(out: &mut String, paragraph: &str) {
    let mut column = 0;
    for word in paragraph.split_whitespace() {
        let length = word.chars().count();
        if column > 0 && column + 1 + length > WIDTH {
            out.push('\n');
            column = 0;
        }
        if column > 0 {
            out.push(' ');
            column += 1;
        }
        out.push_str(word);
        column += length;
    }
    out.push('\n');
}

fn table(out: &mut String, headers: &[String], numeric: &[bool], rows: &[Vec<Line>]) {
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.iter().map(flat).collect())
        .collect();
    let mut widths: Vec<usize> = headers
        .iter()
        .map(|header| header.chars().count())
        .collect();
    for row in &cells {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let mut write_row = |row: &[String]| {
        let mut line = String::new();
        for (column, cell) in row.iter().enumerate() {
            let width = widths.get(column).copied().unwrap_or(0);
            let space = width.saturating_sub(cell.chars().count());
            if column > 0 {
                line.push_str("  ");
            }
            if numeric.get(column).copied().unwrap_or(false) {
                pad(&mut line, space);
                line.push_str(cell);
            } else {
                line.push_str(cell);
                pad(&mut line, space);
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    };
    write_row(headers);
    let rule: Vec<String> = widths.iter().map(|width| "-".repeat(*width)).collect();
    write_row(&rule);
    for row in &cells {
        write_row(row);
    }
    if cells.is_empty() {
        out.push_str("(none)\n");
    }
}

#[cfg(test)]
mod tests {
    use target_core::document::{catalog, text};

    use super::*;

    #[test]
    fn the_blocks_render_as_text() {
        let document = Document {
            blocks: vec![
                Block::Heading {
                    level: 1,
                    line: vec![text("Title")],
                },
                Block::Facts(vec![
                    ("Snapshot".to_owned(), vec![catalog("abc")]),
                    ("Tool version".to_owned(), vec![text("0.1.0")]),
                ]),
                Block::Table {
                    headers: vec!["Kind".to_owned(), "Entities".to_owned()],
                    numeric: vec![false, true],
                    rows: vec![
                        vec![vec![catalog("component")], vec![text("12")]],
                        vec![vec![catalog("api")], vec![text("3")]],
                    ],
                },
                Block::Heading {
                    level: 3,
                    line: vec![text("Items (1)")],
                },
                Block::List(vec![vec![catalog("x"), text(": one")]]),
            ],
        };
        assert_eq!(
            to_text(&document),
            "Title\n=====\n\n\
             Snapshot:     abc\nTool version: 0.1.0\n\n\
             Kind       Entities\n---------  --------\ncomponent        12\napi               3\n\n\
             Items (1)\n\n  - x: one\n"
        );
    }

    #[test]
    fn catalog_text_cannot_drive_the_terminal() {
        let document = Document {
            blocks: vec![Block::List(vec![vec![catalog("a\u{1b}[31mred\nline\r")]])],
        };
        assert_eq!(to_text(&document), "  - a [31mred line \n");
    }

    #[test]
    fn a_paragraph_is_wrapped() {
        let words = vec!["word"; 30].join(" ");
        let document = Document {
            blocks: vec![Block::Paragraph(vec![text(words)])],
        };
        let rendered = to_text(&document);
        assert_eq!(rendered.lines().count(), 2);
        assert!(rendered.lines().all(|line| line.chars().count() <= WIDTH));
    }
}
