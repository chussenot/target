//! The canonical model: the records of `docs/explanation/architecture.md` §4, and the snapshot that holds
//! them.
//!
//! A snapshot has three parts (`docs/explanation/decisions/0005-snapshot-files.md`). `content` is the model and
//! the only part the id covers; `raw` keeps the original catalog entities and is read by no
//! analysis; `meta` says when, from where and how the snapshot was made.
//!
//! The id is the lower-case hexadecimal SHA-256 of the RFC 8785 serialization of `content` in
//! its canonical form. The canonical form sorts every set-like array by a named key:
//!
//! | Array | Key |
//! |---|---|
//! | `nodes` | `id` |
//! | `edges` | `id` |
//! | `tags` of a node, `declared` of an edge | the string itself, duplicates dropped |
//! | `operations` of a definition | its fields in declaration order, duplicates dropped |
//! | `findings` | `kind`, then `subject`, then `detail`, duplicates dropped |
//!
//! `definitions` and `kindCounts` are objects, ordered by RFC 8785 itself.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::canonical_json::{CanonicalJsonError, to_canonical_json};

/// The version of the model schema, part of every content and therefore of every id.
pub const SCHEMA_VERSION: u32 = 1;

/// The `catalogUrl` of a snapshot read from files.
pub const CATALOG_URL_FILE: &str = "file";

/// The `declaredBy` of an edge whose declaring entity cannot be derived.
pub const DECLARED_BY_UNKNOWN: &str = "unknown";

/// The provenance of every record read from the Backstage catalog.
pub const SOURCE_BACKSTAGE: &str = "backstage";

/// Why a content or a snapshot is not a valid canonical model.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    /// Two nodes carry the same id.
    #[error("the node id `{0}` occurs more than once")]
    DuplicateNode(String),
    /// Two edges carry the same id.
    #[error("the edge id `{0}` occurs more than once")]
    DuplicateEdge(String),
    /// An edge id is not the one its source, class and target give.
    #[error("the edge id `{found}` does not match its source, class and target: `{expected}`")]
    EdgeIdMismatch {
        /// The id the edge carries.
        found: String,
        /// The id derived from its source, class and target.
        expected: String,
    },
    /// A snapshot id is not 64 lower-case hexadecimal characters.
    #[error("`{0}` is not a snapshot id: 64 lower-case hexadecimal characters are expected")]
    InvalidSnapshotId(String),
    /// A snapshot carries an id that its content does not give.
    #[error("the snapshot says its id is {stored}, its content gives {computed}")]
    SnapshotIdMismatch {
        /// The id the snapshot carries.
        stored: SnapshotId,
        /// The id computed from its content.
        computed: SnapshotId,
    },
    /// The content has no canonical serialization.
    #[error(transparent)]
    CanonicalJson(#[from] CanonicalJsonError),
    /// A raw entity is not a JSON document.
    #[error("the raw entity of `{id}` is not JSON: {reason}")]
    RawEntity {
        /// The node the entity belongs to.
        id: String,
        /// What the JSON reader said.
        reason: String,
    },
}

/// One catalog entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Node {
    /// The normalized entity ref, `kind:namespace/name`, lower case.
    pub id: String,
    /// The entity kind.
    pub kind: String,
    /// `spec.type`, when declared.
    #[serde(rename = "type")]
    pub entity_type: Option<String>,
    /// The name in its original case.
    pub name: String,
    /// The namespace, the default one made explicit.
    pub namespace: String,
    /// The declared title.
    pub title: Option<String>,
    /// The declared owner, as a node id.
    pub owner: Option<String>,
    /// The declared system, as a node id.
    pub system: Option<String>,
    /// The domain declared by the system, as a node id.
    pub domain: Option<String>,
    /// The declared lifecycle.
    pub lifecycle: Option<String>,
    /// The declared tags. A set: sorted, without duplicates, in the canonical form.
    pub tags: Vec<String>,
    /// Which source the node was read from.
    pub source: String,
}

/// What a stored edge means. Which classes are dependencies is decided by the projections.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeClass {
    /// A declared dependency on a component or an API.
    Technical,
    /// A declared dependency on a resource.
    Infrastructure,
    /// A component consumes an API.
    ApiConsumption,
    /// An API requires its provider.
    ApiProvision,
    /// `partOf` and its like. An attribute, never a dependency.
    Containment,
    /// `ownedBy`. An attribute, never a dependency.
    Ownership,
    /// A relation type the mapping does not know.
    Unknown,
}

