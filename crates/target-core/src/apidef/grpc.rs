//! Protocol buffer definitions: one operation per RPC, named by `package.Service` and the
//! method. One file is parsed by protox-parse; imports are never resolved.

use super::{Outcome, Skipped, extracted};
use crate::model::{DefinitionFormat, Operation, ParseStatus};

/// The name the parser is given for the file. It reads no file.
const FILE_NAME: &str = "definition.proto";

/// How the parser's message starts when messages nest deeper than it accepts. A test holds
/// the parser to it.
const NESTING_LIMIT_MESSAGE: &str = "reached maximum recursion limit";

pub(super) fn read(text: &str) -> Outcome {
    if declares_edition(text) {
        return Outcome::empty(
            DefinitionFormat::Grpc,
            ParseStatus::UnsupportedFormat,
            "protobuf editions are not read",
        );
    }
    match protox_parse::parse(FILE_NAME, text) {
        Ok(file) => {
            let package = file.package();
            let mut operations = Vec::new();
            for service in &file.service {
                let qualified = if package.is_empty() {
                    service.name().to_owned()
                } else {
                    format!("{package}.{}", service.name())
                };
                for method in &service.method {
                    operations.push(Operation::Grpc {
                        service: qualified.clone(),
                        method: method.name().to_owned(),
                    });
                }
            }
            extracted(DefinitionFormat::Grpc, operations, Skipped::new())
        }
        // The parser's message may quote the definition: only its kind is read.
        Err(error) if error.to_string().starts_with(NESTING_LIMIT_MESSAGE) => Outcome::empty(
            DefinitionFormat::Grpc,
            ParseStatus::LimitExceeded,
            "protobuf messages nested deeper than the parser reads",
        ),
        Err(_) => Outcome::empty(
            DefinitionFormat::Grpc,
            ParseStatus::Invalid,
            "not a valid protobuf file",
        ),
    }
}

/// Whether the file opens with `edition = ...`, which protox-parse does not read
/// (`docs/explanation/studies/api-definition-parsing.md`). Comments before it are passed over.
fn declares_edition(text: &str) -> bool {
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix("//") {
            rest = after.split_once('\n').map_or("", |(_, after)| after);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.split_once("*/").map_or("", |(_, after)| after);
        } else {
            break;
        }
    }
    rest.strip_prefix("edition")
        .is_some_and(|after| after.trim_start().starts_with('='))
}
