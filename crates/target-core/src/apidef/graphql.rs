//! GraphQL schemas: one operation per field of the Query, Mutation and Subscription root
//! types. apollo-parser recovers from syntax errors and stops at its recursion and token
//! limits.

use std::collections::BTreeMap;

use apollo_parser::Parser;
use apollo_parser::cst::{self, Definition};

use super::{MAX_GRAPHQL_RECURSION, MAX_GRAPHQL_TOKENS, Outcome, Skipped, extracted, skip};
use crate::model::{DefinitionFormat, Operation, ParseStatus};

/// The three roots, as every operation names them whatever the schema calls its root types.
const QUERY: &str = "Query";
const MUTATION: &str = "Mutation";
const SUBSCRIPTION: &str = "Subscription";

pub(super) fn read(text: &str) -> Outcome {
    let tree = Parser::new(text)
        .recursion_limit(MAX_GRAPHQL_RECURSION)
        .token_limit(MAX_GRAPHQL_TOKENS)
        .parse();
    let errors = tree.errors().count();
    if tree.errors().any(apollo_parser::Error::is_limit) {
        return Outcome::empty(
            DefinitionFormat::Graphql,
            ParseStatus::LimitExceeded,
            "GraphQL nested deeper than 64 levels or longer than 2,000,000 tokens",
        );
    }
    let definitions: Vec<Definition> = tree.document().definitions().collect();
    let roots = root_types(&definitions);

    let mut operations = Vec::new();
    for definition in &definitions {
        let (name, fields) = match definition {
            Definition::ObjectTypeDefinition(object) => (object.name(), object.fields_definition()),
            Definition::ObjectTypeExtension(object) => (object.name(), object.fields_definition()),
            _ => continue,
        };
        let (Some(name), Some(fields)) = (name, fields) else {
            continue;
        };
        let Some(root) = roots.get(name.text().as_str()) else {
            continue;
        };
        for field in fields.field_definitions() {
            if let Some(field) = field.name() {
                operations.push(Operation::GraphQl {
                    root: (*root).to_owned(),
                    field: field.text().to_string(),
                });
            }
        }
    }

    if errors > 0 && operations.is_empty() {
        return Outcome::empty(
            DefinitionFormat::Graphql,
            ParseStatus::Invalid,
            "not a valid GraphQL schema",
        );
    }
    let mut skipped = Skipped::new();
    for _ in 0..errors {
        skip(&mut skipped, "a syntax error the parser recovered from");
    }
    extracted(DefinitionFormat::Graphql, operations, skipped)
}

/// The name of each root type, with the root it is. A schema that declares its roots has
/// those and no other; one that does not has the three default names.
fn root_types(definitions: &[Definition]) -> BTreeMap<String, &'static str> {
    let mut declared = false;
    let mut roots = BTreeMap::new();
    for definition in definitions {
        let listed = match definition {
            Definition::SchemaDefinition(schema) => {
                declared = true;
                schema.root_operation_type_definitions()
            }
            Definition::SchemaExtension(schema) => schema.root_operation_type_definitions(),
            _ => continue,
        };
        for root in listed {
            let (Some(operation), Some(name)) = (
                root.operation_type(),
                root.named_type().and_then(|named| named.name()),
            ) else {
                continue;
            };
            roots.insert(name.text().to_string(), root_of(&operation));
        }
    }
    if !declared {
        for root in [QUERY, MUTATION, SUBSCRIPTION] {
            if !roots.values().any(|taken| *taken == root) {
                roots.entry(root.to_owned()).or_insert(root);
            }
        }
    }
    roots
}

fn root_of(operation: &cst::OperationType) -> &'static str {
    if operation.query_token().is_some() {
        QUERY
    } else if operation.mutation_token().is_some() {
        MUTATION
    } else {
        SUBSCRIPTION
    }
}
