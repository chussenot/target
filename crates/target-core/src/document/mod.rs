//! A report as a sequence of blocks, between a response document and the formats a person
//! reads. A report builder turns a response into a [`Document`]; this module renders it as
//! Markdown, and `target-cli` renders the same document as aligned text.
//!
//! Text comes in two sorts. [`Span::Text`] is the tool's own wording. [`Span::Catalog`] is
//! anything read from a snapshot (a ref, a title, a type, a finding detail): it is
//! untrusted, and every renderer writes it so that it stays text
//! (`docs/explanation/architecture.md` §8).

mod markdown;

#[cfg(test)]
mod tests;

/// A piece of a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    /// The tool's own wording, written as it is.
    Text(String),
    /// Text read from a snapshot. Untrusted: a renderer never lets it be markup.
    Catalog(String),
}

/// A span of the tool's own wording.
#[must_use]
pub fn text(wording: impl Into<String>) -> Span {
    Span::Text(wording.into())
}

/// A span of text read from a snapshot.
#[must_use]
pub fn catalog(value: impl Into<String>) -> Span {
    Span::Catalog(value.into())
}

/// One line: spans written one after the other.
pub type Line = Vec<Span>;

/// One block of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A heading. Level 1 is the title of the document.
    Heading {
        /// 1, 2 or 3.
        level: u8,
        /// The heading.
        line: Line,
    },
    /// A paragraph.
    Paragraph(Line),
    /// Named values, one per line.
    Facts(Vec<(String, Line)>),
    /// A table.
    Table {
        /// The header of each column, in the tool's own wording.
        headers: Vec<String>,
        /// Whether each column holds numbers, to be aligned to the right.
        numeric: Vec<bool>,
        /// The rows, each with one cell per column.
        rows: Vec<Vec<Line>>,
    },
    /// A list of items.
    List(Vec<Line>),
}

/// A report, ready to be rendered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    /// The blocks, in order.
    pub blocks: Vec<Block>,
}

impl Document {
    /// The document as GitHub-flavoured Markdown.
    ///
    /// Every [`Span::Catalog`] is written as a code span, where Markdown reads no link, no
    /// emphasis, no HTML and no autolink. Control characters become spaces, and inside a
    /// table a pipe is escaped so that it starts no cell.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        markdown::render(self)
    }
}
