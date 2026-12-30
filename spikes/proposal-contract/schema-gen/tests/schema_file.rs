//! The mechanism of `openapi/target.openapi.json`, for a schema file: the test compares the
//! generated schema with the committed copy, byte for byte, and writes the copy only when
//! asked (`SPIKE_UPDATE_SCHEMA=1`, which a `mise run schema` task would set).
//! Modelled on `crates/target-cli/tests/serve_openapi.rs`,
//! `served_document_equals_the_committed_copy`.

use std::fs;
use std::path::PathBuf;

const UPDATE: &str = "SPIKE_UPDATE_SCHEMA";

fn committed_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schema/proposal.schema.json")
}

#[test]
fn generated_schema_equals_the_committed_copy() {
    let generated = schema_gen::schemars_schema();
    // The same bytes twice in one process.
    assert_eq!(generated, schema_gen::schemars_schema());
    let path = committed_path();
    if std::env::var_os(UPDATE).is_some_and(|value| value == "1") {
        fs::write(&path, &generated).expect("the committed copy is written");
        return;
    }
    let committed = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("the committed schema cannot be read at {} ({error}); write it with {UPDATE}=1", path.display())
    });
    assert!(
        generated == committed,
        "the schema the types generate is not the committed copy, {}. If the change is meant, \
         regenerate it ({UPDATE}=1), read the diff, and commit it.",
        path.display()
    );
}

/// The schema file is not the only guard: every instance the types refuse, the schema should
/// refuse too. That comparison needs a validator; here it is check-schemas.py.
#[test]
fn the_committed_copy_is_json_with_sorted_keys() {
    let text = fs::read_to_string(committed_path()).expect("written by the update run");
    let value: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let mut again = serde_json::to_string_pretty(&value).expect("JSON");
    again.push('\n');
    assert_eq!(text, again, "re-serializing changes nothing: keys are in sorted order");
}
