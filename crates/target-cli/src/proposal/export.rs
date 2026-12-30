//! `target proposal export`: reads a proposal file, has it judged and rendered by
//! `target-litmus`, and writes the package whole or not at all. The files are written in a
//! directory beside the final one, which is then renamed, in one step of the filesystem.

use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process;

use target_litmus::{ExportConfiguration, Exportable, Package, Refusal, RenderError};

use crate::store::sync_parent;

/// The most names tried for the directory the files are written in: one is taken only when an
/// export of the same process id was interrupted.
const STAGING_NAMES: u32 = 100;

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
    #[error("{}: {source}", path.display())]
    Io {
        /// What was read or written.
        path: PathBuf,
        /// Why it failed.
        source: io::Error,
    },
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
    let staging = Staging::beside(&output)?;
    for file in package.files() {
        write_file(&staging.path.join(file.path), &file.text)?;
    }
    staging.become_directory(&output)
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
            let directory = fs::canonicalize(output).map_err(io_error(output))?;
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
        Err(error) => Err(io_error(output)(error)),
    }
}

/// The directory that holds `path`: the working directory for a bare name.
fn parent_of(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> ExportError {
    let path = path.to_path_buf();
    move |source| ExportError::Io { path, source }
}

/// A new file, in directories made when missing, flushed to the disk.
fn write_file(path: &Path, text: &str) -> Result<(), ExportError> {
    fs::create_dir_all(parent_of(path)).map_err(io_error(path))?;
    File::create_new(path)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .map_err(io_error(path))?;
    sync_parent(path);
    Ok(())
}

/// The directory the files are written in, removed when it does not become the package.
struct Staging {
    path: PathBuf,
}

impl Staging {
    /// A new directory beside `output`, on the same filesystem, whose name says that it is no
    /// package.
    fn beside(output: &Path) -> Result<Self, ExportError> {
        let name = output.file_name().ok_or_else(|| ExportError::Output {
            path: output.to_path_buf(),
            why: "has no name of its own",
        })?;
        let mut attempt = 0;
        loop {
            let mut hidden = OsString::from(".");
            hidden.push(name);
            hidden.push(format!(".partial-{}-{attempt}", process::id()));
            let path = parent_of(output).join(hidden);
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error)
                    if error.kind() == io::ErrorKind::AlreadyExists && attempt < STAGING_NAMES =>
                {
                    attempt += 1;
                }
                Err(error) => return Err(io_error(&path)(error)),
            }
        }
    }

    /// Takes the name of the package. The filesystem refuses it when a file appeared there in
    /// the meantime.
    fn become_directory(self, output: &Path) -> Result<(), ExportError> {
        fs::rename(&self.path, output).map_err(io_error(output))?;
        sync_parent(output);
        Ok(())
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        // Already gone when it became the package. Nothing is left to report another failure on.
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("target-{name}-{}", process::id()));
            fs::create_dir(&path).expect("a new directory");
            Self(path)
        }

        fn names(&self) -> Vec<OsString> {
            let entries = fs::read_dir(&self.0).expect("the directory");
            entries.map(|e| e.expect("an entry").file_name()).collect()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Stopped by a failure after the first file: nothing is left, under any name.
    #[test]
    fn an_export_that_fails_half_way_leaves_nothing() {
        let scratch = Scratch::new("half-way");
        let output = scratch.0.join("out");
        let staging = Staging::beside(&output).expect("a directory");
        write_file(&staging.path.join("README.md"), "text").expect("written");
        // A file where the second one needs a directory.
        write_file(&staging.path.join("README.md/b"), "text").expect_err("no such directory");
        assert_eq!(scratch.names().len(), 1);
        assert!(!output.exists());
        drop(staging);
        assert_eq!(scratch.names(), Vec::<OsString>::new());
    }

    /// A file that appears in the output directory during the export is kept, and the package is
    /// not written.
    #[test]
    fn a_directory_that_fills_during_the_export_stays_as_it_is() {
        let scratch = Scratch::new("filled");
        let output = scratch.0.join("out");
        let staging = Staging::beside(&output).expect("a directory");
        write_file(&staging.path.join("README.md"), "text").expect("written");
        fs::create_dir(&output).expect("created");
        fs::write(output.join("mine"), "mine").expect("written");
        staging.become_directory(&output).expect_err("in use");
        assert_eq!(scratch.names(), ["out"]);
        assert_eq!(fs::read(output.join("mine")).expect("kept"), b"mine");
        assert!(!output.join("README.md").exists());
    }

    /// What an interrupted export of the same process id left does not stop the next one.
    #[test]
    fn a_name_that_is_taken_is_not_used() {
        let scratch = Scratch::new("taken");
        let output = scratch.0.join("out");
        let first = Staging::beside(&output).expect("a directory");
        let second = Staging::beside(&output).expect("another");
        assert_ne!(first.path, second.path);
    }
}