impl EdgeClass {
    /// The name of the class as it is written in an edge id and in every output.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Technical => "technical",
            Self::Infrastructure => "infrastructure",
            Self::ApiConsumption => "api-consumption",
            Self::ApiProvision => "api-provision",
            Self::Containment => "containment",
            Self::Ownership => "ownership",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for EdgeClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One canonical edge. `source → target` reads "source requires target" for the dependency
/// classes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edge {
    /// `source class target`, separated by single spaces. See [`edge_id`].
    pub id: String,
    /// The id of the source node.
    pub source: String,
    /// The id of the target node.
    pub target: String,
    /// The class of the edge.
    pub class: EdgeClass,
    /// The declared relation names that produced the edge. A set: sorted, without duplicates,
    /// in the canonical form.
    pub declared: Vec<String>,
    /// The id of the entity that declared the relation, or [`DECLARED_BY_UNKNOWN`].
    pub declared_by: String,
    /// Which source the edge was read from. Named apart from `source`, the endpoint.
    pub provenance: String,
}

impl Edge {
    /// An edge whose id is derived from its source, class and target.
    #[must_use]
    pub fn new(
        source: impl Into<String>,
        class: EdgeClass,
        target: impl Into<String>,
        declared: Vec<String>,
        declared_by: impl Into<String>,
        provenance: impl Into<String>,
    ) -> Self {
        let source = source.into();
        let target = target.into();
        Self {
            id: edge_id(&source, class, &target),
            source,
            target,
            class,
            declared,
            declared_by: declared_by.into(),
            provenance: provenance.into(),
        }
    }
}

/// The id of the edge of `class` from `source` to `target`: the three, separated by spaces.
#[must_use]
pub fn edge_id(source: &str, class: EdgeClass, target: &str) -> String {
    format!("{source} {class} {target}")
}

/// The format a definition was detected as.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum DefinitionFormat {
    /// OpenAPI 3 or Swagger 2.
    Openapi,
    /// AsyncAPI 2 or 3.
    Asyncapi,
    /// Protocol buffers with gRPC services.
    Grpc,
    /// A GraphQL schema.
    Graphql,
    /// No format was detected.
    Unknown,
}

/// The one parse status of a definition.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ParseStatus {
    /// Operations were extracted and nothing was skipped.
    Parsed,
    /// Operations were extracted and something was skipped.
    Partial,
    /// The definition parsed and declares no operation.
    NoOperations,
    /// The definition is a placeholder the catalog did not resolve.
    UnresolvedPlaceholder,
    /// The format is not one TARGET reads.
    UnsupportedFormat,
    /// The definition could not be parsed.
    Invalid,
    /// A size or structural limit was exceeded.
    LimitExceeded,
    /// The entity declares no definition.
    Missing,
}

/// One operation of an API, named by the fields of its format.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(untagged, deny_unknown_fields)]
pub enum Operation {
    /// OpenAPI 3 and Swagger 2.
    OpenApi {
        /// The HTTP method.
        method: String,
        /// The path template.
        path: String,
    },
    /// AsyncAPI 2 and 3.
    AsyncApi {
        /// `send` or `receive`, as the application acts.
        action: String,
        /// The channel.
        channel: String,
    },
    /// gRPC.
    Grpc {
        /// The service, qualified by its package.
        service: String,
        /// The method.
        method: String,
    },
    /// GraphQL.
    GraphQl {
        /// The root type.
        root: String,
        /// The field of the root type.
        field: String,
    },
}

/// What is kept of an API definition. The text itself is stored nowhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApiDefinition {
    /// The lower-case hexadecimal SHA-256 of the definition.
    pub sha256: String,
    /// The size of the definition in bytes.
    pub bytes: u64,
    /// The detected format.
    pub format: DefinitionFormat,
    /// The parse status.
    pub status: ParseStatus,
    /// A short reason for the status. Never quotes the definition.
    pub reason: String,
    /// The extracted operations. A set: sorted, without duplicates, in the canonical form.
    pub operations: Vec<Operation>,
}

/// Something the normalization saw and that is not a node or an edge.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Finding {
    /// The kind of finding, such as `dangling` or `multi-provider-api`.
    pub kind: String,
    /// The entity the finding is about.
    pub subject: String,
    /// What was found.
    pub detail: String,
}

