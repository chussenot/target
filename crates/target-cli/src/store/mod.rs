//! The snapshot store: one data directory of immutable, content-addressed snapshot files
//! (`docs/explanation/decisions/0005-snapshot-files.md`, spec `snapshot-management`).
//!
//! Everything the tool writes lives under the data directory:
//!
//! | Path | Holds |
//! |---|---|
//! | `snapshots/<id>.json` | one snapshot, written once and never again |
//! | `last-seen/<id>` | the time of the most recent ingest that produced that id |
//! | `latest` | the id produced by the most recent successful ingest |
//! | `serving` | the id a running service is serving, while it serves one |
//! | `tmp/` | files being written; nothing in it is a snapshot |
//!
//! A file appears under its final name only when it is complete: it is written and flushed
//! in `tmp/`, then linked or renamed into place, which the filesystem does in one step. A
//! write that is interrupted leaves a file in `tmp/` at most, and no listing or selection
//! looks there.
//!
//! A snapshot holds the whole catalog (`docs/explanation/architecture.md` §8). On Unix every directory
//! the store creates, the data directory included, has the mode `0700`, and every file it
//! writes `0600`, less what the umask of the process takes away: readable by their owner
//! only. A data directory that already exists keeps the mode it has, and so does what an
//! earlier version wrote in it. On other systems the defaults of the system apply.
//!
//! An ingest stores the snapshot, then records its last-seen time, then moves `latest`, then
//! applies retention. Readers take no lock: each step leaves the directory in a state they
//! can read. The store assumes one ingest at a time per data directory
//! (`docs/explanation/architecture.md` §9).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use target_core::TOOL_VERSION;
use target_core::model::{Content, Meta, ModelError, Snapshot, SnapshotId};

mod time;

/// Creates `path` and the directories above it that are missing, each for its owner only
/// on Unix (`0700`). A directory that exists is left as it is.
fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

/// Creates the file `path`, which must not exist, for writing, for its owner only on Unix
/// (`0600`). A link or a rename to its final name keeps that mode.
fn create_private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

pub use time::{Clock, FixedClock, SystemClock, Timestamp, TimestampError};

/// How many snapshots retention keeps when nothing else is configured.
pub const DEFAULT_RETENTION: usize = 30;

/// The data directory when neither the flag nor the environment names one, relative to the
/// working directory.
pub const DEFAULT_DATA_DIR: &str = "data";

/// The environment variable that names the data directory.
pub const DATA_DIR_ENV: &str = "TARGET_DATA_DIR";

/// The value of `--snapshot` that selects the target of the latest pointer.
pub const LATEST: &str = "latest";

const SNAPSHOTS_DIR: &str = "snapshots";
const LAST_SEEN_DIR: &str = "last-seen";
const TMP_DIR: &str = "tmp";
const LATEST_FILE: &str = "latest";
const SERVING_FILE: &str = "serving";
const SNAPSHOT_EXTENSION: &str = ".json";

/// The data directory to use: the value of `--data-dir` when given, else the value of
/// [`DATA_DIR_ENV`] when it is set and not empty, else [`DEFAULT_DATA_DIR`].
///
/// The caller reads the flag and the environment; this function only decides between them.
#[must_use]
pub fn resolve_data_dir(flag: Option<&Path>, environment: Option<&OsStr>) -> PathBuf {
    match (flag, environment) {
        (Some(flag), _) => flag.to_path_buf(),
        (None, Some(environment)) if !environment.is_empty() => PathBuf::from(environment),
        (None, _) => PathBuf::from(DEFAULT_DATA_DIR),
    }
}

