use std::{
    ffi::OsString,
    fmt::{self, Write as _},
    fs::{self, DirEntry, File, OpenOptions},
    io::{self, Read, Write},
    path::{self, Path, PathBuf},
    str::FromStr,
    time::SystemTime,
};

use fallible_iterator::{FallibleIterator, IteratorExt};
use rand::Rng;

use crate::conversion::{lower_ascii_hex_value, os_str_blob_id, os_str_is_hash_directory};

/// The error returned when removing a blob fails.
#[derive(Debug, thiserror::Error)]
pub enum RemoveBlobError {
    #[error("failed to remove blob: {0}")]
    Io(#[from] io::Error),
}

/// How [`BlobStore::remove_blob`] disposes of a removed blob.
#[derive(Copy, Clone)]
pub enum RemoveBlobMode<'a> {
    /// Delete the blob file.
    DeletePermanently,

    /// Move the blob file to the given path, creating missing parent
    /// directories.
    MoveTo(&'a Path),
}

/// The error returned when parsing a [`BlobId`] from a string fails.
///
/// A valid blob id is exactly 64 lowercase hexadecimal characters: `0`–`9` and
/// `a`–`f`. Anything else — uppercase letters, a different length, prefixes,
/// or surrounding whitespace — is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("invalid blob id: expected exactly 64 lowercase hexadecimal characters")]
pub struct InvalidBlobId {
    _private: (),
}

impl InvalidBlobId {
    const fn new() -> Self {
        Self { _private: () }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlobId(pub [u8; Self::LENGTH]);

impl fmt::Display for BlobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }

        Ok(())
    }
}

impl fmt::Debug for BlobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for BlobId {
    type Err = InvalidBlobId;

    fn from_str(string: &str) -> Result<Self, Self::Err> {
        let bytes = string.as_bytes();

        if bytes.len() != Self::LENGTH * 2 {
            return Err(InvalidBlobId::new());
        }

        let mut id = [0_u8; Self::LENGTH];

        for (index, pair) in bytes.as_chunks::<2>().0.iter().enumerate() {
            let high = lower_ascii_hex_value(pair[0]).ok_or_else(InvalidBlobId::new)?;
            let low = lower_ascii_hex_value(pair[1]).ok_or_else(InvalidBlobId::new)?;
            id[index] = (high << 4) | low;
        }

        Ok(Self(id))
    }
}

impl BlobId {
    pub const LENGTH: usize = blake3::OUT_LEN;

    #[must_use]
    pub fn primary_index(self) -> u8 {
        self.0[0]
    }

    #[must_use]
    pub fn secondary_index(self) -> u8 {
        self.0[1]
    }

    #[must_use]
    fn path_parent(self, root: &Path) -> OsString {
        let mut path = OsString::from(root);

        write!(
            path,
            "{}{:02x}{}{:02x}{}",
            path::MAIN_SEPARATOR,
            self.primary_index(),
            path::MAIN_SEPARATOR,
            self.secondary_index(),
            path::MAIN_SEPARATOR
        )
        .unwrap();

        path
    }

    pub fn write_file_name(self, path: &mut OsString) {
        for byte in self.0 {
            write!(path, "{byte:02x}").unwrap();
        }
    }

    #[must_use]
    pub fn path(self, root: &Path) -> PathBuf {
        let mut parent = self.path_parent(root);
        self.write_file_name(&mut parent);
        PathBuf::from(parent)
    }

    fn path_and_create_directories(self, root: &Path) -> Result<PathBuf, io::Error> {
        let mut parent_directory = self.path_parent(root);

        // Make sure that all dirs are there.
        fs::create_dir_all(&parent_directory)?;

        self.write_file_name(&mut parent_directory);

        Ok(PathBuf::from(parent_directory))
    }
}

/// A content-addressed store of blobs below a root directory.
///
/// Blobs are named by the lowercase hexadecimal BLAKE3 hash of their content
/// and live in two levels of prefix directories below the root. Files that are
/// still being written live in the `.tmp` directory below the root.
#[derive(Clone)]
pub struct BlobStore {
    root: PathBuf,
}

const BUFFER_SIZE_IN_BYTES: usize = 1024 * 1024;

/// A file in `.tmp/` that is deleted when dropped.
///
/// The guard removes the file on every error path. After the file has been
/// renamed into the store the removal fails with a "not found" error, which is
/// ignored.
struct TemporaryFile {
    path: PathBuf,
}

