//! Reading a proposal from YAML or JSON. A proposal file is untrusted input: its size and its
//! YAML aliases are bounded, its types are closed, and a refusal names a field and never
//! quotes a value that a name of the contract does not explain.

use std::fmt;

use serde::Deserialize;

use crate::contract::{
    BlastRadiusEvidence, Proposal, RankEvidence, SharingEvidence, Source, TransitEvidence,
};

mod tree;

pub(crate) use tree::shown;
use tree::{Reader, Tree};

/// The largest proposal read, in bytes: the bound of a file of the proposals directory.
pub const MAX_DOCUMENT_BYTES: usize = 262_144;

/// The deepest nesting of a YAML proposal. The contract nests seven levels.
const MAX_YAML_DEPTH: usize = 64;

/// The most YAML events, aliases expanded: more than a document of
/// [`MAX_DOCUMENT_BYTES`] without an alias has.
const MAX_YAML_EVENTS: usize = 300_000;

/// The most YAML anchors, and the most aliases. A person may use one to write a text once.
const MAX_YAML_ALIASES: usize = 100;

/// The most events and bytes kept for the anchors, and replayed for the aliases.
const MAX_YAML_REPLAYED_EVENTS: usize = 10_000;

/// Why a text gives no proposal.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    /// The text is larger than [`MAX_DOCUMENT_BYTES`]: it was not parsed.
    #[error("the document has {bytes} bytes, more than the {MAX_DOCUMENT_BYTES} that are read")]
    TooLarge {
        /// The size of the text.
        bytes: usize,
    },
    /// The text is not one YAML or JSON document within the limits.
    #[error("the document cannot be read: {0}")]
    Unreadable(String),
    /// The document is not a proposal.
    #[error("the document is not a valid proposal: {0}")]
    Invalid(Reason),
}

/// Why a document is not valid: a field, and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    /// The path of the field: `workload.selector`, `validation.probes[0].url`. Empty for the
    /// document itself.
    pub field: String,
    /// What is wrong with it.
    pub problem: Problem,
}

/// What is wrong with a field.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// The contract has no such field.
    #[error(
        "is not a field the contract defines here: expected {}",
        list(expected)
    )]
    UnknownField {
        /// The fields it has there.
        expected: &'static [&'static str],
    },
    /// The contract asks for the field.
    #[error("is missing")]
    MissingField,
    /// The field is written twice.
    #[error("is written more than once")]
    RepeatedField,
    /// The field takes a name of a closed list.
    #[error("is `{found}`, which is not supported: expected {}", list(expected))]
    UnknownValue {
        /// The name found, on one line and cut when long.
        found: String,
        /// The names of the list.
        expected: &'static [&'static str],
    },
    /// The field holds another type of value, or a number out of its range.
    #[error("must be {expected}")]
    Type {
        /// What it must be.
        expected: String,
    },
    /// The field is `null` or empty.
    #[error("has no value: leave an unknown field out")]
    Null,
    /// The field holds a floating-point number, or an integer beyond 2^53 - 1.
    #[error("must be a whole number, of at most 9007199254740991")]
    Number,
    /// The field states a fact about the world, and no entry says where it comes from.
    #[error("has no entry in `resolution`")]
    NoEntry,
    /// Several entries are for the field.
    #[error("has more than one entry in `resolution`")]
    SeveralEntries,
    /// An entry is for something that is not a fact of the document.
    #[error("is `{found}`, which is not a fact this document resolves")]
    NotAFact {
        /// The path found, on one line and cut when long.
        found: String,
    },
    /// The field has a value under `inferred` or `missing`.
    #[error(
        "has a value while its entry in `resolution` is `{}`: a value a person writes is \
         `supplied`",
        source_name(*.0)
    )]
    ValueUnder(Source),
    /// The field has no value under `declared` or `supplied`.
    #[error("has no value while its entry in `resolution` is `{}`", source_name(*.0))]
    NoValueUnder(Source),
    /// The value is not the one its rule gives for its evidence.
    #[error("is `declared` and does not follow from its evidence: {why}")]
    NotFollowing {
        /// Which of the two does not hold.
        why: &'static str,
    },
    /// The field is `inferred` or `missing`: the document is valid and incomplete.
    #[error("is `{}`: a person must supply it", source_name(*.0))]
    Unresolved(Source),
    /// A list that needs one thing at least is empty.
    #[error("holds no {what}")]
    Nothing {
        /// What it holds none of.
        what: &'static str,
    },
    /// The environment is not one the proposal itself allows.
    #[error(
        "is `{environment}`, which is not in `safety.allowedEnvironments`: it holds {}",
        list(allowed)
    )]
    EnvironmentNotAllowed {
        /// The environment, on one line and cut when long.
        environment: String,
        /// The list, each name on one line and cut when long.
        allowed: Vec<String>,
    },
}

/// A source as a document writes it.
const fn source_name(source: Source) -> &'static str {
    match source {
        Source::Declared => "declared",
        Source::Supplied => "supplied",
        Source::Inferred => "inferred",
        Source::Missing => "missing",
    }
}

/// `a`, `b`, `c`, in the order given.
fn list(names: &[impl fmt::Display]) -> String {
    if names.is_empty() {
        return "nothing".to_owned();
    }
    let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    names.join(", ")
}

impl Proposal {
    /// Reads a proposal from YAML: the shape of the document only. Its rules are
    /// [`Proposal::validate`]'s.
    ///
    /// The types are read as the text writes them: an unquoted `30` is a number, and is
    /// refused where the contract asks for text, as it is in JSON.
    ///
    /// # Errors
    ///
    /// Fails when the text is too large, is not one YAML document within the limits, or is
    /// not a proposal.
    pub fn from_yaml(text: &str) -> Result<Self, ReadError> {
        bounded(text)?;
        let tree = serde_saphyr::from_str_with_options::<Tree>(text, yaml_options())
            .map_err(|error| ReadError::Unreadable(yaml_refusal(&error)))?;
        from_tree(&tree)
    }

