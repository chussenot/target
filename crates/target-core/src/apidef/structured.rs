//! JSON and YAML definitions: OpenAPI 3, Swagger 2, AsyncAPI 2 and 3, and placeholders.
//!
//! The document is read into lax types that keep only the version keys, `paths`, `webhooks`,
//! `channels` and `operations`, and never fail on an unexpected shape: no generic tree is
//! built, so a large definition costs little more than its keys. YAML is read by
//! serde-saphyr under the budgets of the study, with duplicate keys an error, merge keys
//! applied and snippets off, so that no error carries definition text.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserialize, Deserializer, Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor};

use super::{
    MAX_STRUCTURED_BYTES, MAX_YAML_ALIASES, MAX_YAML_ANCHOR_BYTES, MAX_YAML_ANCHOR_EVENTS,
    MAX_YAML_DEPTH, MAX_YAML_DOCUMENTS, MAX_YAML_EVENTS, Outcome, PLACEHOLDER_KEYS, Skipped,
    extracted, skip, unresolved_placeholder,
};
use crate::model::{DefinitionFormat, Operation, ParseStatus};

/// The method keys of a path item, OpenAPI 3.2 `query` included.
const METHODS: [&str; 9] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace", "query",
];

/// The keys of a path item, a channel or an operation that are remembered.
const REMEMBERED_KEYS: [&str; 6] = ["$ref", "$text", "$json", "$yaml", "publish", "subscribe"];

/// What the YAML parser says when collections nest deeper than its scanner follows, which
/// it meets before the depth budget on input nested hundreds of levels deep. A test holds
/// the parser to it.
const PARSER_NESTING_LIMIT_MESSAGE: &str = "recursion limit exceeded";

/// Reads a JSON or YAML definition. Text that starts as JSON is tried as JSON first; what
/// JSON refuses is given to YAML, whose verdict stands.
pub(super) fn read(text: &str) -> Outcome {
    if text.trim_start().starts_with(['{', '['])
        && let Ok(document) = serde_json::from_str::<Document>(text)
    {
        return walk(document);
    }
    match serde_saphyr::from_str_with_options::<Document>(text, yaml_options()) {
        Ok(document) => walk(document),
        Err(error) => refused(&error),
    }
}

fn yaml_options() -> serde_saphyr::Options {
    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_events: MAX_YAML_EVENTS,
            max_nodes: MAX_YAML_EVENTS,
            max_depth: MAX_YAML_DEPTH,
            max_aliases: MAX_YAML_ALIASES,
            max_anchors: MAX_YAML_ALIASES,
            max_recorded_anchor_events: MAX_YAML_ANCHOR_EVENTS,
            max_recorded_anchor_bytes: MAX_YAML_ANCHOR_BYTES,
            max_documents: MAX_YAML_DOCUMENTS,
            max_total_scalar_bytes: MAX_STRUCTURED_BYTES,
        },
        duplicate_keys: serde_saphyr::DuplicateKeyPolicy::Error,
        with_snippet: false,
    }
}

/// The outcome of a definition the YAML parser refused. The parser's own message is never
/// used: it may quote the definition.
fn refused(error: &serde_saphyr::Error) -> Outcome {
    use serde_saphyr::Error;
    use serde_saphyr::budget::BudgetBreach;

    let (status, reason) = match error.original_error() {
        Error::Budget { breach, .. } => (
            ParseStatus::LimitExceeded,
            match breach {
                BudgetBreach::Depth { .. } => "YAML nested deeper than 64 levels",
                BudgetBreach::Aliases { .. }
                | BudgetBreach::Anchors { .. }
                | BudgetBreach::AliasAnchorRatio { .. }
                | BudgetBreach::RecordedAnchorEvents { .. }
                | BudgetBreach::RecordedAnchorBytes { .. } => {
                    "more YAML anchors or aliases, or more content under them, than allowed"
                }
                BudgetBreach::Events { .. } | BudgetBreach::Nodes { .. } => {
                    "more YAML nodes than allowed, aliases expanded"
                }
                BudgetBreach::ScalarBytes { .. } => "more YAML scalar text than allowed",
                _ => "a YAML parsing limit was exceeded",
            },
        ),
        Error::AliasReplayLimitExceeded { .. }
        | Error::AliasExpansionLimitExceeded { .. }
        | Error::AliasReplayStackDepthExceeded { .. }
        | Error::AliasReplayCounterOverflow { .. } => (
            ParseStatus::LimitExceeded,
            "more YAML nodes than allowed, aliases expanded",
        ),
        Error::ExternalMessage { msg, .. } if msg == PARSER_NESTING_LIMIT_MESSAGE => (
            ParseStatus::LimitExceeded,
            "YAML nested deeper than 64 levels",
        ),
        Error::DuplicateMappingKey { .. } => (ParseStatus::Invalid, "a key is declared twice"),
        Error::MultipleDocuments { .. } => (
            ParseStatus::Invalid,
            "several YAML documents in one definition",
        ),
        _ => (ParseStatus::Invalid, "not valid JSON or YAML"),
    };
    Outcome::empty(DefinitionFormat::Unknown, status, reason)
}