/// The hashed part of a snapshot. It holds no time, no floating-point value, and nothing
/// about where the entities were read from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Content {
    /// The version of the model schema, [`SCHEMA_VERSION`] for a content built by this tool.
    pub schema_version: u32,
    /// The nodes. A set, keyed by `id`.
    pub nodes: Vec<Node>,
    /// The edges. A set, keyed by `id`.
    pub edges: Vec<Edge>,
    /// The definition record of each API, by node id.
    pub definitions: BTreeMap<String, ApiDefinition>,
    /// The findings. A set, keyed by `kind`, `subject` and `detail`.
    pub findings: Vec<Finding>,
    /// The number of entities seen per kind, ignored kinds included.
    pub kind_counts: BTreeMap<String, u64>,
}

impl Content {
    /// The canonical form: every set-like array sorted by its key, duplicates of tags,
    /// declared names, operations and findings dropped.
    ///
    /// # Errors
    ///
    /// Fails when two nodes or two edges share an id, or when an edge id is not the one its
    /// source, class and target give.
    pub fn into_canonical(mut self) -> Result<Self, ModelError> {
        for node in &mut self.nodes {
            node.tags.sort_unstable();
            node.tags.dedup();
        }
        self.nodes.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        if let Some(pair) = self.nodes.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(ModelError::DuplicateNode(pair[0].id.clone()));
        }

        for edge in &mut self.edges {
            let expected = edge_id(&edge.source, edge.class, &edge.target);
            if edge.id != expected {
                return Err(ModelError::EdgeIdMismatch {
                    found: edge.id.clone(),
                    expected,
                });
            }
            edge.declared.sort_unstable();
            edge.declared.dedup();
        }
        self.edges.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        if let Some(pair) = self.edges.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(ModelError::DuplicateEdge(pair[0].id.clone()));
        }

        for definition in self.definitions.values_mut() {
            definition.operations.sort_unstable();
            definition.operations.dedup();
        }
        self.findings.sort_unstable();
        self.findings.dedup();
        Ok(self)
    }

    /// The RFC 8785 serialization of the canonical form: the bytes the id is the hash of.
    ///
    /// # Errors
    ///
    /// As [`Content::into_canonical`], and when a count is beyond 2^53 - 1.
    pub fn canonical_json(&self) -> Result<Vec<u8>, ModelError> {
        // A content read from a snapshot is in canonical form already: no copy is made of it.
        if self.is_canonical() {
            return Ok(to_canonical_json(self)?);
        }
        let canonical = self.clone().into_canonical()?;
        Ok(to_canonical_json(&canonical)?)
    }

    /// Whether [`Content::into_canonical`] would give this content back as it is. `false`
    /// also for a content it refuses.
    fn is_canonical(&self) -> bool {
        fn a_set<T: Ord>(items: &[T]) -> bool {
            items.windows(2).all(|pair| pair[0] < pair[1])
        }
        let edge_is = |edge: &Edge| {
            // The id of `edge_id`, compared without building it.
            let class = edge.class.as_str();
            let id = edge.id.as_bytes();
            let (source, target) = (edge.source.as_bytes(), edge.target.as_bytes());
            id.len() == source.len() + class.len() + target.len() + 2
                && id.starts_with(source)
                && id.ends_with(target)
                && id
                    .get(source.len()..id.len() - target.len())
                    .is_some_and(|middle| {
                        middle.first() == Some(&b' ')
                            && middle.last() == Some(&b' ')
                            && middle.get(1..middle.len() - 1) == Some(class.as_bytes())
                    })
                && a_set(&edge.declared)
        };
        self.nodes.windows(2).all(|pair| pair[0].id < pair[1].id)
            && self.nodes.iter().all(|node| a_set(&node.tags))
            && self.edges.windows(2).all(|pair| pair[0].id < pair[1].id)
            && self.edges.iter().all(edge_is)
            && self
                .definitions
                .values()
                .all(|definition| a_set(&definition.operations))
            && a_set(&self.findings)
    }

    /// The snapshot id of this content.
    ///
    /// # Errors
    ///
    /// As [`Content::canonical_json`].
    pub fn id(&self) -> Result<SnapshotId, ModelError> {
        Ok(SnapshotId::of_bytes(&self.canonical_json()?))
    }
}

/// The SHA-256 of `bytes`, as 64 lower-case hexadecimal characters.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}

/// The id of a snapshot: 64 lower-case hexadecimal characters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SnapshotId(String);

impl SnapshotId {
    fn of_bytes(bytes: &[u8]) -> Self {
        Self(sha256_hex(bytes))
    }

    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The schema of an id in the OpenAPI document of the service: a string, never the tuple
/// struct the type is.
impl utoipa::PartialSchema for SnapshotId {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        utoipa::openapi::ObjectBuilder::new()
            .schema_type(utoipa::openapi::schema::Type::String)
            .description(Some(
                "The id of a snapshot: 64 lower-case hexadecimal characters.",
            ))
            .pattern(Some("^[0-9a-f]{64}$"))
            .into()
    }
}

