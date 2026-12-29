//! Entity refs: `kind:namespace/name`, lower case.

use serde_json::Value;

/// The namespace of an entity that names none.
pub const DEFAULT_NAMESPACE: &str = "default";

/// Whether `part` can be the kind, the namespace or the name of a ref, or a relation type:
/// not empty, and free of the characters that separate the parts of a ref or of an edge id.
pub(super) fn valid_part(part: &str) -> bool {
    !part.is_empty()
        && !part
            .chars()
            .any(|c| c == ':' || c == '/' || c.is_whitespace() || c.is_control())
}

/// A ref as written, `[kind:][namespace/]name`, made `kind:namespace/name` in lower case.
/// `None` when a part is missing or malformed.
pub(super) fn parse_ref(
    written: &str,
    default_kind: Option<&str>,
    default_namespace: &str,
) -> Option<String> {
    let (kind, rest) = match written.split_once(':') {
        Some((kind, rest)) => (kind, rest),
        None => (default_kind?, written),
    };
    let (namespace, name) = rest.split_once('/').unwrap_or((default_namespace, rest));
    if !(valid_part(kind) && valid_part(namespace) && valid_part(name)) {
        return None;
    }
    Some(format!("{kind}:{namespace}/{name}").to_lowercase())
}

/// A full ref as a person writes it, `kind:[namespace/]name` in any case, made the node id
/// `kind:namespace/name` in lower case with the default namespace made explicit. `None`
/// when the kind or the name is missing or a part is malformed.
#[must_use]
pub fn normalized_ref(written: &str) -> Option<String> {
    parse_ref(written.trim(), None, DEFAULT_NAMESPACE)
}

/// The kind of a normalized ref.
pub(super) fn kind_of(entity_ref: &str) -> &str {
    entity_ref.split_once(':').map_or("", |(kind, _)| kind)
}

/// The ref of a catalog entity, `kind:namespace/name` in lower case with the default
/// namespace made explicit, read from `kind`, `metadata.name` and `metadata.namespace`.
/// `None` when the entity does not carry them in a usable form.
#[must_use]
pub fn entity_ref(entity: &Value) -> Option<String> {
    let kind = entity.get("kind")?.as_str()?;
    let metadata = entity.get("metadata")?;
    let name = metadata.get("name")?.as_str()?;
    let namespace = match metadata.get("namespace") {
        None | Some(Value::Null) => DEFAULT_NAMESPACE,
        Some(namespace) => namespace.as_str()?,
    };
    if !(valid_part(kind) && valid_part(namespace) && valid_part(name)) {
        return None;
    }
    Some(format!("{kind}:{namespace}/{name}").to_lowercase())
}
