//! API definition records: what is kept of `spec.definition`, and the operations read from it
//! (spec `canonical-graph-model`, `docs/explanation/decisions/0013-do-not-store-definitions.md`,
//! `docs/explanation/studies/api-definition-parsing.md`).
//!
//! A definition is untrusted text. It is hashed, measured, read once under fixed limits and
//! dropped: the record holds the SHA-256, the size, the detected format, one parse status, a
//! short reason and the operations. Nothing here validates a document, follows a `$ref` or a
//! URL, or copies definition text into a reason: every reason is a fixed sentence, at most
//! with counts.
//!
//! How a definition is read:
//!
//! 1. Absent, `null`, empty or blank: `missing`.
//! 2. Not text: a `$text`, `$json`, `$yaml`, `$openapi` or `$asyncapi` object is
//!    `unresolved-placeholder`, anything else `invalid`. The hash and the size are those of
//!    its canonical JSON.
//! 3. Text: a byte order mark is dropped, text that is not UTF-8 is `invalid`, a bare URL or
//!    path is `unresolved-placeholder`. The syntax is then told from the content, with
//!    `spec.type` as a hint when the content does not say: protocol buffers, GraphQL, or JSON
//!    and YAML (text that starts with `{` or `[` is tried as JSON first).
//! 4. The size limit of that syntax is checked before any parser runs.
//!
//! What an operation holds, per format:
//!
//! | Format | Operation |
//! |---|---|
//! | OpenAPI 3, Swagger 2 | the method in upper case and the path, for each method key under `paths` and `webhooks` (a webhook's name stands for the path); `additionalOperations` keys as written |
//! | AsyncAPI 2 | the channel and the action as the application performs it: `publish` reads `receive`, `subscribe` reads `send` |
//! | AsyncAPI 3 | the declared action and the address of the referenced channel, or its key |
//! | protobuf | `package.Service` and the method of each RPC |
//! | GraphQL | `Query`, `Mutation` or `Subscription` and each field of that root type, `schema` declarations and `extend type` honored |
//!
//! `partial` means something was skipped; its reason says what, with counts. A definition of
//! which everything was skipped is `partial` with no operation, not `no-operations`.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::canonical_json::{sha256_hex, write_value};
use crate::model::{ApiDefinition, DefinitionFormat, Operation, ParseStatus};

mod graphql;
mod grpc;
mod structured;

/// The largest JSON or YAML definition that is parsed, in bytes: 16 MiB.
pub const MAX_STRUCTURED_BYTES: usize = 16 * 1024 * 1024;
/// The largest protobuf definition that is parsed, in bytes: 6 MiB.
pub const MAX_PROTOBUF_BYTES: usize = 6 * 1024 * 1024;
/// The largest GraphQL definition that is parsed, in bytes: 4 MiB.
pub const MAX_GRAPHQL_BYTES: usize = 4 * 1024 * 1024;
/// The deepest nesting a YAML definition may have.
pub const MAX_YAML_DEPTH: usize = 64;
/// The most aliases, and the most anchors, a YAML definition may hold.
pub const MAX_YAML_ALIASES: usize = 10_000;
/// The most parser events, and the most nodes, a YAML definition may give.
pub const MAX_YAML_EVENTS: usize = 2_000_000;
/// The most documents a YAML stream may hold before the parser stops. A definition is one
/// document: a second one is `invalid` long before this.
pub const MAX_YAML_DOCUMENTS: usize = 16;
/// The most events recorded under YAML anchors.
pub const MAX_YAML_ANCHOR_EVENTS: usize = 200_000;
/// The most bytes recorded under YAML anchors: 8 MiB.
pub const MAX_YAML_ANCHOR_BYTES: usize = 8 * 1024 * 1024;
/// The deepest recursion of the GraphQL parser.
pub const MAX_GRAPHQL_RECURSION: usize = 64;
/// The most tokens the GraphQL parser reads.
pub const MAX_GRAPHQL_TOKENS: usize = 2_000_000;
/// The most operations kept per definition. Beyond it the first ones in canonical order are
/// kept and the status is `partial`.
pub const MAX_OPERATIONS: usize = 10_000;

/// The keys by which the catalog marks a definition it has to fetch.
const PLACEHOLDER_KEYS: [&str; 5] = ["$text", "$json", "$yaml", "$openapi", "$asyncapi"];