impl TemporaryFile {
    fn create(root: &Path) -> Result<(Self, File), io::Error> {
        let directory = root.join(BlobStore::TEMPORARY_PATH);
        fs::create_dir_all(&directory)?;

        loop {
            let path = directory.join(rand::rng().next_u64().to_string());

            match OpenOptions::new().append(true).create_new(true).open(&path) {
                Ok(file) => return Ok((Self { path }, file)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Iterates over all prefix sub-directories in the given directory path.
fn prefix_directories(
    path: &Path,
) -> Result<impl FallibleIterator<Item = (DirEntry, u8), Error = io::Error> + use<>, io::Error> {
    Ok(fs::read_dir(path)?
        .transpose_into_fallible()
        .filter_map(|child| {
            Ok(child
                .file_type()?
                .is_dir()
                .then(|| child.path().file_name().and_then(os_str_is_hash_directory))
                .flatten()
                .map(|index| (child, index)))
        }))
}

impl BlobStore {
    const TEMPORARY_PATH: &'static str = ".tmp";

    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Returns an iterator over the ids of all stored blobs.
    ///
    /// The iterator walks the same two-level layout as [`Self::blobs_stored`].
    /// Temporary files (`.tmp`) and files whose names are not 64 lowercase
    /// hexadecimal characters matching their directory prefixes are skipped.
    /// The order is unspecified.
    ///
    /// # Errors
    ///
    /// On IO. The root directory is read eagerly, so a missing store directory
    /// returns a [`io::ErrorKind::NotFound`] error immediately. Errors while
    /// descending into sub-directories are yielded by the iterator.
    pub fn blob_ids(
        &self,
    ) -> Result<impl FallibleIterator<Item = BlobId, Error = io::Error>, io::Error> {
        Ok(self.blob_files()?.map(|(_, id)| Ok(id)))
    }

    /// Returns the number of bytes occupied by all stored blobs.
    ///
    /// Temporary files and files that do not match the blob file name pattern
    /// are not counted. The sum saturates at [`u64::MAX`].
    ///
    /// # Errors
    ///
    /// On IO. A missing store directory returns [`io::ErrorKind::NotFound`].
    pub fn bytes_stored(&self) -> Result<u64, io::Error> {
        self.blob_files()?.fold(0_u64, |total, (entry, _)| {
            Ok(total.saturating_add(entry.metadata()?.len()))
        })
    }

    /// Returns the number of blobs saved.
    ///
    /// Temporary files and files that do not match the blob file name pattern
    /// are not counted.
    ///
    /// # Errors
    ///
    /// On IO. A missing store directory returns [`io::ErrorKind::NotFound`].
    pub fn blobs_stored(&self) -> Result<u64, io::Error> {
        self.blob_ids()?
            .fold(0_u64, |count, _| Ok(count.saturating_add(1)))
    }

    /// Iterates over all stored blobs, yielding each directory entry together
    /// with the id parsed from its file name.
    ///
    /// The walk descends the two prefix directory levels below the root and
    /// skips everything that does not look like a stored blob: `.tmp`, files in
    /// the root, directories, malformed names and names that do not match their
    /// directory prefixes.
    fn blob_files(
        &self,
    ) -> Result<impl FallibleIterator<Item = (DirEntry, BlobId), Error = io::Error>, io::Error>
    {
        Ok(
            prefix_directories(&self.root)?.flat_map(|(level_1, prefix_1)| {
                Ok(
                    prefix_directories(&level_1.path())?.flat_map(move |(level_2, prefix_2)| {
                        Ok(fs::read_dir(level_2.path())?
                            .transpose_into_fallible()
                            .filter_map(move |entry| {
                                if !entry.file_type()?.is_file() {
                                    return Ok(None);
                                }

                                Ok(entry
                                    .path()
                                    .file_name()
                                    .and_then(|name| os_str_blob_id(name, prefix_1, prefix_2))
                                    .map(|id| (entry, id)))
                            }))
                    }),
                )
            }),
        )
    }

    /// Removes a blob from the store by either
    ///
    /// - deleting it from disk, or
    /// - moving it out of the store into a file.
    ///
    /// Trashing a blob is the caller's concern.
    ///
    /// # Errors
    ///
    /// On IO.
    pub fn remove_blob(
        &self,
        blob_id: BlobId,
        mode: RemoveBlobMode,
    ) -> Result<(), RemoveBlobError> {
        let blob_path = blob_id.path(&self.root);

        match mode {
            RemoveBlobMode::DeletePermanently => fs::remove_file(blob_path).map_err(Into::into),
            RemoveBlobMode::MoveTo(path) => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }

                match fs::rename(&blob_path, path) {
                    Ok(()) => Ok(()),
                    // A move across filesystems needs a copy and a removal.
                    Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                        fs::copy(&blob_path, path)?;
                        fs::remove_file(&blob_path)?;

                        Ok(())
                    }
                    Err(error) => Err(error.into()),
                }
            }
        }
    }

    /// Copies a blob to `destination`, creating missing parent directories.
    ///
    /// The blob stays in the store.
    ///
    /// # Errors
    ///
    /// On IO, for example [`io::ErrorKind::NotFound`] when the blob does not
    /// exist.
    pub fn copy_to(&self, blob_id: BlobId, destination: &Path) -> Result<(), io::Error> {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::copy(blob_id.path(&self.root), destination)?;

        Ok(())
    }

    /// Moves the file at the given path into the blob store.
    ///
    /// The file is removed from its original location. If the blob already
    /// exists, the source file is deleted and the existing blob is kept. When
    /// the source and the store are on different filesystems, the file is
    /// copied instead of renamed.
    ///
    /// # Errors
    ///
    /// On IO.
    pub fn put_file_move(&self, path_to_file: &Path) -> Result<BlobId, io::Error> {
        let blob_id = Self::hash_file(path_to_file)?;
        let blob_path = blob_id.path(&self.root);

        if fs::exists(&blob_path)? {
            fs::remove_file(path_to_file)?;
            return Ok(blob_id);
        }

        let blob_path = blob_id.path_and_create_directories(&self.root)?;

        match fs::rename(path_to_file, &blob_path) {
            Ok(()) => Ok(blob_id),
            Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                let blob_id = self.put(File::open(path_to_file)?)?;
                fs::remove_file(path_to_file)?;

                Ok(blob_id)
            }
            Err(error) => Err(error),
        }
    }

    /// Copies the file at the given path into the blob store.
    ///
    /// The source file stays in place. If the blob already exists, nothing is
    /// written and the existing blob is kept.
    ///
    /// # Errors
    ///
    /// On IO.
    pub fn put_file_copy(&self, path_to_file: &Path) -> Result<BlobId, io::Error> {
        self.put(File::open(path_to_file)?)
    }

    /// Puts a new blob into the store by reading it from the reader.
    ///
    /// If a blob with the same content already exists, its file is kept and
    /// the temporary file is deleted.
    ///
    /// # Errors
    ///
    /// On IO. A failing reader leaves neither a temporary file nor a blob
    /// behind.
    pub fn put<R: Read>(&self, mut reader: R) -> Result<BlobId, io::Error> {
        let (temporary_file, mut file) = TemporaryFile::create(&self.root)?;

        let mut buffer = vec![0u8; BUFFER_SIZE_IN_BYTES].into_boxed_slice();

        let mut hasher = blake3::Hasher::new();

        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 {
                break;
            }

            let bytes_read = &buffer[..n];

            hasher.update(bytes_read);
            file.write_all(bytes_read)?;
        }

        file.sync_all()?;
        drop(file);

        let blob_id = BlobId(*hasher.finalize().as_bytes());
        self.install_temporary_file(&temporary_file, blob_id)?;

        Ok(blob_id)
    }

