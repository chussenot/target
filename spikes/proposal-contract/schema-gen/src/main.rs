//! Writes, into the directory given: both schemas, the instances and what serde says of each.
use std::path::PathBuf;

use schema_gen::{Proposal, instances, schemars_schema, utoipa_schema};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).ok_or("usage: schema-gen <out-dir>")?);
    std::fs::create_dir_all(&out)?;
    std::fs::write(out.join("proposal.schemars.schema.json"), schemars_schema())?;
    std::fs::write(out.join("proposal.utoipa.schema.json"), utoipa_schema())?;
    let verdicts: Vec<_> = instances()
        .into_iter()
        .map(|(name, document)| {
            let serde = serde_json::from_value::<Proposal>(document.clone());
            json!({
                "name": name,
                "document": document,
                "serdeAccepts": serde.is_ok(),
                "serdeError": serde.err().map(|error| error.to_string()),
            })
        })
        .collect();
    std::fs::write(out.join("instances.json"), serde_json::to_string_pretty(&verdicts)?)?;

    // The two traps.
    use schema_gen::traps::{FaultRenamedAtOnce, ScopeWithUnit};
    let extra = json!({"kind": "one-pod", "percent": 5});
    println!(
        "serde, unit variant of an internally tagged enum with deny_unknown_fields, given an unknown field: {:?}",
        serde_json::from_value::<ScopeWithUnit>(extra)
    );
    println!("serde writes: {}", serde_json::to_string(&FaultRenamedAtOnce::PodDelete { duration_seconds: 30 })?);
    println!(
        "utoipa documents: {}",
        serde_json::to_string(&<FaultRenamedAtOnce as utoipa::PartialSchema>::schema())?
    );
    println!(
        "utoipa, deny_unknown_fields and a maximum on the variant: {}",
        serde_json::to_string(&<schema_gen::traps::ScopeVariantDenies as utoipa::PartialSchema>::schema())?
    );
    // Can the schemars schema be carried into an OpenAPI document as a utoipa schema?
    let generated: serde_json::Value = serde_json::from_str(&schemars_schema())?;
    for name in ["Fault", "Scope", "Resolution", "HypothesisKind"] {
        let definition = &generated["$defs"][name];
        match serde_json::from_value::<utoipa::openapi::RefOr<utoipa::openapi::Schema>>(definition.clone()) {
            Ok(schema) => println!(
                "schemars {name} through utoipa's Schema type: same JSON after the round trip: {}",
                serde_json::to_value(&schema)? == *definition
            ),
            Err(error) => println!("schemars {name} through utoipa's Schema type: refused: {error}"),
        }
    }
    println!("schemars documents: {}", serde_json::to_string(&schemars::schema_for!(FaultRenamedAtOnce))?);
    Ok(())
}
