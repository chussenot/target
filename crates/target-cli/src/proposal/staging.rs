//! Writing whole or not at all: files are written in a hidden directory beside their final place,
//! on the same filesystem, and take their name in one step.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process;

use crate::store::sync_parent;

/// The most names tried for the directory the files are written in: one is taken only when a
/// command of the same process id was interrupted.
const STAGING_NAMES: u32 = 100;

/// The filesystem refused an operation.
#[derive(Debug, thiserror::Error)]
#[error("{}: {source}", path.display())]
pub struct FileError {
    /// What was read or written.
    pub path: PathBuf,
    /// Why it failed.
    pub source: io::Error,
}

pub(super) fn file_error(path: &Path) -> impl FnOnce(io::Error) -> FileError {
    let path = path.to_path_buf();
    move |source| FileError { path, source }
}

/// The directory that holds `path`: the working directory for a bare name.
pub(super) fn parent_of(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

/// The directory the files are written in, removed with what it still holds at the end.
pub(super) struct Staging {
    path: PathBuf,
}

impl Staging {
    /// A new directory beside `output`, whose name says that it is not finished and which no
    /// reader of a proposals directory takes for a file of it.
    pub(super) fn beside(output: &Path) -> Result<Self, FileError> {
        let name = output.file_name().unwrap_or_default();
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
                Err(error) => return Err(file_error(&path)(error)),
            }
        }
    }

    /// Writes a new file of this directory, in directories made when missing, flushed to the
    /// disk. Gives where it is.
    pub(super) fn write(&self, name: &str, text: &str) -> Result<PathBuf, FileError> {
        let path = self.path.join(name);
        fs::create_dir_all(parent_of(&path)).map_err(file_error(&path))?;
        File::create_new(&path)
            .and_then(|mut file| {
                file.write_all(text.as_bytes())?;
                file.sync_all()
            })
            .map_err(file_error(&path))?;
        sync_parent(&path);
        Ok(path)
    }

    /// Takes the name of the final directory. The filesystem refuses it when a file appeared
    /// there in the meantime.
    pub(super) fn become_directory(self, output: &Path) -> Result<(), FileError> {
        fs::rename(&self.path, output).map_err(file_error(output))?;
        sync_parent(output);
        Ok(())
    }

    /// Writes one file and gives it the name `output`, without replacing what has that name. Says
    /// whether it took it.
    pub(super) fn become_file(self, output: &Path, text: &str) -> Result<bool, FileError> {
        let staged = self.write("file", text)?;
        // A hard link fails when the name is taken, where a rename would replace the file.
        match fs::hard_link(&staged, output) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
            // A filesystem without hard links.
            Err(_) if fs::symlink_metadata(output).is_err() => {
                fs::rename(&staged, output).map_err(file_error(output))?;
            }
            Err(_) => return Ok(false),
        }
        sync_parent(output);
        Ok(true)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        // Already gone when it became the output. Nothing is left to report another failure on.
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
        staging.write("README.md", "text").expect("written");
        // A file where the second one needs a directory.
        staging
            .write("README.md/b", "text")
            .expect_err("no such directory");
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
        staging.write("README.md", "text").expect("written");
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

    /// One file takes its name once, and nothing else is left beside it.
    #[test]
    fn a_file_never_replaces_another() {
        let scratch = Scratch::new("file");
        let output = scratch.0.join("out");
        let staging = Staging::beside(&output).expect("a directory");
        assert!(staging.become_file(&output, "first").expect("written"));
        let staging = Staging::beside(&output).expect("a directory");
        assert!(!staging.become_file(&output, "second").expect("refused"));
        assert_eq!(scratch.names(), ["out"]);
        assert_eq!(fs::read(&output).expect("kept"), b"first");
    }
}