/// Why the store could not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// A file or directory of the data directory could not be written.
    #[error("the data directory `{}` cannot be written: `{}`: {source}", data_dir.display(), path.display())]
    Write {
        /// The data directory.
        data_dir: PathBuf,
        /// The path the write failed on.
        path: PathBuf,
        /// What the operating system said.
        source: io::Error,
    },
    /// A file or directory could not be read.
    #[error("`{}` cannot be read: {source}", path.display())]
    Read {
        /// The path the read failed on.
        path: PathBuf,
        /// What the operating system said.
        source: io::Error,
    },
    /// The value given to select a snapshot matches none.
    #[error("no snapshot matches `{value}`")]
    UnknownSnapshot {
        /// The value, as it was given.
        value: String,
    },
    /// `latest` was asked of a data directory in which nothing was ingested.
    #[error("no snapshot matches `latest`: nothing was ingested into the data directory `{}`", data_dir.display())]
    NoLatest {
        /// The data directory.
        data_dir: PathBuf,
    },
    /// A file that should hold a snapshot does not parse as one.
    #[error("`{}` is not a snapshot file: {source}", path.display())]
    NotASnapshot {
        /// The file.
        path: PathBuf,
        /// What the parser said.
        source: serde_json::Error,
    },
    /// A snapshot file whose content does not give the id it carries: it was changed after
    /// it was written.
    #[error("the snapshot file `{}` was modified after it was written: {source}", path.display())]
    Tampered {
        /// The file.
        path: PathBuf,
        /// The id the file carries and the one its content gives.
        source: ModelError,
    },
    /// A snapshot file stored under one id holds the snapshot of another.
    #[error("the snapshot file `{}` holds the snapshot {found}, not {expected}", path.display())]
    MisplacedSnapshot {
        /// The file.
        path: PathBuf,
        /// The id the file is stored under.
        expected: SnapshotId,
        /// The id of the snapshot it holds.
        found: SnapshotId,
    },
    /// A pointer or last-seen record does not hold what the store writes there.
    #[error("`{}` is not a record of this store: it holds `{found}`", path.display())]
    BadRecord {
        /// The file.
        path: PathBuf,
        /// What it holds.
        found: String,
    },
    /// The ingested content is not a valid canonical model.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// The snapshot could not be serialized.
    #[error("the snapshot {id} cannot be serialized: {source}")]
    Serialize {
        /// The id of the snapshot.
        id: SnapshotId,
        /// What the serializer said.
        source: serde_json::Error,
    },
}

/// Which snapshot a command reads: the value of `--snapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Selector {
    /// The target of the latest pointer. The default.
    #[default]
    Latest,
    /// The snapshot stored under this id.
    Id(SnapshotId),
    /// A snapshot file, in the data directory or anywhere else.
    Path(PathBuf),
}

impl Selector {
    /// Reads a `--snapshot` value: the word `latest`, a full id (64 lower-case hexadecimal
    /// characters), or else a path. A file whose name looks like an id is selected by
    /// writing it as a path, `./<name>`.
    #[must_use]
    pub fn parse(value: &str) -> Self {
        if value == LATEST {
            Self::Latest
        } else if let Ok(id) = value.parse::<SnapshotId>() {
            Self::Id(id)
        } else {
            Self::Path(PathBuf::from(value))
        }
    }
}

impl fmt::Display for Selector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Latest => f.write_str(LATEST),
            Self::Id(id) => write!(f, "{id}"),
            Self::Path(path) => write!(f, "{}", path.display()),
        }
    }
}

/// Where and how the ingested entities were read: the part of a snapshot's metadata the
/// ingest knows. The store adds the time and the tool version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The catalog URL, or `file` for file input.
    pub catalog_url: String,
    /// The entity kinds the ingest read in full.
    pub kinds_ingested: Vec<String>,
    /// Whether the catalog was seen to change during the ingest.
    pub drift: bool,
}

/// What an ingest did to the store.
#[derive(Debug)]
pub struct Ingested {
    /// The id of the ingested content, now the target of the latest pointer.
    pub id: SnapshotId,
    /// Whether a snapshot file was written. False when the id was already stored: that file
    /// was left as it was.
    pub created: bool,
    /// The time of this ingest, recorded as the last-seen time of the id.
    pub last_seen: Timestamp,
    /// The ids retention deleted, sorted; or why retention could not finish. The snapshot is
    /// stored and is the latest either way.
    pub retention: Result<Vec<SnapshotId>, StoreError>,
}

/// A snapshot read for a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selected {
    /// The snapshot. Its id was checked against its content.
    pub snapshot: Snapshot,
    /// The time of the most recent ingest that produced it. `None` for a snapshot read from
    /// a path outside a store: no store recorded it.
    pub last_seen: Option<Timestamp>,
}