const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

/// What reading a definition gave, before the hash and the size are put beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Outcome {
    format: DefinitionFormat,
    status: ParseStatus,
    reason: String,
    operations: Vec<Operation>,
}

impl Outcome {
    /// An outcome without operations.
    fn empty(format: DefinitionFormat, status: ParseStatus, reason: &str) -> Self {
        Self {
            format,
            status,
            reason: reason.to_owned(),
            operations: Vec::new(),
        }
    }
}

/// What was left out of a definition that was otherwise read: what, and how many times.
type Skipped = BTreeMap<&'static str, u64>;

/// Counts one more thing skipped.
fn skip(skipped: &mut Skipped, what: &'static str) {
    *skipped.entry(what).or_default() += 1;
}

/// The outcome of a definition whose format was recognized and that was read to its end:
/// the operations sorted, without duplicates, capped, and the status they give.
fn extracted(
    format: DefinitionFormat,
    mut operations: Vec<Operation>,
    mut skipped: Skipped,
) -> Outcome {
    operations.sort_unstable();
    operations.dedup();
    if operations.len() > MAX_OPERATIONS {
        let beyond = operations.len() - MAX_OPERATIONS;
        operations.truncate(MAX_OPERATIONS);
        skipped.insert(
            "operations beyond the 10,000 kept",
            u64::try_from(beyond).unwrap_or(u64::MAX),
        );
    }
    if skipped.is_empty() {
        let (status, reason) = if operations.is_empty() {
            (ParseStatus::NoOperations, "no operation is declared")
        } else {
            (ParseStatus::Parsed, "")
        };
        return Outcome {
            format,
            status,
            reason: reason.to_owned(),
            operations,
        };
    }
    let listed: Vec<String> = skipped
        .iter()
        .map(|(what, count)| format!("{what} ({count})"))
        .collect();
    Outcome {
        format,
        status: ParseStatus::Partial,
        reason: format!("skipped: {}", listed.join("; ")),
        operations,
    }
}

/// The record of the definition an API entity declares.
///
/// `definition` is `spec.definition` as the catalog returned it, `None` when the entity has
/// none; `declared_type` is `spec.type`. Never fails and never panics on any input: what
/// cannot be read is a status.
#[must_use]
pub fn record(definition: Option<&Value>, declared_type: Option<&str>) -> ApiDefinition {
    match definition {
        None | Some(Value::Null) => record_bytes(b"", declared_type),
        Some(Value::String(text)) => record_bytes(text.as_bytes(), declared_type),
        Some(other) => {
            // Not text: the hash and the size are those of the value's canonical JSON, or of
            // its plain JSON when it holds a number canonical JSON does not write.
            let mut bytes = Vec::new();
            if write_value(other, &mut bytes).is_err() {
                bytes = other.to_string().into_bytes();
            }
            let is_placeholder = other
                .as_object()
                .is_some_and(|object| PLACEHOLDER_KEYS.iter().any(|key| object.contains_key(*key)));
            let outcome = if is_placeholder {
                unresolved_placeholder()
            } else {
                Outcome::empty(
                    DefinitionFormat::Unknown,
                    ParseStatus::Invalid,
                    "the definition is not text",
                )
            };
            build(&bytes, outcome)
        }
    }
}

/// The record of a definition given as bytes, as a file or an HTTP body holds it.
///
/// Never fails and never panics on any input: what cannot be read is a status.
#[must_use]
pub fn record_bytes(definition: &[u8], declared_type: Option<&str>) -> ApiDefinition {
    build(definition, read(definition, declared_type))
}

fn build(bytes: &[u8], outcome: Outcome) -> ApiDefinition {
    ApiDefinition {
        sha256: sha256_hex(bytes),
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        format: outcome.format,
        status: outcome.status,
        reason: outcome.reason,
        operations: outcome.operations,
    }
}

fn unresolved_placeholder() -> Outcome {
    Outcome::empty(
        DefinitionFormat::Unknown,
        ParseStatus::UnresolvedPlaceholder,
        "the definition is a placeholder or a reference the catalog did not resolve; it is not fetched",
    )
}

fn too_large(format: DefinitionFormat, reason: &str) -> Outcome {
    Outcome::empty(format, ParseStatus::LimitExceeded, reason)
}

