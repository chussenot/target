//! Writes the `generated-large` fixture to a directory, ready for
//! `target ingest --from-file <DIR>`; with `--dense`, the `generated-dense` catalog of the
//! benchmark instead.
//!
//! ```text
//! generated-large [--seed N] [--entities N] [--relations N] <DIR>
//! generated-large --dense [--seed N] [--entities N] [--relations N] [--back-per-mille N] <DIR>
//! ```
//!
//! The defaults are the fixture itself: `fixtures/README.md`. With `--dense`, `--entities`
//! counts the Components, APIs and Resources and `--relations` the dependency declarations.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use target_fixtures::generated_dense;
use target_fixtures::generated_large::{Spec, generate};

const USAGE: &str = "usage: generated-large [--dense [--back-per-mille N]] [--seed N] [--entities N] [--relations N] <DIR>";

/// What was asked beside the spec of `generated-large`.
struct Dense {
    asked: bool,
    back_per_mille: Option<usize>,
}

fn parse(arguments: &[String]) -> Result<(Spec, Dense, PathBuf), String> {
    let mut spec = Spec::large();
    let mut dense = Dense {
        asked: false,
        back_per_mille: None,
    };
    let mut relations = None;
    let mut directory = None;
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let mut number = |name: &str| -> Result<u64, String> {
            rest.next()
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| format!("{name} takes a number"))
        };
        let size = |value: u64| usize::try_from(value).map_err(|error| error.to_string());
        match argument.as_str() {
            "--seed" => spec.seed = number("--seed")?,
            "--entities" => spec.entities = size(number("--entities")?)?,
            "--relations" => relations = Some(size(number("--relations")?)?),
            "--dense" => dense.asked = true,
            "--back-per-mille" => {
                dense.back_per_mille = Some(size(number("--back-per-mille")?)?);
            }
            flag if flag.starts_with("--") => return Err(format!("unknown flag {flag}")),
            path if directory.is_none() => directory = Some(PathBuf::from(path)),
            _ => return Err("one directory only".to_owned()),
        }
    }
    // Four relations per entity unless told otherwise, as the fixture itself.
    spec.relations = relations.unwrap_or(spec.entities * 4);
    if dense.back_per_mille.is_some() && !dense.asked {
        return Err("--back-per-mille goes with --dense".to_owned());
    }
    directory
        .map(|directory| (spec, dense, directory))
        .ok_or_else(|| "no directory given".to_owned())
}

/// The YAML of the catalog and the line that says what it is.
fn catalog(spec: &Spec, dense: &Dense) -> Result<(String, String), String> {
    if dense.asked {
        let mut dense_spec = generated_dense::Spec {
            seed: spec.seed,
            dependencies: spec.relations,
            ..generated_dense::Spec::sized(spec.entities)
        };
        if let Some(back_per_mille) = dense.back_per_mille {
            dense_spec.back_per_mille = back_per_mille;
        }
        let generated =
            generated_dense::generate(&dense_spec).map_err(|error| error.to_string())?;
        return Ok((
            generated.to_yaml(),
            format!(
                "generated-dense: seed {}, {} entities ({} Components, APIs and Resources), {} dependency declarations of {} declared relations, {} relation entries",
                dense_spec.seed,
                generated.entities.len(),
                dense_spec.entities,
                dense_spec.dependencies,
                generated.declared_relations,
                generated.relation_entries(),
            ),
        ));
    }
    let generated = generate(spec).map_err(|error| error.to_string())?;
    Ok((
        generated.to_yaml(),
        format!(
            "generated-large: seed {}, {} entities, {} declared relations, {} relation entries",
            spec.seed,
            spec.entities,
            spec.relations,
            generated.relation_entries(),
        ),
    ))
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let (spec, dense, directory) = match parse(&arguments) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let (yaml, summary) = match catalog(&spec, &dense) {
        Ok(catalog) => catalog,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let file = directory.join("entities.yaml");
    if let Err(error) = fs::create_dir_all(&directory).and_then(|()| fs::write(&file, yaml)) {
        eprintln!("error: `{}` cannot be written: {error}", file.display());
        return ExitCode::FAILURE;
    }
    println!("{summary}: {}", file.display());
    ExitCode::SUCCESS
}