/// One line of the snapshot listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListEntry {
    /// The snapshot id.
    pub id: SnapshotId,
    /// When the content was first ingested, as the snapshot file records it.
    pub first_ingested: String,
    /// The time of the most recent ingest that produced this id.
    pub last_seen: Timestamp,
    /// The version of the tool that made the snapshot.
    pub tool_version: String,
    /// The number of nodes.
    pub nodes: usize,
    /// The number of edges.
    pub edges: usize,
    /// Whether drift was recorded during the ingest that made the snapshot.
    pub drift: bool,
    /// Whether this is the target of the latest pointer.
    pub latest: bool,
}

/// Distinguishes the temporary files of one process from each other.
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// The snapshot store of one data directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotStore {
    data_dir: PathBuf,
    retention: usize,
}

impl SnapshotStore {
    /// The store of `data_dir`, with [`DEFAULT_RETENTION`]. Nothing is read or created: the
    /// directory is made by the first ingest.
    #[must_use]
    pub fn open(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            retention: DEFAULT_RETENTION,
        }
    }

    /// The same store keeping the newest `retention` snapshots after each ingest.
    #[must_use]
    pub fn with_retention(mut self, retention: usize) -> Self {
        self.retention = retention;
        self
    }

    /// The data directory.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// How many snapshots retention keeps, pinned ones aside.
    #[must_use]
    pub const fn retention(&self) -> usize {
        self.retention
    }

    /// The file a snapshot of this id is stored in.
    #[must_use]
    pub fn snapshot_path(&self, id: &SnapshotId) -> PathBuf {
        self.data_dir
            .join(SNAPSHOTS_DIR)
            .join(format!("{id}{SNAPSHOT_EXTENSION}"))
    }

    fn last_seen_path(&self, id: &SnapshotId) -> PathBuf {
        self.data_dir.join(LAST_SEEN_DIR).join(id.as_str())
    }

    fn write_error(&self, path: &Path, source: io::Error) -> StoreError {
        StoreError::Write {
            data_dir: self.data_dir.clone(),
            path: path.to_path_buf(),
            source,
        }
    }

    // -----------------------------------------------------------------------------------
    // Writing
    // -----------------------------------------------------------------------------------

    /// Stores the result of one successful ingest, read at the time `clock` tells.
    ///
    /// When the id of `content` is not stored yet, the snapshot is written with that time as
    /// its first-ingested time. When it is, the stored file is left byte for byte as it was,
    /// `raw` and `origin` are dropped, and only the last-seen time of the id moves. Then the
    /// latest pointer is set to the id, and retention runs.
    ///
    /// # Errors
    ///
    /// [`StoreError::Model`] when `content` is not a valid canonical model, and
    /// [`StoreError::Write`], naming the data directory, when it cannot be created or
    /// written. On an error the latest pointer is where it was and no snapshot was added.
    pub fn ingest(
        &self,
        content: Content,
        raw: BTreeMap<String, serde_json::Value>,
        origin: Origin,
        clock: &dyn Clock,
    ) -> Result<Ingested, StoreError> {
        let now = clock.now();
        let meta = Meta {
            catalog_url: origin.catalog_url,
            ingested_at: now.to_string(),
            tool_version: TOOL_VERSION.to_owned(),
            kinds_ingested: origin.kinds_ingested,
            drift: origin.drift,
        };
        let snapshot = Snapshot::new(content, raw, meta)?;
        let id = snapshot.id.clone();

        for dir in [SNAPSHOTS_DIR, LAST_SEEN_DIR, TMP_DIR] {
            let dir = self.data_dir.join(dir);
            create_private_dir(&dir).map_err(|source| self.write_error(&dir, source))?;
        }

        let created = self.store_snapshot(&snapshot)?;
        let recorded = self
            .replace(&self.last_seen_path(&id), &now.to_string())
            .and_then(|()| self.replace(&self.data_dir.join(LATEST_FILE), id.as_str()));
        if let Err(error) = recorded {
            if created {
                // The ingest failed: leave no snapshot it added. Best effort, the error that
                // is reported is the one that made it fail.
                let _ = fs::remove_file(self.snapshot_path(&id));
                let _ = fs::remove_file(self.last_seen_path(&id));
            }
            return Err(error);
        }

        Ok(Ingested {
            id,
            created,
            last_seen: now,
            retention: self.apply_retention(),
        })
    }

    /// Records which snapshot a running service is serving, or that it serves none any more.
    /// Retention never deletes that snapshot, whichever process runs the ingest.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the data directory cannot be written.
    pub fn set_serving(&self, id: Option<&SnapshotId>) -> Result<(), StoreError> {
        let path = self.data_dir.join(SERVING_FILE);
        match id {
            Some(id) => {
                let tmp = self.data_dir.join(TMP_DIR);
                create_private_dir(&tmp).map_err(|source| self.write_error(&tmp, source))?;
                self.replace(&path, id.as_str())
            }
            None => match fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(source) => Err(self.write_error(&path, source)),
            },
        }
    }

    /// Writes `bytes` to a new file of `tmp/` and flushes it to disk. The file is nothing
    /// to any reader until [`Self::publish`] or [`Self::replace`] gives it its name.
    fn stage(&self, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        let tmp = self.data_dir.join(TMP_DIR);
        loop {
            let serial = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = tmp.join(format!("{}-{serial}", process::id()));
            let mut file = match create_private_file(&path) {
                Ok(file) => file,
                // Left by an earlier process of the same pid: take the next name.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(source) => return Err(self.write_error(&path, source)),
            };
            file.write_all(bytes)
                .and_then(|()| file.sync_all())
                .map_err(|source| self.write_error(&path, source))?;
            return Ok(path);
        }
    }

    /// Writes the snapshot under its id unless a file is already there. Says whether it
    /// wrote one.
    fn store_snapshot(&self, snapshot: &Snapshot) -> Result<bool, StoreError> {
        let path = self.snapshot_path(&snapshot.id);
        if path.exists() {
            return Ok(false);
        }
        let mut bytes = serde_json::to_vec(snapshot).map_err(|source| StoreError::Serialize {
            id: snapshot.id.clone(),
            source,
        })?;
        bytes.push(b'\n');
        let staged = self.stage(&bytes)?;
        self.publish(&staged, &path)
    }

    /// Gives a staged snapshot its final name, in one step, without replacing a file that is
    /// already there. Says whether the staged file took the name.
    fn publish(&self, staged: &Path, path: &Path) -> Result<bool, StoreError> {
        // A hard link fails when the name is taken, where a rename would replace the file.
        let created = match fs::hard_link(staged, path) {
            Ok(()) => true,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => false,
            // A filesystem without hard links: rename, which is atomic too.
            Err(_) => {
                fs::rename(staged, path).map_err(|source| self.write_error(path, source))?;
                sync_parent(path);
                return Ok(true);
            }
        };
        fs::remove_file(staged).map_err(|source| self.write_error(staged, source))?;
        sync_parent(path);
        Ok(created)
    }

    /// Replaces the one-line record at `path` by `line`, in one step.
    fn replace(&self, path: &Path, line: &str) -> Result<(), StoreError> {
        let staged = self.stage(format!("{line}\n").as_bytes())?;
        fs::rename(&staged, path).map_err(|source| {
            let _ = fs::remove_file(&staged);
            self.write_error(path, source)
        })?;
        sync_parent(path);
        Ok(())
    }

    /// Deletes every snapshot that is neither among the newest [`Self::retention`] by
    /// last-seen time, ties by id, nor pinned, with its last-seen record. Pinned are the
    /// target of the latest pointer and the snapshot a service is serving. Returns the
    /// deleted ids, sorted.
    fn apply_retention(&self) -> Result<Vec<SnapshotId>, StoreError> {
        let ids = self.ids()?;
        let mut newest_first = Vec::with_capacity(ids.len());
        for id in &ids {
            newest_first.push((self.last_seen(id)?, id.clone()));
        }
        newest_first.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut pinned = BTreeSet::new();
        pinned.extend(self.latest()?);
        pinned.extend(self.serving()?);

        let mut removed = Vec::new();
        for (_, id) in newest_first.into_iter().skip(self.retention) {
            if pinned.contains(&id) {
                continue;
            }
            let path = self.snapshot_path(&id);
            fs::remove_file(&path).map_err(|source| self.write_error(&path, source))?;
            removed.push(id);
        }
        removed.sort_unstable();

        // A last-seen record without a snapshot: of a snapshot just deleted, or left by a
        // deletion that was interrupted.
        let kept: BTreeSet<&SnapshotId> = ids.iter().filter(|id| !removed.contains(id)).collect();
        let last_seen_dir = self.data_dir.join(LAST_SEEN_DIR);
        for name in file_names(&last_seen_dir)? {
            if let Ok(id) = name.parse::<SnapshotId>()
                && !kept.contains(&id)
            {
                let path = last_seen_dir.join(name);
                fs::remove_file(&path).map_err(|source| self.write_error(&path, source))?;
            }
        }
        Ok(removed)
    }

    // -----------------------------------------------------------------------------------
    // Reading
    // -----------------------------------------------------------------------------------

    /// The id the latest pointer names, or `None` when nothing was ingested yet.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] and [`StoreError::BadRecord`] when the pointer cannot be read.
    pub fn latest(&self) -> Result<Option<SnapshotId>, StoreError> {
        read_record(&self.data_dir.join(LATEST_FILE))
    }

    /// The id a running service recorded as the one it serves, if any.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] and [`StoreError::BadRecord`] when the record cannot be read.
    pub fn serving(&self) -> Result<Option<SnapshotId>, StoreError> {
        read_record(&self.data_dir.join(SERVING_FILE))
    }

    /// The ids of the stored snapshots, sorted. Only complete snapshot files count: a file
    /// of `snapshots/` whose name is not `<id>.json` is not one, and `tmp/` is not read.
    fn ids(&self) -> Result<Vec<SnapshotId>, StoreError> {
        let mut ids: Vec<SnapshotId> = file_names(&self.data_dir.join(SNAPSHOTS_DIR))?
            .iter()
            .filter_map(|name| name.strip_suffix(SNAPSHOT_EXTENSION)?.parse().ok())
            .collect();
        ids.sort_unstable();
        Ok(ids)
    }

    /// The last-seen time of a stored id. An id without a record, which an ingest
    /// interrupted between its snapshot and its record leaves, was last seen when it was
    /// first ingested.
    fn last_seen(&self, id: &SnapshotId) -> Result<Timestamp, StoreError> {
        if let Some(last_seen) = read_record(&self.last_seen_path(id))? {
            return Ok(last_seen);
        }
        let path = self.snapshot_path(id);
        let snapshot = read_snapshot(&path)?;
        first_ingested(&path, &snapshot)
    }

    /// The snapshot stored under `id`, or `None` when there is none.
    fn stored(&self, id: &SnapshotId) -> Result<Option<Selected>, StoreError> {
        let path = self.snapshot_path(id);
        let snapshot = match read_snapshot(&path) {
            Ok(snapshot) => snapshot,
            Err(StoreError::Read { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        if snapshot.id != *id {
            return Err(StoreError::MisplacedSnapshot {
                path,
                expected: id.clone(),
                found: snapshot.id,
            });
        }
        let last_seen = match read_record(&self.last_seen_path(id))? {
            Some(last_seen) => last_seen,
            None => first_ingested(&path, &snapshot)?,
        };
        Ok(Some(Selected {
            snapshot,
            last_seen: Some(last_seen),
        }))
    }

    /// Reads the snapshot `selector` names and checks its id against its content.
    ///
    /// # Errors
    ///
    /// [`StoreError::UnknownSnapshot`], naming the value, when no snapshot matches it;
    /// [`StoreError::NoLatest`] for `latest` when nothing was ingested;
    /// [`StoreError::NotASnapshot`], [`StoreError::Tampered`] and
    /// [`StoreError::MisplacedSnapshot`] when the file is not the snapshot it should be.
    pub fn select(&self, selector: &Selector) -> Result<Selected, StoreError> {
        let unknown = || StoreError::UnknownSnapshot {
            value: selector.to_string(),
        };
        match selector {
            Selector::Latest => {
                let id = self.latest()?.ok_or_else(|| StoreError::NoLatest {
                    data_dir: self.data_dir.clone(),
                })?;
                self.stored(&id)?.ok_or_else(unknown)
            }
            Selector::Id(id) => self.stored(id)?.ok_or_else(unknown),
            Selector::Path(path) => match read_snapshot(path) {
                Ok(snapshot) => Ok(Selected {
                    snapshot,
                    last_seen: None,
                }),
                Err(StoreError::Read { source, .. })
                    if source.kind() == io::ErrorKind::NotFound =>
                {
                    Err(unknown())
                }
                Err(error) => Err(error),
            },
        }
    }

    /// The stored snapshots, ordered by last-seen time, newest first, ties by id. A data
    /// directory that does not exist lists nothing.
    ///
    /// # Errors
    ///
    /// As [`Self::select`] for each stored snapshot: a file that is not the snapshot it
    /// should be fails the listing rather than being left out of it.
    pub fn list(&self) -> Result<Vec<ListEntry>, StoreError> {
        let latest = self.latest()?;
        let mut entries = Vec::new();
        for id in self.ids()? {
            // Deleted by retention between the directory read and this one: not listed.
            let Some(selected) = self.stored(&id)? else {
                continue;
            };
            let Selected {
                snapshot,
                last_seen: Some(last_seen),
            } = selected
            else {
                continue;
            };
            entries.push(ListEntry {
                latest: latest.as_ref() == Some(&id),
                id,
                first_ingested: snapshot.meta.ingested_at,
                last_seen,
                tool_version: snapshot.meta.tool_version,
                nodes: snapshot.content.nodes.len(),
                edges: snapshot.content.edges.len(),
                drift: snapshot.meta.drift,
            });
        }
        entries
            .sort_unstable_by(|a, b| b.last_seen.cmp(&a.last_seen).then_with(|| a.id.cmp(&b.id)));
        Ok(entries)
    }
}

/// Flushes the directory entry of `path`, so that a new name survives a power cut. Best
/// effort: not every platform lets a directory be opened and flushed, and the file is
/// complete and in place either way.
pub(crate) fn sync_parent(path: &Path) {
    if let Some(parent) = path.parent()
        && let Ok(dir) = File::open(parent)
    {
        let _ = dir.sync_all();
    }
}

/// The names of the entries of `dir` that are valid UTF-8. A directory that does not exist
/// has none.
fn file_names(dir: &Path) -> Result<Vec<String>, StoreError> {
    let read_error = |source| StoreError::Read {
        path: dir.to_path_buf(),
        source,
    };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(read_error(source)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(read_error)?;
        if let Ok(name) = entry.file_name().into_string() {
            names.push(name);
        }
    }
    Ok(names)
}

/// Reads a one-line record: an id or a time. A file that does not exist is no record.
fn read_record<T: std::str::FromStr>(path: &Path) -> Result<Option<T>, StoreError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(StoreError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let line = text.strip_suffix('\n').unwrap_or(&text);
    line.parse().map(Some).map_err(|_| StoreError::BadRecord {
        path: path.to_path_buf(),
        found: line.to_owned(),
    })
}

/// Reads a snapshot file and checks that its content gives the id it carries.
fn read_snapshot(path: &Path) -> Result<Snapshot, StoreError> {
    let bytes = fs::read(path).map_err(|source| StoreError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let snapshot: Snapshot =
        serde_json::from_slice(&bytes).map_err(|source| StoreError::NotASnapshot {
            path: path.to_path_buf(),
            source,
        })?;
    snapshot
        .verify_id()
        .map_err(|source| StoreError::Tampered {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(snapshot)
}

/// The first-ingested time of a stored snapshot, as a time.
fn first_ingested(path: &Path, snapshot: &Snapshot) -> Result<Timestamp, StoreError> {
    snapshot
        .meta
        .ingested_at
        .parse()
        .map_err(|_| StoreError::BadRecord {
            path: path.to_path_buf(),
            found: snapshot.meta.ingested_at.clone(),
        })
}

#[cfg(test)]
mod tests;