// ---------------------------------------------------------------------------------------
// The lax types
// ---------------------------------------------------------------------------------------

/// A type read from a mapping. Anything that is not a mapping gives its default.
trait FromMap<'de>: Default {
    fn from_map<A: MapAccess<'de>>(map: A) -> Result<Self, A::Error>;
}

/// Reads a `T` from a mapping and `T::default()` from any other value, never an error of
/// shape.
struct Lax<T>(PhantomData<T>);

fn lax<'de, T: FromMap<'de>, D: Deserializer<'de>>(deserializer: D) -> Result<T, D::Error> {
    deserializer.deserialize_any(Lax(PhantomData))
}

impl<'de, T: FromMap<'de>> Visitor<'de> for Lax<T> {
    type Value = T;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any value")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
        T::from_map(map)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<T, A::Error> {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(T::default())
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<T, D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, deserializer: D) -> Result<T, D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_bool<E>(self, _: bool) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_i64<E>(self, _: i64) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_i128<E>(self, _: i128) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_u64<E>(self, _: u64) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_u128<E>(self, _: u128) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_f64<E>(self, _: f64) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_str<E>(self, _: &str) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_bytes<E>(self, _: &[u8]) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_none<E>(self) -> Result<T, E> {
        Ok(T::default())
    }

    fn visit_unit<E>(self) -> Result<T, E> {
        Ok(T::default())
    }
}

/// A scalar as text: a string as it is, a number or a boolean as it prints. `None` for
/// anything else.
#[derive(Default)]
struct Text(Option<String>);

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(TextVisitor)
    }
}

struct TextVisitor;

impl<'de> Visitor<'de> for TextVisitor {
    type Value = Text;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any value")
    }

    fn visit_str<E>(self, value: &str) -> Result<Text, E> {
        Ok(Text(Some(value.to_owned())))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Text, E> {
        Ok(Text(Some(value.to_string())))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Text, E> {
        Ok(Text(Some(value.to_string())))
    }

    fn visit_i128<E>(self, value: i128) -> Result<Text, E> {
        Ok(Text(Some(value.to_string())))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Text, E> {
        Ok(Text(Some(value.to_string())))
    }

    fn visit_u128<E>(self, value: u128) -> Result<Text, E> {
        Ok(Text(Some(value.to_string())))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Text, E> {
        Ok(Text(Some(value.to_string())))
    }

    fn visit_bytes<E>(self, _: &[u8]) -> Result<Text, E> {
        Ok(Text(None))
    }

    fn visit_none<E>(self) -> Result<Text, E> {
        Ok(Text(None))
    }

    fn visit_unit<E>(self) -> Result<Text, E> {
        Ok(Text(None))
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Text, D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, deserializer: D) -> Result<Text, D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Text, A::Error> {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Text(None))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Text, A::Error> {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Text(None))
    }
}

/// The entries of `paths`, `webhooks`, `channels` or `operations`, by key.
struct Section<T> {
    entries: BTreeMap<String, T>,
    /// Entries whose key is not a scalar.
    unnamed: u64,
}

impl<T> Default for Section<T> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            unnamed: 0,
        }
    }
}

impl<'de, T: Deserialize<'de>> FromMap<'de> for Section<T> {
    fn from_map<A: MapAccess<'de>>(mut map: A) -> Result<Self, A::Error> {
        let mut section = Self::default();
        while let Some(Text(key)) = map.next_key()? {
            let value = map.next_value::<T>()?;
            match key {
                None => section.unnamed += 1,
                Some(key) => {
                    if section.entries.insert(key, value).is_some() {
                        return Err(A::Error::custom("a key is declared twice"));
                    }
                }
            }
        }
        Ok(section)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Section<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        lax(deserializer)
    }
}

