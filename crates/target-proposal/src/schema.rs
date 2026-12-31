//! The JSON Schema of a proposal and of a result, generated from the types of the contracts
//! (`docs/explanation/decisions/0019-rust-types-are-the-schema.md`). The committed copy of the
//! first is `schemas/resilience-experiment-proposal.schema.json`: a test compares the two.

use schemars::generate::SchemaSettings;
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema};
use serde_json::Value;

use crate::canonical_json::MAX_SAFE_INTEGER;
use crate::contract::Proposal;
use crate::result::ExperimentResult;

/// The JSON Schema of a proposal (draft 2020-12), pretty-printed, its keys sorted, with a final
/// line feed.
///
/// # Errors
///
/// Fails when the schema cannot be written as JSON, which nothing is known to cause.
pub fn schema_json() -> Result<String, serde_json::Error> {
    schema_of::<Proposal>()
}

/// The JSON Schema of a result, written the same way. It is not published as a file: the OpenAPI
/// document of the service holds it.
///
/// # Errors
///
/// Fails when the schema cannot be written as JSON, which nothing is known to cause.
pub fn result_schema_json() -> Result<String, serde_json::Error> {
    schema_of::<ExperimentResult>()
}

fn schema_of<T: JsonSchema>() -> Result<String, serde_json::Error> {
    let schema = SchemaSettings::draft2020_12()
        .with_transform(RecursiveTransform(refuse_null))
        .with_transform(RecursiveTransform(bound_counts))
        .into_generator()
        .into_root_schema_for::<T>();
    let mut json = serde_json::to_string_pretty(&schema)?;
    json.push('\n');
    Ok(json)
}

/// An optional field is absent, never `null`: schemars writes `T` or `null` for an `Option<T>`.
fn refuse_null(schema: &mut Schema) {
    if let Some(Value::Array(types)) = schema.get_mut("type") {
        types.retain(|name| name != "null");
        if let [only] = types.as_slice() {
            let only = only.clone();
            schema.insert("type".to_owned(), only);
        }
    }
    let Some(Value::Array(shapes)) = schema.get_mut("anyOf") else {
        return;
    };
    shapes.retain(|shape| shape.get("type").is_none_or(|name| name != "null"));
    if let [Value::Object(only)] = shapes.as_slice() {
        let only = only.clone();
        schema.remove("anyOf");
        for (key, value) in only {
            schema.insert(key, value);
        }
    }
}

/// A count is an integer canonical JSON can write: schemars gives a `u64` no maximum.
fn bound_counts(schema: &mut Schema) {
    if schema
        .get("format")
        .is_some_and(|format| format == "uint64")
    {
        schema.insert("maximum".to_owned(), MAX_SAFE_INTEGER.into());
    }
}