fn read(bytes: &[u8], declared_type: Option<&str>) -> Outcome {
    let bytes = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(bytes);
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Outcome::empty(
            DefinitionFormat::Unknown,
            ParseStatus::Missing,
            "no definition is declared",
        );
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Outcome::empty(
            DefinitionFormat::Unknown,
            ParseStatus::Invalid,
            "the definition is not valid UTF-8",
        );
    };
    if is_bare_reference(text.trim()) {
        return unresolved_placeholder();
    }
    match sniff(text, declared_type) {
        Syntax::Protobuf if text.len() > MAX_PROTOBUF_BYTES => too_large(
            DefinitionFormat::Grpc,
            "larger than the 6 MiB read of a protobuf definition",
        ),
        Syntax::Protobuf => grpc::read(text),
        Syntax::GraphQl if text.len() > MAX_GRAPHQL_BYTES => too_large(
            DefinitionFormat::Graphql,
            "larger than the 4 MiB read of a GraphQL definition",
        ),
        Syntax::GraphQl => graphql::read(text),
        Syntax::Structured if text.len() > MAX_STRUCTURED_BYTES => too_large(
            DefinitionFormat::Unknown,
            "larger than the 16 MiB read of a JSON or YAML definition",
        ),
        Syntax::Structured => structured::read(text),
    }
}

/// Whether the whole definition is one URL or one path: a reference the catalog was meant
/// to resolve.
fn is_bare_reference(trimmed: &str) -> bool {
    const EXTENSIONS: [&str; 7] = [
        ".yaml",
        ".yml",
        ".json",
        ".proto",
        ".graphql",
        ".graphqls",
        ".gql",
    ];
    if trimmed.chars().any(char::is_whitespace) || trimmed.starts_with(['{', '[', '"', '\'']) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    trimmed.contains("://")
        || ["./", "../", "/"]
            .iter()
            .any(|prefix| trimmed.starts_with(prefix))
        || EXTENSIONS
            .iter()
            .any(|extension| lower.ends_with(extension))
}

/// The three syntaxes a definition is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Syntax {
    /// JSON or YAML: OpenAPI, Swagger, AsyncAPI, or a placeholder.
    Structured,
    /// A `.proto` file.
    Protobuf,
    /// A GraphQL schema.
    GraphQl,
}

/// Tells the syntax from the content, and from `spec.type` when the content does not say.
fn sniff(text: &str, declared_type: Option<&str>) -> Syntax {
    const PROTOBUF_WORDS: [&str; 5] = ["package", "import", "option", "message", "service"];
    const GRAPHQL_WORDS: [&str; 9] = [
        "type",
        "schema",
        "extend",
        "interface",
        "union",
        "scalar",
        "enum",
        "input",
        "directive",
    ];
    let hinted = || match declared_type.map(str::to_ascii_lowercase).as_deref() {
        Some("grpc") => Syntax::Protobuf,
        Some("graphql") => Syntax::GraphQl,
        _ => Syntax::Structured,
    };
    let Some(statement) = first_statement(text) else {
        return hinted();
    };
    if statement.starts_with(['{', '[', '$', '%']) || statement.starts_with("---") {
        return Syntax::Structured;
    }
    if statement.starts_with("/*") {
        return Syntax::Protobuf;
    }
    if statement.starts_with("\"\"\"") {
        return Syntax::GraphQl;
    }
    let word_end = statement
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(statement.len());
    let (word, rest) = statement.split_at(word_end);
    let rest = rest.trim_start();
    if rest.starts_with(':') {
        // `key: value`: a YAML mapping, whatever the key.
        return Syntax::Structured;
    }
    if matches!(word, "syntax" | "edition") && rest.starts_with('=') {
        return Syntax::Protobuf;
    }
    let declared = hinted();
    if word == "enum" && declared == Syntax::Protobuf {
        return Syntax::Protobuf;
    }
    if GRAPHQL_WORDS.contains(&word) {
        return Syntax::GraphQl;
    }
    if PROTOBUF_WORDS.contains(&word) && !rest.is_empty() {
        return Syntax::Protobuf;
    }
    declared
}

/// The first line that is neither blank nor a `//` or `#` comment, trimmed.
fn first_statement(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|line| !(line.is_empty() || line.starts_with("//") || line.starts_with('#')))
}

#[cfg(test)]
mod tests;