/// A path item, a channel or an AsyncAPI 3 operation: the few fields that name an
/// operation, and nothing of the rest.
#[derive(Default)]
struct Item {
    /// The keys of [`METHODS`] and [`REMEMBERED_KEYS`] the item holds.
    keys: BTreeSet<String>,
    /// `action`, of an AsyncAPI 3 operation.
    action: Option<String>,
    /// `address`, of an AsyncAPI 3 channel.
    address: Option<String>,
    /// `channel.$ref`, of an AsyncAPI 3 operation.
    channel: Option<String>,
    /// The keys of `additionalOperations`, of an OpenAPI 3.2 path item.
    additional: Vec<String>,
}

impl Item {
    fn has(&self, key: &str) -> bool {
        self.keys.contains(key)
    }
}

impl<'de> FromMap<'de> for Item {
    fn from_map<A: MapAccess<'de>>(mut map: A) -> Result<Self, A::Error> {
        let mut item = Self::default();
        while let Some(Text(key)) = map.next_key()? {
            match key.as_deref() {
                Some("action") => item.action = map.next_value::<Text>()?.0,
                Some("address") => item.address = map.next_value::<Text>()?.0,
                Some("channel") => item.channel = map.next_value::<Reference>()?.0,
                Some("additionalOperations") => {
                    item.additional = map
                        .next_value::<Section<IgnoredAny>>()?
                        .entries
                        .into_keys()
                        .collect();
                }
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            if let Some(key) = key
                && (METHODS.contains(&key.as_str()) || REMEMBERED_KEYS.contains(&key.as_str()))
            {
                item.keys.insert(key);
            }
        }
        Ok(item)
    }
}

impl<'de> Deserialize<'de> for Item {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        lax(deserializer)
    }
}

/// The `$ref` of a reference object.
#[derive(Default)]
struct Reference(Option<String>);

impl<'de> FromMap<'de> for Reference {
    fn from_map<A: MapAccess<'de>>(mut map: A) -> Result<Self, A::Error> {
        let mut reference = None;
        while let Some(Text(key)) = map.next_key()? {
            if key.as_deref() == Some("$ref") {
                reference = map.next_value::<Text>()?.0;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(Self(reference))
    }
}

impl<'de> Deserialize<'de> for Reference {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        lax(deserializer)
    }
}

/// The keys of the root that are read.
const ROOT_KEYS: [&str; 7] = [
    "openapi",
    "swagger",
    "asyncapi",
    "paths",
    "webhooks",
    "channels",
    "operations",
];

/// The root of a definition: the keys that tell its format and hold its operations.
#[derive(Default)]
struct Document {
    is_mapping: bool,
    placeholder: bool,
    openapi: Option<String>,
    swagger: Option<String>,
    asyncapi: Option<String>,
    paths: Section<Item>,
    webhooks: Section<Item>,
    channels: Section<Item>,
    operations: Section<Item>,
}

