//! The schemas the OpenAPI document takes from a JSON Schema instead of a derive
//! (`docs/explanation/decisions/0019-rust-types-are-the-schema.md`): those of a proposal,
//! whose published schema, `schemas/resilience-experiment-proposal.schema.json`, is the
//! authority, and those of a result, whose types are the only one. OpenAPI 3.1 schemas are JSON Schema 2020-12, so a definition is copied as it is:
//! only its name and the references to it change.
//!
//! | In the JSON Schema | In the document |
//! |---|---|
//! | the schema itself | `#/components/schemas/Proposal` |
//! | `#/$defs/Origin` | `#/components/schemas/ProposalOrigin` |
//! | the schema of a result | `#/components/schemas/ExperimentResult` |
//! | its `#/$defs/ProbeOutcome` | `#/components/schemas/ExperimentResultProbeOutcome` |
//!
//! Every definition takes the prefix: `Sample` and `LabelId` name other types of the API.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use utoipa::openapi::schema::Schema;
use utoipa::openapi::security::{SecurityRequirement, SecurityScheme};
use utoipa::openapi::{Info, OpenApi as Document, OpenApiVersion, Paths, RefOr, Tag};

use target_core::dto::proposal::PROPOSAL_SCHEMA;
use target_proposal::{result_schema_json, schema_json};

const DEFINITIONS: &str = "#/$defs/";
const COMPONENTS: &str = "#/components/schemas/";

/// The name of the schema of a result in the document.
pub const RESULT_SCHEMA: &str = "ExperimentResult";

/// The document with the schemas of a proposal and of a result among its components, as pretty JSON.
///
/// # Errors
///
/// Fails when a schema cannot be written or read as JSON, which nothing is known to cause.
pub fn with_the_contracts(document: &Document) -> Result<String, serde_json::Error> {
    let mut spliced = definitions(PROPOSAL_SCHEMA, &schema_json()?)?;
    spliced.extend(definitions(RESULT_SCHEMA, &result_schema_json()?)?);
    let derived = document.components.as_ref();
    let mut schemas: BTreeMap<&str, Definition<'_>> = derived
        .iter()
        .flat_map(|components| &components.schemas)
        .map(|(name, schema)| (name.as_str(), Definition::Derived(schema)))
        .collect();
    schemas.extend(
        spliced
            .iter()
            .map(|(name, schema)| (name.as_str(), Definition::Spliced(schema))),
    );
    serde_json::to_string_pretty(&Written {
        openapi: &document.openapi,
        info: &document.info,
        paths: &document.paths,
        components: Components {
            schemas,
            security_schemes: derived.map(|components| &components.security_schemes),
        },
        security: document.security.as_ref(),
        tags: document.tags.as_ref(),
    })
}

/// The definitions of a JSON Schema under the names they have in the document: `name` for the
/// schema itself, and `name` followed by its own name for each of its `$defs`.
fn definitions(name: &str, schema: &str) -> Result<BTreeMap<String, Value>, serde_json::Error> {
    let mut root: serde_json::Map<String, Value> = serde_json::from_str(schema)?;
    // The dialect of the file: a definition inside a document states none.
    root.remove("$schema");
    let mut definitions = BTreeMap::new();
    if let Some(Value::Object(own)) = root.remove("$defs") {
        definitions.extend(
            own.into_iter()
                .map(|(own, definition)| (format!("{name}{own}"), definition)),
        );
    }
    definitions.insert(name.to_owned(), Value::Object(root));
    for definition in definitions.values_mut() {
        refer_to_components(name, definition);
    }
    Ok(definitions)
}

/// Makes every reference to a definition of the JSON Schema one to a component.
fn refer_to_components(name: &str, value: &mut Value) {
    match value {
        Value::Object(members) => {
            for (keyword, member) in members {
                match member {
                    Value::String(reference) if keyword == "$ref" => {
                        if let Some(own) = reference.strip_prefix(DEFINITIONS) {
                            *reference = format!("{COMPONENTS}{name}{own}");
                        }
                    }
                    _ => refer_to_components(name, member),
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                refer_to_components(name, item);
            }
        }
        _ => {}
    }
}

/// The members of the document, in the order utoipa writes them. Those this service leaves
/// unset are not here: a test holds that nothing of the document is lost.
#[derive(Serialize)]
struct Written<'a> {
    openapi: &'a OpenApiVersion,
    info: &'a Info,
    paths: &'a Paths,
    components: Components<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    security: Option<&'a Vec<SecurityRequirement>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tags: Option<&'a Vec<Tag>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Components<'a> {
    schemas: BTreeMap<&'a str, Definition<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    security_schemes: Option<&'a BTreeMap<String, RefOr<SecurityScheme>>>,
}

/// One schema of the document, and where it comes from.
#[derive(Serialize)]
#[serde(untagged)]
enum Definition<'a> {
    /// A type that derives `utoipa::ToSchema`.
    Derived(&'a RefOr<Schema>),
    /// A definition of a JSON Schema.
    Spliced(&'a Value),
}