    /// Creates a file handle (readonly) to a blob.
    ///
    /// # Errors
    ///
    /// On IO, for example when the blob does not exist.
    pub fn open(&self, id: BlobId) -> Result<File, io::Error> {
        OpenOptions::new().read(true).open(id.path(&self.root))
    }

    /// Returns the size in bytes of a stored blob.
    ///
    /// This is the value to use for an HTTP `Content-Length` header. It does
    /// not open the blob.
    ///
    /// # Errors
    ///
    /// On IO, for example [`io::ErrorKind::NotFound`] when the blob does not
    /// exist.
    pub fn size_of(&self, id: BlobId) -> Result<u64, io::Error> {
        Ok(fs::metadata(id.path(&self.root))?.len())
    }

    /// Returns the last modification time of a stored blob.
    ///
    /// Garbage collection uses this to protect freshly uploaded blobs that are
    /// not referenced yet.
    ///
    /// # Errors
    ///
    /// On IO, for example [`io::ErrorKind::NotFound`] when the blob does not
    /// exist.
    pub fn last_modified(&self, id: BlobId) -> Result<SystemTime, io::Error> {
        fs::metadata(id.path(&self.root))?.modified()
    }

    /// Checks whether this store contains a blob (id).
    ///
    /// # Errors
    ///
    /// On IO.
    pub fn contains(&self, id: BlobId) -> Result<bool, io::Error> {
        fs::exists(id.path(&self.root))
    }

    /// Removes all files left in the temporary directory by earlier failed or
    /// interrupted writes.
    ///
    /// Succeeds when the temporary directory does not exist.
    ///
    /// # Errors
    ///
    /// On IO.
    pub fn cleanup(&self) -> Result<(), io::Error> {
        let directory = self.root.join(Self::TEMPORARY_PATH);

        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };

        for entry in entries {
            let entry = entry?;
            let file_type = entry.file_type()?;

            if file_type.is_file() || file_type.is_symlink() {
                fs::remove_file(entry.path())?;
            }
        }

        Ok(())
    }

    /// Renames the temporary file to its final name unless the blob already
    /// exists. The guard deletes the temporary file in either case.
    fn install_temporary_file(
        &self,
        temporary_file: &TemporaryFile,
        blob_id: BlobId,
    ) -> Result<(), io::Error> {
        if fs::exists(blob_id.path(&self.root))? {
            return Ok(());
        }

        let blob_path = blob_id.path_and_create_directories(&self.root)?;

        fs::rename(&temporary_file.path, blob_path)
    }

    fn hash_file(path_to_file: &Path) -> Result<BlobId, io::Error> {
        let mut file = File::open(path_to_file)?;
        let mut buffer = vec![0u8; BUFFER_SIZE_IN_BYTES].into_boxed_slice();
        let mut hasher = blake3::Hasher::new();

        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }

            hasher.update(&buffer[..n]);
        }

        Ok(BlobId(*hasher.finalize().as_bytes()))
    }
}

#[cfg(test)]
mod tests;
