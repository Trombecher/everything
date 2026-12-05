use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

use everything::knowledge::Knowledge;
use memmap2::Mmap;

use crate::{
    StatementChange,
    format::{FileFormatApi, FileFormatApiContract, ParseError, RecoveredKnowledge},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not open the database file")]
    Open(#[source] io::Error),
    #[error("could not memory-map the database file")]
    Map(#[source] io::Error),
    #[error("could not read the database file")]
    Parse(#[from] ParseError),
    #[error("could not write the database file")]
    Write(#[source] io::Error),
    #[error("could not replace the database file with its compacted copy")]
    Rename(#[source] io::Error),
    #[error("the knowledge base is in use by another process")]
    Locked,
    #[error("could not lock the database file")]
    Lock(#[source] io::Error),
    #[error("the database file is no longer open after a failed compaction")]
    Unusable,
}

/// Describes the uncommitted tail that was discarded when a knowledge base was
/// loaded.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Recovery {
    /// The file offset at which the discarded range started.
    pub discarded_from: u64,
    /// The number of discarded bytes.
    pub discarded_bytes: u64,
}

/// Knowledge that is persisted in a file on disk.
///
/// The file is opened for reading and writing and stays open for the lifetime
/// of this value. The handle holds an advisory lock on the file, so no other
/// process or handle can use the same knowledge base at the same time. The file
/// is only memory-mapped while it is being read, so no mapping is kept around.
pub struct PersistentKnowledge {
    knowledge: Knowledge,
    /// The open file. It is `None` only if reopening it after a failed
    /// compaction failed; further writes then return [`Error::Unusable`].
    file: Option<File>,
    /// The file `knowledge` was loaded from and `file` refers to.
    path: PathBuf,
    /// The file offset just past the last committed byte, including the zero
    /// padding after the last commit record.
    committed_end: u64,
    /// The checksum of a legacy change log that is not yet covered by a commit
    /// record. The next [`Self::store`] writes it as an adoption commit.
    unframed_log_checksum: Option<[u8; 32]>,
    /// The tail that was discarded when this knowledge base was loaded.
    recovery: Option<Recovery>,
}

impl PersistentKnowledge {
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads the knowledge base stored at `path`.
    ///
    /// The file is opened and locked, memory-mapped, and read through the
    /// recovering file format API; the mapping is released as soon as the
    /// knowledge has been parsed. The file itself is kept open for
    /// [`Self::store`].
    ///
    /// If `create_if_missing` is `true` and the file does not exist or is empty,
    /// it is created containing an empty knowledge base and then loaded as
    /// usual. An uncommitted tail (for example after a crash) is discarded and
    /// the file is truncated to the last committed byte; see [`Self::recovery`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::Locked`] if another process or handle has the file open,
    /// [`Error::Open`] if the file cannot be opened or created, [`Error::Map`]
    /// if it cannot be memory-mapped, and [`Error::Parse`] if its contents are
    /// not a valid knowledge base file.
    pub fn load(path: impl AsRef<Path>, create_if_missing: bool) -> Result<Self, Error> {
        Self::_load(path.as_ref(), create_if_missing)
    }

    #[allow(clippy::used_underscore_items)] // `_load` is the non-generic variant on purpose.
    fn _load(path: &Path, create_if_missing: bool) -> Result<Self, Error> {
        let mut file = match Self::open_file(path) {
            Ok(file) => file,
            Err(Error::Open(source))
                if create_if_missing && source.kind() == io::ErrorKind::NotFound =>
            {
                Self::create_empty_file(path)?;
                Self::open_file(path)?
            }
            Err(error) => return Err(error),
        };

        if create_if_missing && file.metadata().map_err(Error::Open)?.len() == 0 {
            // An empty file is not a valid knowledge base. Remove and recreate
            // it while holding its lock, so a file locked by another process is
            // never removed.
            drop(file);
            fs::remove_file(path).map_err(Error::Open)?;
            Self::create_empty_file(path)?;
            file = Self::open_file(path)?;
        }

        // SAFETY: The mapping is only read from while this function runs and is
        // never handed out. Concurrent modification of the file by other
        // processes is prevented by the advisory lock held through `file`.
        let mapped = unsafe { Mmap::map(&file) }.map_err(Error::Map)?;

        let recovered = FileFormatApi::recover_knowledge(&mapped)?;

        // No mapping may be alive while the file is written to.
        drop(mapped);

        let RecoveredKnowledge {
            knowledge,
            committed_end,
            unframed_log_checksum,
            discarded,
            ..
        } = recovered;

        let recovery = discarded.map(|discarded| {
            // This is best effort: if the truncation fails, the next store
            // overwrites the discarded tail anyway.
            let _ = file.set_len(discarded.start);

            Recovery {
                discarded_from: discarded.start,
                discarded_bytes: discarded.end - discarded.start,
            }
        });

        Ok(Self {
            knowledge,
            file: Some(file),
            path: path.to_path_buf(),
            committed_end,
            unframed_log_checksum,
            recovery,
        })
    }

    /// Returns the knowledge held by this database.
    #[must_use]
    pub fn knowledge(&self) -> &Knowledge {
        &self.knowledge
    }

    /// Describes the uncommitted tail that was discarded when this database was
    /// loaded, if any.
    #[must_use]
    pub fn recovery(&self) -> Option<&Recovery> {
        self.recovery.as_ref()
    }

    /// Writes all knowledge into a new file and atomically replaces the database
    /// file with it.
    ///
    /// Rewriting from scratch compacts the file: the change log is dropped and
    /// only the current knowledge remains. The compacted content is written to
    /// `<path>.compacting` first, so `<path>` is only replaced once that file is
    /// complete. A leftover `<path>.compacting` is overwritten.
    ///
    /// After the rename, the parent directory is synced on Unix on a best-effort
    /// basis; a failure there does not fail the compaction.
    ///
    /// The old file handle is released before the new file is opened. If that
    /// reopen fails, the handle is left unusable and later calls to
    /// [`Self::store`] or [`Self::compact`] return [`Error::Unusable`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::Unusable`] if the handle was lost by an earlier failed
    /// compaction, [`Error::Open`] if the new file cannot be created or reopened,
    /// [`Error::Write`] if the knowledge cannot be written to it, and
    /// [`Error::Rename`] if it cannot be moved into place.
    pub fn compact(&mut self) -> Result<(), Error> {
        if self.file.is_none() {
            return Err(Error::Unusable);
        }

        let compacted_path = compacted_path(&self.path);

        let result = Self::write_new_file(&self.knowledge, &compacted_path, false)
            .and_then(|()| fs::rename(&compacted_path, &self.path).map_err(Error::Rename));

        if result.is_err() {
            // Never leave a half-written compacted file behind.
            let _ = fs::remove_file(&compacted_path);
        }

        result?;

        sync_parent_directory(&self.path);

        // The file handle still refers to the replaced file. Drop it before
        // reopening, so a failed reopen cannot leave a handle that writes into
        // the replaced file.
        self.file = None;

        let file = Self::open_file(&self.path)?;
        let length = file.metadata().map_err(Error::Open)?.len();

        self.file = Some(file);
        self.committed_end = length;
        self.unframed_log_checksum = None;

        Ok(())
    }

    /// Writes `changes` as one atomic, durable batch and applies them to
    /// [`Self::knowledge`].
    ///
    /// The batch is encoded into a vector first, then written at
    /// [`Self::committed_end`], synced to disk, and only then reflected in the
    /// in-memory knowledge. A partially written batch lies beyond
    /// `committed_end`, is ignored by the reader, and is overwritten by the next
    /// store. If there are no changes, nothing is written at all.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Unusable`] if the handle was lost by an earlier failed
    /// compaction, and [`Error::Write`] if the batch cannot be written or
    /// synced. In either case `committed_end`, the pending adoption checksum,
    /// and [`Self::knowledge`] are left unchanged.
    ///
    /// # Panics
    ///
    /// Panics if the encoded batch is larger than a `u64` can describe. That
    /// cannot happen for a `Vec<u8>` on any supported platform.
    pub fn store<'a>(
        &mut self,
        changes: impl Iterator<Item = StatementChange<'a>>,
    ) -> Result<(), Error> {
        // The changes are needed twice: once for encoding and once for updating
        // the in-memory knowledge after a successful write. They only hold
        // references, so collecting them is cheap.
        let changes = changes.collect::<Vec<_>>();

        if changes.is_empty() {
            return Ok(());
        }

        let file = self.file.as_mut().ok_or(Error::Unusable)?;

        let mut buffer = Vec::new();

        if let Some(checksum) = self.unframed_log_checksum {
            FileFormatApi::write_commit_record_for_checksum(checksum, &mut buffer);
        }

        FileFormatApi::pad_to_alignment(self.committed_end, &mut buffer);
        FileFormatApi::change_knowledge_incremental(
            changes.iter().cloned(),
            self.committed_end,
            &mut buffer,
        );

        file.seek(SeekFrom::Start(self.committed_end))
            .map_err(Error::Write)?;
        file.write_all(&buffer).map_err(Error::Write)?;
        file.sync_data().map_err(Error::Write)?;

        let new_committed_end =
            self.committed_end + u64::try_from(buffer.len()).expect("the buffer fits in a u64");
        let file_length = file.metadata().map_err(Error::Write)?.len();

        if file_length > new_committed_end {
            file.set_len(new_committed_end).map_err(Error::Write)?;
        }

        self.committed_end = new_committed_end;
        self.unframed_log_checksum = None;

        for change in changes {
            match change {
                StatementChange::Add(statement) => {
                    self.knowledge.add_statement(statement.clone());
                }
                StatementChange::Remove(statement) => {
                    self.knowledge.remove_statement(statement);
                }
            }
        }

        Ok(())
    }

    fn open_file(path: &Path) -> Result<File, Error> {
        // On Windows this opens with the standard library's default sharing
        // mode, which includes `FILE_SHARE_DELETE`. That is what allows the
        // file to be replaced by `compact` while the handle is open.
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(Error::Open)?;

        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(TryLockError::WouldBlock) => Err(Error::Locked),
            Err(TryLockError::Error(source)) => Err(Error::Lock(source)),
        }
    }

    /// Creates `path` containing an empty knowledge base.
    fn create_empty_file(path: &Path) -> Result<(), Error> {
        match Self::write_new_file(&Knowledge::empty(), path, true) {
            // Another writer created the file between the failed open and this
            // call. Whatever it contains is loaded instead.
            Err(Error::Open(source)) if source.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            result => result,
        }
    }

    fn write_new_file(knowledge: &Knowledge, path: &Path, create_new: bool) -> Result<(), Error> {
        let mut encoded = Vec::new();
        FileFormatApi::write_knowledge(knowledge, &mut encoded);

        let mut options = OpenOptions::new();
        options.write(true);

        if create_new {
            options.create_new(true);
        } else {
            options.create(true).truncate(true);
        }

        let mut file = options.open(path).map_err(Error::Open)?;

        file.write_all(&encoded).map_err(Error::Write)?;

        // Make sure the content reaches the disk before the file is renamed into
        // place or opened for reading.
        file.sync_all().map_err(Error::Write)
    }
}

/// Syncs the directory that contains `path` on Unix, so that a rename is
/// durable. This is best effort.
#[cfg(unix)]
fn sync_parent_directory(path: &Path) {
    let Some(parent) = path.parent() else {
        return;
    };
    let Ok(directory) = File::open(parent) else {
        return;
    };
    let _ = directory.sync_all();
}

/// Syncing a directory is a Unix concept; this is a no-op elsewhere.
#[cfg(not(unix))]
fn sync_parent_directory(_path: &Path) {}

fn compacted_path(path: &Path) -> PathBuf {
    let mut compacted = path.as_os_str().to_os_string();
    compacted.push(".compacting");
    PathBuf::from(compacted)
}

#[cfg(test)]
mod tests;
