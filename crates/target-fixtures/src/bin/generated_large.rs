//! Writes the `generated-large` fixture to a directory, ready for
//! `target ingest --from-file <DIR>`.
//!
//! ```text
//! generated-large [--seed N] [--entities N] [--relations N] <DIR>
//! ```
//!
//! The defaults are the fixture itself: `fixtures/README.md`.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use target_fixtures::generated_large::{Spec, generate};

const USAGE: &str = "usage: generated-large [--seed N] [--entities N] [--relations N] <DIR>";

fn parse(arguments: &[String]) -> Result<(Spec, PathBuf), String> {
    let mut spec = Spec::large();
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
            flag if flag.starts_with("--") => return Err(format!("unknown flag {flag}")),
            path if directory.is_none() => directory = Some(PathBuf::from(path)),
            _ => return Err("one directory only".to_owned()),
        }
    }
    // Four relations per entity unless told otherwise, as the fixture itself.
    spec.relations = relations.unwrap_or(spec.entities * 4);
    directory
        .map(|directory| (spec, directory))
        .ok_or_else(|| "no directory given".to_owned())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let (spec, directory) = match parse(&arguments) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let generated = match generate(&spec) {
        Ok(generated) => generated,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let file = directory.join("entities.yaml");
    if let Err(error) =
        fs::create_dir_all(&directory).and_then(|()| fs::write(&file, generated.to_yaml()))
    {
        eprintln!("error: `{}` cannot be written: {error}", file.display());
        return ExitCode::FAILURE;
    }
    println!(
        "generated-large: seed {}, {} entities, {} declared relations, {} relation entries: {}",
        spec.seed,
        spec.entities,
        spec.relations,
        generated.relation_entries(),
        file.display()
    );
    ExitCode::SUCCESS
}