impl utoipa::ToSchema for SnapshotId {}

impl fmt::Display for SnapshotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for SnapshotId {
    type Err = ModelError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s.to_owned())
    }
}

impl TryFrom<String> for SnapshotId {
    type Error = ModelError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let well_formed = value.len() == 64
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if well_formed {
            Ok(Self(value))
        } else {
            Err(ModelError::InvalidSnapshotId(value))
        }
    }
}

impl From<SnapshotId> for String {
    fn from(id: SnapshotId) -> Self {
        id.0
    }
}

/// The part of a snapshot that says when, from where and how it was made. Outside the id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Meta {
    /// The catalog the entities were read from, or [`CATALOG_URL_FILE`] for file input.
    pub catalog_url: String,
    /// When the content was first ingested, as the caller formats it. This crate reads no
    /// clock.
    pub ingested_at: String,
    /// The version of the tool that made the snapshot.
    pub tool_version: String,
    /// The entity kinds the ingest read in full.
    pub kinds_ingested: Vec<String>,
    /// Whether the catalog was seen to change during the ingest.
    pub drift: bool,
}

/// The original catalog entity of one node, kept as the JSON text it is stored as. No
/// analysis reads it, so a snapshot that is loaded does not build it: the text is checked to
/// be JSON, kept, and written back as it is. [`RawEntity::to_value`] reads it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RawEntity(Box<serde_json::value::RawValue>);

impl RawEntity {
    /// The raw entity of `value`: its compact JSON text, the keys of every object sorted.
    ///
    /// # Errors
    ///
    /// When the value has no JSON text, which a value read from JSON always has.
    pub fn from_value(value: &serde_json::Value) -> Result<Self, serde_json::Error> {
        serde_json::value::to_raw_value(value).map(Self)
    }

    /// The JSON text of the entity.
    #[must_use]
    pub fn json(&self) -> &str {
        self.0.get()
    }

    /// The entity, read.
    ///
    /// # Errors
    ///
    /// Never for an entity made by [`RawEntity::from_value`] or read from a snapshot: the
    /// text was checked to be JSON then.
    pub fn to_value(&self) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::from_str(self.json())
    }
}

impl PartialEq for RawEntity {
    fn eq(&self, other: &Self) -> bool {
        self.json() == other.json()
    }
}

impl Eq for RawEntity {}

impl fmt::Debug for RawEntity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.json())
    }
}

/// One catalog snapshot: the content, the id it gives, and the two parts outside the id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshot {
    /// The SHA-256 of the canonical serialization of `content`.
    pub id: SnapshotId,
    /// The canonical model, in canonical form.
    pub content: Content,
    /// The original catalog entity of each node, minus `spec.definition`, by node id. Read by
    /// no analysis.
    pub raw: BTreeMap<String, RawEntity>,
    /// When, from where and how the snapshot was made.
    pub meta: Meta,
}

impl Snapshot {
    /// A snapshot of `content`, put in canonical form, with the id it gives.
    ///
    /// # Errors
    ///
    /// As [`Content::id`].
    pub fn new(
        content: Content,
        raw: BTreeMap<String, serde_json::Value>,
        meta: Meta,
    ) -> Result<Self, ModelError> {
        let content = content.into_canonical()?;
        let id = SnapshotId::of_bytes(&to_canonical_json(&content)?);
        let raw = raw
            .into_iter()
            .map(|(id, entity)| match RawEntity::from_value(&entity) {
                Ok(entity) => Ok((id, entity)),
                Err(error) => Err(ModelError::RawEntity {
                    id,
                    reason: error.to_string(),
                }),
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            id,
            content,
            raw,
            meta,
        })
    }

    /// Checks that the id the snapshot carries is the one its content gives. For a snapshot
    /// that was read rather than built.
    ///
    /// # Errors
    ///
    /// [`ModelError::SnapshotIdMismatch`] when it is not, and as [`Content::id`].
    pub fn verify_id(&self) -> Result<(), ModelError> {
        let computed = self.content.id()?;
        if computed == self.id {
            Ok(())
        } else {
            Err(ModelError::SnapshotIdMismatch {
                stored: self.id.clone(),
                computed,
            })
        }
    }
}

#[cfg(test)]
mod tests;