impl<'de> FromMap<'de> for Document {
    fn from_map<A: MapAccess<'de>>(mut map: A) -> Result<Self, A::Error> {
        let mut document = Self {
            is_mapping: true,
            ..Self::default()
        };
        let mut seen = BTreeSet::new();
        while let Some(Text(key)) = map.next_key()? {
            let key = key.unwrap_or_default();
            if ROOT_KEYS.contains(&key.as_str()) && !seen.insert(key.clone()) {
                return Err(A::Error::custom("a key is declared twice"));
            }
            match key.as_str() {
                "openapi" => document.openapi = map.next_value::<Text>()?.0,
                "swagger" => document.swagger = map.next_value::<Text>()?.0,
                "asyncapi" => document.asyncapi = map.next_value::<Text>()?.0,
                "paths" => document.paths = map.next_value()?,
                "webhooks" => document.webhooks = map.next_value()?,
                "channels" => document.channels = map.next_value()?,
                "operations" => document.operations = map.next_value()?,
                key => {
                    document.placeholder |= PLACEHOLDER_KEYS.contains(&key);
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(document)
    }
}

impl<'de> Deserialize<'de> for Document {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        lax(deserializer)
    }
}

// ---------------------------------------------------------------------------------------
// From the document to the operations
// ---------------------------------------------------------------------------------------

fn walk(document: Document) -> Outcome {
    if document.placeholder {
        return unresolved_placeholder();
    }
    if document.openapi.is_some() || document.swagger.is_some() {
        return open_api(document);
    }
    if let Some(version) = document.asyncapi.clone() {
        return match version.split('.').next() {
            Some("2") => async_api_2(document),
            Some("3") => async_api_3(document),
            _ => Outcome::empty(
                DefinitionFormat::Asyncapi,
                ParseStatus::UnsupportedFormat,
                "an AsyncAPI version other than 2 and 3",
            ),
        };
    }
    let reason = if document.is_mapping {
        "neither an OpenAPI, Swagger nor AsyncAPI document"
    } else {
        "not a format TARGET reads"
    };
    Outcome::empty(
        DefinitionFormat::Unknown,
        ParseStatus::UnsupportedFormat,
        reason,
    )
}

fn open_api(document: Document) -> Outcome {
    let mut operations = Vec::new();
    let mut skipped = Skipped::new();
    for section in [document.paths, document.webhooks] {
        for _ in 0..section.unnamed {
            skip(&mut skipped, "a path whose key is not text");
        }
        for (path, item) in section.entries {
            if path.starts_with("x-") {
                continue;
            }
            if path.starts_with('$') {
                skip(&mut skipped, "paths behind a reference or a placeholder");
                continue;
            }
            if item.has("$ref") {
                skip(&mut skipped, "a path item behind `$ref`");
            }
            if ["$text", "$json", "$yaml"].iter().any(|key| item.has(key)) {
                skip(&mut skipped, "a path item behind a placeholder");
            }
            for method in METHODS {
                if item.has(method) {
                    operations.push(Operation::OpenApi {
                        method: method.to_ascii_uppercase(),
                        path: path.clone(),
                    });
                }
            }
            for method in item.additional {
                operations.push(Operation::OpenApi {
                    method,
                    path: path.clone(),
                });
            }
        }
    }
    extracted(DefinitionFormat::Openapi, operations, skipped)
}

/// AsyncAPI 2 words its operations from the client's side: `publish` is what the
/// application receives, `subscribe` what it sends.
fn async_api_2(document: Document) -> Outcome {
    let mut operations = Vec::new();
    let mut skipped = Skipped::new();
    for _ in 0..document.channels.unnamed {
        skip(&mut skipped, "a channel whose key is not text");
    }
    for (channel, item) in document.channels.entries {
        if channel.starts_with('$') {
            skip(&mut skipped, "channels behind a reference or a placeholder");
            continue;
        }
        if item.has("$ref") {
            skip(&mut skipped, "a channel behind `$ref`");
        }
        for (keyword, action) in [("publish", "receive"), ("subscribe", "send")] {
            if item.has(keyword) {
                operations.push(Operation::AsyncApi {
                    action: action.to_owned(),
                    channel: channel.clone(),
                });
            }
        }
    }
    extracted(DefinitionFormat::Asyncapi, operations, skipped)
}

fn async_api_3(document: Document) -> Outcome {
    let mut operations = Vec::new();
    let mut skipped = Skipped::new();
    for _ in 0..document.operations.unnamed {
        skip(&mut skipped, "an operation whose key is not text");
    }
    let channels = document.channels.entries;
    for (name, operation) in document.operations.entries {
        if name.starts_with('$') || operation.has("$ref") {
            skip(&mut skipped, "an operation behind `$ref`");
            continue;
        }
        let action = operation
            .action
            .filter(|action| action == "send" || action == "receive");
        let Some(action) = action else {
            skip(
                &mut skipped,
                "an operation without a `send` or `receive` action",
            );
            continue;
        };
        // Only a reference to a channel of this document is read; nothing is fetched.
        let key = operation
            .channel
            .as_deref()
            .and_then(|reference| reference.strip_prefix("#/channels/"))
            .map(|key| key.replace("~1", "/").replace("~0", "~"));
        let Some((key, channel)) = key.and_then(|key| {
            let channel = channels.get(&key)?;
            Some((key, channel))
        }) else {
            skip(
                &mut skipped,
                "an operation whose channel is not a channel of the document",
            );
            continue;
        };
        if channel.has("$ref") {
            skip(&mut skipped, "an operation whose channel is behind `$ref`");
            continue;
        }
        operations.push(Operation::AsyncApi {
            action,
            channel: channel.address.clone().unwrap_or(key),
        });
    }
    extracted(DefinitionFormat::Asyncapi, operations, skipped)
}
