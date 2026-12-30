//! `target proposal export`: reads a proposal file, has it judged and rendered by
//! `target-litmus`, and writes the package whole or not at all. The files are written in a
//! directory beside the final one, which is then renamed, in one step of the filesystem.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use target_litmus::{ExportConfiguration, Exportable, Package, Refusal, RenderError};

use super::staging::{FileError, Staging, file_error, parent_of};

/// Why no package was written.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// The proposal file gives no text.
    #[error("{0}")]
    Proposal(String),
    /// The export refuses the proposal. The message starts with the reason id.
    #[error("{}: {}", .0.id(), .0)]
    Refused(Refusal),
    /// The package could not be rendered.
    #[error("{0}")]
    Render(#[from] RenderError),
    /// The output directory cannot be used.
    #[error("the output directory {}: {why}", path.display())]
    Output {
        /// The directory.
        path: PathBuf,
        /// Why not.
        why: &'static str,
    },
    /// The filesystem refused an operation.
    #[error(transparent)]
    File(#[from] FileError),
}

/// What was exported: its text is the report of the command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    output: PathBuf,
    engine: String,
}

impl fmt::Display for Exported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "package: {}", self.output.display())?;
        writeln!(f, "engine:  {}, stopped", self.engine)?;
        writeln!(
            f,
            "\nTARGET applied and started nothing. The README.md of the package says what \
             applying does, and how to start and stop."
        )
    }
}

/// Exports the proposal of `file` into `output`.
///
/// # Errors
///
/// Fails when the file cannot be read, the proposal is refused, `output` is in use or a file
/// cannot be written. Nothing is then left on disk.
pub fn export(
    file: &Path,
    output: &Path,
    configuration: &ExportConfiguration,
) -> Result<Exported, ExportError> {
    let document = super::read(file).map_err(ExportError::Proposal)?;
    let exportable =
        Exportable::from_document(document, configuration).map_err(ExportError::Refused)?;
    let package = exportable.package()?;
    let engine = exportable.engine_name()?;
    write_whole(&package, output)?;
    Ok(Exported {
        output: output.to_path_buf(),
        engine,
    })
}

fn write_whole(package: &Package, output: &Path) -> Result<(), ExportError> {
    let output = free_directory(output)?;
    if output.file_name().is_none() {
        return Err(ExportError::Output {
            path: output,
            why: "has no name of its own",
        });
    }
    let staging = Staging::beside(&output)?;
    for file in package.files() {
        staging.write(file.path, &file.text)?;
    }
    Ok(staging.become_directory(&output)?)
}

/// The path to rename to: `output` when it does not exist, and the directory it names when it is
/// an empty one.
fn free_directory(output: &Path) -> Result<PathBuf, ExportError> {
    let refused = |why| ExportError::Output {
        path: output.to_path_buf(),
        why,
    };
    match fs::read_dir(output) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                return Err(refused("is not empty"));
            }
            // A link stays, and the directory it leads to is the one that is replaced.
            let directory = fs::canonicalize(output).map_err(file_error(output))?;
            if std::env::current_dir().is_ok_and(|current| current == directory) {
                return Err(refused(
                    "is the working directory, which the package would replace: name a new one",
                ));
            }
            Ok(directory)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let parent = parent_of(output);
            if parent.is_dir() {
                Ok(output.to_path_buf())
            } else {
                Err(refused("is in a directory that does not exist"))
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotADirectory => {
            Err(refused("is not a directory"))
        }
        Err(error) => Err(file_error(output)(error).into()),
    }
}