    /// Reads a proposal from JSON, as [`Proposal::from_yaml`] does from YAML.
    ///
    /// # Errors
    ///
    /// Fails when the text is too large, is not JSON, or is not a proposal.
    pub fn from_json(text: &str) -> Result<Self, ReadError> {
        bounded(text)?;
        let tree = serde_json::from_str::<Tree>(text).map_err(|error| {
            // The parser's own messages are fixed texts: they quote nothing of the document.
            ReadError::Unreadable(format!("not valid JSON: {error}"))
        })?;
        from_tree(&tree)
    }
}

const fn bounded(text: &str) -> Result<(), ReadError> {
    if text.len() > MAX_DOCUMENT_BYTES {
        return Err(ReadError::TooLarge { bytes: text.len() });
    }
    Ok(())
}

fn yaml_options() -> serde_saphyr::Options {
    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_events: MAX_YAML_EVENTS,
            max_nodes: MAX_YAML_EVENTS,
            max_depth: MAX_YAML_DEPTH,
            max_aliases: MAX_YAML_ALIASES,
            max_anchors: MAX_YAML_ALIASES,
            max_recorded_anchor_events: MAX_YAML_REPLAYED_EVENTS,
            max_recorded_anchor_bytes: MAX_DOCUMENT_BYTES,
            max_total_scalar_bytes: MAX_DOCUMENT_BYTES,
        },
        alias_limits: serde_saphyr::alias_limits! {
            max_total_replayed_events: MAX_YAML_REPLAYED_EVENTS,
        },
        duplicate_keys: serde_saphyr::DuplicateKeyPolicy::Error,
        with_snippet: false,
    }
}

/// Why the YAML parser refused the text, and where. Its own message is never used: it may
/// quote the document.
fn yaml_refusal(error: &serde_saphyr::Error) -> String {
    use serde_saphyr::Error;

    let reason = match error.original_error() {
        Error::MultipleDocuments { .. } => "it holds several YAML documents",
        Error::DuplicateMappingKey { .. } => "a key is written twice",
        Error::Budget { .. }
        | Error::AliasReplayLimitExceeded { .. }
        | Error::AliasExpansionLimitExceeded { .. }
        | Error::AliasReplayStackDepthExceeded { .. }
        | Error::AliasReplayCounterOverflow { .. } => {
            "it holds more YAML nodes, nesting, anchors or aliases than are read"
        }
        _ => "not valid YAML",
    };
    error.location().map_or_else(
        || reason.to_owned(),
        |at| format!("{reason}, at line {} column {}", at.line(), at.column()),
    )
}

fn from_tree(tree: &Tree) -> Result<Proposal, ReadError> {
    match Proposal::deserialize(Reader(tree)) {
        Ok(proposal) => match tagged_refusal(tree, |_| true) {
            Some(reason) => Err(ReadError::Invalid(reason)),
            None => Ok(proposal),
        },
        Err(reason) => Err(ReadError::Invalid(
            tagged_refusal(tree, |path| reason.field.starts_with(path)).unwrap_or(reason),
        )),
    }
}

/// The refusal of a tagged enum of the document, among those whose path is `asked`.
///
/// serde reads the fields of a tagged enum from a copy of its own: a refusal inside names no
/// more than the enum, and a mapping written as the list of its values passes. So each variant
/// is read again here, alone and from the tree. A tagged enum added to the contract, or a
/// variant added to one, is added here.
fn tagged_refusal(document: &Tree, asked: impl Fn(&str) -> bool) -> Option<Reason> {
    type Variant = fn(&str, &Tree) -> Option<Reason>;
    let tagged: [(&str, &str, Variant); 2] = [
        ("origin", "evidence", evidence_refusal),
        ("fault", "scope", scope_refusal),
    ];
    tagged.into_iter().find_map(|(section, field, variant)| {
        let path = format!("{section}.{field}");
        if !asked(&path) {
            return None;
        }
        let value = document.get(section)?.get(field)?;
        let refusal = match (value, value.get("kind")) {
            (Tree::List(_), _) => Some(Reason::not_a_mapping()),
            (_, Some(Tree::Text(kind))) => variant(kind, &value.without("kind")),
            _ => None,
        };
        refusal.map(|reason| reason.at(&path))
    })
}

fn refusal_of<'a, T: Deserialize<'a>>(fields: &'a Tree) -> Option<Reason> {
    T::deserialize(Reader(fields)).err()
}

fn unknown_kind(kind: &str, expected: &'static [&'static str]) -> Reason {
    <Reason as serde::de::Error>::unknown_variant(kind, expected).at("kind")
}

fn evidence_refusal(kind: &str, fields: &Tree) -> Option<Reason> {
    match kind {
        "rank" => refusal_of::<RankEvidence>(fields),
        "transit" => refusal_of::<TransitEvidence>(fields),
        "sharing" => refusal_of::<SharingEvidence>(fields),
        "blastRadius" => refusal_of::<BlastRadiusEvidence>(fields),
        _ => Some(unknown_kind(
            kind,
            &["rank", "transit", "sharing", "blastRadius"],
        )),
    }
}

fn scope_refusal(kind: &str, fields: &Tree) -> Option<Reason> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct OnePod {}

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Percent {
        #[serde(rename = "percent")]
        _percent: u8,
    }

    match kind {
        "one-pod" => refusal_of::<OnePod>(fields),
        "percent" => refusal_of::<Percent>(fields),
        _ => Some(unknown_kind(kind, &["one-pod", "percent"])),
    }
}
