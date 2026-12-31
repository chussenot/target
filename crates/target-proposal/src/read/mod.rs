//! Reading a proposal from YAML or JSON. A proposal file is untrusted input: its size and its
//! YAML aliases are bounded, its types are closed, and a refusal names a field and never
//! quotes a value that a name of the contract does not explain.

use std::cell::RefCell;
use std::fmt;

use serde::Deserialize;
use serde::de::value::StrDeserializer;
use serde::de::{DeserializeOwned, IntoDeserializer};
use serde_json::Value;

use crate::contract::{FaultKind, FaultScope, LabelEvidence, Proposal, Source};
use crate::result::RunTime;
use crate::validation;

mod reasons;
mod tree;

pub use reasons::MAX_REASONS;
pub(crate) use reasons::Reasons;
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
    /// The document is not a proposal: the defects of its shape in the order of the text, then
    /// the rules it breaks among those whose values could be read. Never empty, and at most
    /// [`MAX_REASONS`], with one last entry when there are more.
    #[error("the document is not a valid proposal: {}", joined(.0))]
    Invalid(Vec<Reason>),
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
    /// The id is not the one of the question the proposal asks.
    #[error(
        "must be `{expected}`, the id that follows from its origin, its hypothesis and its fault"
    )]
    WrongId {
        /// The id that follows.
        expected: String,
    },
    /// A number the type takes and a rule does not.
    #[error("must be from {least} to {most}: {why}")]
    OutOfBounds {
        /// The smallest number.
        least: u16,
        /// The largest number.
        most: u16,
        /// What the number is, and what the bound is for.
        why: &'static str,
    },
    /// Two probes have one name.
    #[error("is already the name of another probe")]
    RepeatedName,
    /// The text of a URL does not start with a scheme.
    #[error("must start with `http://` or `https://`")]
    NoScheme,
    /// The scheme of a URL is not one a probe can use.
    #[error("has the scheme `{found}`, which is not supported: expected `http`, `https`")]
    Scheme {
        /// The scheme found.
        found: String,
    },
    /// A URL holds a user name or a password. It is never quoted.
    #[error("holds user information before its host: a proposal holds no credential")]
    UserInformation,
    /// A URL holds a query. It is never quoted.
    #[error("holds a query: a token can sit in one, and a proposal holds no credential")]
    Query,
    /// A URL holds a fragment. It is never quoted.
    #[error("holds a fragment: no request sends one")]
    Fragment,
    /// A URL names no host.
    #[error("names no host")]
    NoHost,
    /// A URL holds the opening of a template, which Litmus would expand.
    #[error("contains `{{{{`: a URL is never a template")]
    Template,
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
    /// The reading of a result is not the one of what the same file holds.
    #[error("cannot follow from the verdict and the probes that the file holds")]
    ReadingNotFollowing,
    /// The explanation of a result does not begin with its reading.
    #[error("is not the sentence that says the reading of the file")]
    NotTheOutcome,
    /// A line of the explanation of a result is of somebody else.
    #[error("is not a sentence TARGET writes in a result of this reading")]
    NotALine,
    /// There are more probes than a proposal may have.
    #[error("holds more than the {most} probes a proposal may have")]
    TooManyProbes {
        /// How many it may have.
        most: usize,
    },
    /// The document has more defects than are listed: the last entry of a full list.
    #[error(
        "has more defects than the {MAX_REASONS} reasons listed here: correct these, then \
         validate it again"
    )]
    More,
    /// The environment is not one the proposal itself allows.
    #[error(
        "is `{environment}`, which is not in `safety.allowedEnvironments`: it holds {}{}",
        list(allowed),
        beyond(*more)
    )]
    EnvironmentNotAllowed {
        /// The environment, on one line and cut when long.
        environment: String,
        /// The first names of the list, at most 10, each on one line and cut when long.
        allowed: Vec<String>,
        /// How many more the list holds.
        more: usize,
    },
}

