//! One page of `GET /api/catalog/entities/by-query`, decoded entity by entity.

use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;
use target_core::normalize::entity_ref;

/// The envelope of a page. Each item stays undecoded text here, so that one item that cannot
/// be decoded does not take the page with it. `totalItems` is not read: it is frozen at the
/// first page and is no completeness check (`docs/explanation/studies/catalog-api.md`).
#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    items: Vec<&'a RawValue>,
    #[serde(rename = "pageInfo", default)]
    page_info: PageInfo,
}

#[derive(Deserialize, Default)]
struct PageInfo {
    #[serde(rename = "nextCursor", default)]
    next_cursor: Option<String>,
}

/// The identity fields of an item, read without decoding the rest of it.
#[derive(Deserialize)]
struct IdentityFields {
    kind: String,
    metadata: IdentityMetadata,
}

#[derive(Deserialize)]
struct IdentityMetadata {
    name: String,
    #[serde(default)]
    namespace: Option<String>,
    #[serde(default)]
    etag: Option<String>,
}

/// Who an item is.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Identity {
    pub(super) entity_ref: String,
    pub(super) etag: Option<String>,
}

/// One item of a page.
pub(super) enum Item {
    /// The item, decoded. It may still not be a usable entity: normalization decides.
    Decoded(Value),
    /// The item could not be decoded; who it is, when the identity fields could be read.
    Undecodable(Option<Identity>),
}

/// A decoded page.
pub(super) struct Page {
    pub(super) items: Vec<Item>,
    pub(super) next_cursor: Option<String>,
}

/// Decodes a response body. `None` when the body is not a by-query page at all.
pub(super) fn decode(body: &[u8]) -> Option<Page> {
    let envelope: Envelope<'_> = serde_json::from_slice(body).ok()?;
    let items = envelope
        .items
        .into_iter()
        .map(|raw| match serde_json::from_str::<Value>(raw.get()) {
            Ok(value) => Item::Decoded(value),
            Err(_) => Item::Undecodable(identity(raw.get())),
        })
        .collect();
    Some(Page {
        items,
        next_cursor: envelope
            .page_info
            .next_cursor
            .filter(|cursor| !cursor.is_empty()),
    })
}

/// Who an item that could not be decoded as a whole is, when its identity fields can be.
fn identity(raw: &str) -> Option<Identity> {
    let fields: IdentityFields = serde_json::from_str(raw).ok()?;
    let entity_ref = entity_ref(&serde_json::json!({
        "kind": fields.kind,
        "metadata": {"name": fields.metadata.name, "namespace": fields.metadata.namespace},
    }))?;
    Some(Identity {
        entity_ref,
        etag: fields.metadata.etag,
    })
}