/// The reasons on one line.
pub(crate) fn joined(reasons: &[Reason]) -> String {
    let reasons: Vec<String> = reasons.iter().map(Reason::to_string).collect();
    reasons.join("; ")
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

/// What a cut list ends with.
fn beyond(more: usize) -> String {
    if more == 0 {
        String::new()
    } else {
        format!(" and {more} more")
    }
}

impl Proposal {
    /// Reads a proposal from YAML: the shape of the document. The rules of a document that has
    /// the shape of a proposal are [`Proposal::validate`]'s.
    ///
    /// The types are read as the text writes them: an unquoted `30` is a number, and is
    /// refused where the contract asks for text, as it is in JSON.
    ///
    /// # Errors
    ///
    /// Fails when the text is too large, is not one YAML document within the limits, or is
    /// not a proposal.
    pub fn from_yaml(text: &str) -> Result<Self, ReadError> {
        let tree = from_bounded_yaml::<Tree>(text)?;
        from_tree(&tree)
    }

    /// Reads a proposal from JSON, as [`Proposal::from_yaml`] does from YAML.
    ///
    /// # Errors
    ///
    /// Fails when the text is too large, is not JSON, or is not a proposal.
    pub fn from_json(text: &str) -> Result<Self, ReadError> {
        let tree = from_bounded_json::<Tree>(text)?;
        from_tree(&tree)
    }
}

/// A YAML document somebody else defines, read within the limits of a proposal: the exported
/// status of a Kubernetes resource. Nothing is judged but the limits and the form.
///
/// # Errors
///
/// Fails when the text is too large or is not one YAML document within the limits. The error
/// quotes nothing of it.
pub fn untrusted_yaml(text: &str) -> Result<Value, ReadError> {
    from_bounded_yaml(text)
}

/// A JSON document somebody else defines, as [`untrusted_yaml`] reads a YAML one.
///
/// # Errors
///
/// Fails when the text is too large or is not JSON.
pub fn untrusted_json(text: &str) -> Result<Value, ReadError> {
    from_bounded_json(text)
}

/// A type of the contract from YAML: what was read, and the defects of the shape. The value
/// means something only when there is no defect.
pub(crate) fn shape<T: DeserializeOwned>(
    text: &str,
) -> Result<(Result<T, Reason>, Reasons), ReadError> {
    Ok(shape_of(
        &from_bounded_yaml::<Tree>(text)?,
        Reasons::default(),
    ))
}

fn shape_of<T: DeserializeOwned>(tree: &Tree, found: Reasons) -> (Result<T, Reason>, Reasons) {
    let refused = RefCell::new(found);
    let value = T::deserialize(Reader::new(tree, &refused));
    (value, refused.into_inner())
}

fn from_bounded_yaml<T: DeserializeOwned>(text: &str) -> Result<T, ReadError> {
    bounded(text)?;
    serde_saphyr::from_str_with_options(text, yaml_options())
        .map_err(|error| ReadError::Unreadable(yaml_refusal(&error)))
}

fn from_bounded_json<T: DeserializeOwned>(text: &str) -> Result<T, ReadError> {
    bounded(text)?;
    serde_json::from_str(text).map_err(|error| {
        // The parser's own messages are fixed texts: they quote nothing of the document.
        ReadError::Unreadable(format!("not valid JSON: {error}"))
    })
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

/// Reads the document whatever is wrong with it, to give more than the first reason: a value
/// that cannot be read is replaced, and what replaces it is never judged. The reading stops when
/// the list is full, and no rule is judged then.
fn from_tree(tree: &Tree) -> Result<Proposal, ReadError> {
    let found = Reasons::beside_the_fault(is_another_fault(tree));
    let (proposal, mut reasons) = shape_of::<Proposal>(tree, found);
    match proposal {
        Ok(proposal) if reasons.is_empty() => Ok(proposal),
        Ok(proposal) => {
            let fillers = validation::Fillers::of(&reasons);
            if !reasons.is_full() {
                validation::judge_beside(&proposal, &fillers, &mut reasons);
            }
            Err(ReadError::Invalid(reasons.given()))
        }
        // The reading stopped: the reader gives every type a value until then. A full list takes
        // nothing more.
        Err(reason) => {
            reasons.push(reason);
            Err(ReadError::Invalid(reasons.given()))
        }
    }
}

/// Whether the document names a fault, and not the one of the contract, once.
fn is_another_fault(tree: &Tree) -> bool {
    let Some(Tree::Map(members)) = tree.get("fault") else {
        return false;
    };
    let mut kinds = members.iter().filter(|(key, _)| key == "kind");
    match (kinds.next(), kinds.next()) {
        (None, _) => false,
        (Some((_, Tree::Text(kind))), None) => {
            let kind: StrDeserializer<'_, Reason> = kind.as_str().into_deserializer();
            FaultKind::deserialize(kind).is_err()
        }
        _ => true,
    }
}

/// A tagged enum of the contract, by its path, as a value its type reads.
///
/// serde reads the fields of a tagged enum from a copy of its own, where a refusal has no path
/// and a mapping written as a list passes. So the variant is read here, as a type of its own. A
/// tagged enum added to the contract, or a variant added to one, is added here.
fn tagged(reader: Reader<'_, '_>) -> Result<Value, Reason> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct OnePod {}

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Percent {
        percent: u8,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct At {
        at: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct NotKnown {}

    let value = match reader.path() {
        "origin.evidence" => {
            let (kind, fields) = reader.variant(&["rank", "transit", "sharing", "blastRadius"]);
            serde_json::to_value(match kind {
                "transit" => LabelEvidence::Transit(Deserialize::deserialize(fields)?),
                "sharing" => LabelEvidence::Sharing(Deserialize::deserialize(fields)?),
                "blastRadius" => LabelEvidence::BlastRadius(Deserialize::deserialize(fields)?),
                _ => LabelEvidence::Rank(Deserialize::deserialize(fields)?),
            })
        }
        "fault.scope" => {
            let (kind, fields) = reader.variant(&["one-pod", "percent"]);
            serde_json::to_value(if kind == "percent" {
                let Percent { percent } = Percent::deserialize(fields)?;
                FaultScope::Percent { percent }
            } else {
                let OnePod {} = OnePod::deserialize(fields)?;
                FaultScope::OnePod {}
            })
        }
        // Of a result.
        "time" => {
            let (kind, fields) = reader.variant(&["chaosEngine", "notKnown"]);
            serde_json::to_value(if kind == "notKnown" {
                let NotKnown {} = NotKnown::deserialize(fields)?;
                RunTime::NotKnown {}
            } else {
                let At { at } = At::deserialize(fields)?;
                RunTime::ChaosEngine { at }
            })
        }
        _ => return Err(<Reason as serde::de::Error>::custom("")),
    };
    value.map_err(<Reason as serde::de::Error>::custom)
}
