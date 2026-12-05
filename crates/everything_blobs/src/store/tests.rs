use std::{
    fs,
    io::{self, Read},
};

use tempfile::TempDir;

use super::{BlobId, BlobStore, RemoveBlobMode};

fn store(directory: &TempDir) -> BlobStore {
    BlobStore::new(directory.path().join("blobs"))
}

fn read_blob(store: &BlobStore, id: BlobId) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    store.open(id)?.read_to_end(&mut bytes)?;

    Ok(bytes)
}

/// Returns the names of all files currently in `.tmp/`.
fn temporary_files(store: &BlobStore) -> io::Result<Vec<String>> {
    let directory = store.root.join(BlobStore::TEMPORARY_PATH);

    match fs::read_dir(directory) {
        Ok(entries) => entries
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

#[test]
fn put_and_open_round_trip() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let content: &[u8] = b"hello, blob store";

    let id = store.put(content)?;

    assert_eq!(id, BlobId(*blake3::hash(content).as_bytes()));
    assert!(store.contains(id)?);
    assert_eq!(read_blob(&store, id)?, content);
    assert_eq!(store.blobs_stored()?, 1);
    assert_eq!(temporary_files(&store)?, Vec::<String>::new());

    Ok(())
}

#[test]
fn put_deduplicates() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let content: &[u8] = b"duplicate me";

    let first = store.put(content)?;
    let second = store.put(content)?;

    assert_eq!(first, second);
    assert_eq!(store.blobs_stored()?, 1);
    assert_eq!(temporary_files(&store)?, Vec::<String>::new());
    assert_eq!(read_blob(&store, first)?, content);

    Ok(())
}

#[test]
fn put_file_move_removes_the_source() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let source = directory.path().join("source.bin");
    let content: &[u8] = b"moved content";
    fs::write(&source, content)?;

    let id = store.put_file_move(&source)?;

    assert!(!source.exists());
    assert!(store.contains(id)?);
    assert_eq!(read_blob(&store, id)?, content);
    assert_eq!(store.blobs_stored()?, 1);

    Ok(())
}

#[test]
fn put_file_move_deletes_the_source_of_an_existing_blob() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let content: &[u8] = b"already stored";
    let source = directory.path().join("source.bin");

    let existing = store.put(content)?;
    fs::write(&source, content)?;

    let id = store.put_file_move(&source)?;

    assert_eq!(id, existing);
    assert!(!source.exists());
    assert_eq!(store.blobs_stored()?, 1);

    Ok(())
}

#[test]
fn put_file_copy_keeps_the_source() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let source = directory.path().join("source.bin");
    let content: &[u8] = b"copied content";
    fs::write(&source, content)?;

    let first = store.put_file_copy(&source)?;
    let second = store.put_file_copy(&source)?;

    assert_eq!(first, second);
    assert!(source.exists());
    assert_eq!(fs::read(&source)?, content);
    assert_eq!(read_blob(&store, first)?, content);
    assert_eq!(store.blobs_stored()?, 1);
    assert_eq!(temporary_files(&store)?, Vec::<String>::new());

    Ok(())
}

struct FailingReader {
    remaining: usize,
}

impl Read for FailingReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            return Err(io::Error::other("reader failed"));
        }

        let read = self.remaining.min(buffer.len());
        buffer[..read].fill(b'x');
        self.remaining -= read;

        Ok(read)
    }
}

#[test]
fn failing_reader_leaves_no_temporary_file_and_no_blob() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);

    let error = store.put(FailingReader { remaining: 32 }).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::Other);
    assert_eq!(temporary_files(&store)?, Vec::<String>::new());
    assert_eq!(store.blobs_stored()?, 0);

    Ok(())
}

#[test]
fn remove_blob_deletes_permanently() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let id = store.put(&b"to be deleted"[..])?;

    store
        .remove_blob(id, RemoveBlobMode::DeletePermanently)
        .expect("removal failed");

    assert!(!store.contains(id)?);
    assert!(store.open(id).is_err());
    assert_eq!(store.blobs_stored()?, 0);

    Ok(())
}

#[test]
fn remove_blob_moves_to_a_path() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let content: &[u8] = b"to be moved";
    let id = store.put(content)?;
    let destination = directory.path().join("moved").join("blob.bin");

    store
        .remove_blob(id, RemoveBlobMode::MoveTo(&destination))
        .expect("removal failed");

    assert!(!store.contains(id)?);
    assert_eq!(fs::read(&destination)?, content);
    assert_eq!(store.blobs_stored()?, 0);

    Ok(())
}

#[test]
fn remove_blob_reports_a_missing_blob() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let id = store.put(&b"removed twice"[..])?;

    store
        .remove_blob(id, RemoveBlobMode::DeletePermanently)
        .expect("removal failed");

    let error = store
        .remove_blob(id, RemoveBlobMode::DeletePermanently)
        .expect_err("the blob was already removed");

    assert!(error.to_string().contains("failed to remove blob"));

    Ok(())
}

#[test]
fn blobs_stored_ignores_temporary_and_unrelated_files() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let id = store.put(&b"counted"[..])?;

    let temporary_directory = store.root.join(BlobStore::TEMPORARY_PATH);
    fs::create_dir_all(&temporary_directory)?;
    fs::write(temporary_directory.join("stale"), b"stale")?;
    fs::write(store.root.join("README"), b"not a blob")?;

    let blob_directory = id
        .path(&store.root)
        .parent()
        .expect("the blob path has a parent")
        .to_path_buf();
    fs::write(blob_directory.join("not-a-blob"), b"not a blob")?;
    fs::write(blob_directory.join("Z".repeat(64)), b"wrong prefix")?;

    assert!(store.contains(id)?);
    assert_eq!(store.blobs_stored()?, 1);

    Ok(())
}

#[test]
fn cleanup_removes_stale_temporary_files() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let id = store.put(&b"kept"[..])?;

    let temporary_directory = store.root.join(BlobStore::TEMPORARY_PATH);
    fs::create_dir_all(&temporary_directory)?;
    fs::write(temporary_directory.join("stale-1"), b"stale")?;
    fs::write(temporary_directory.join("stale-2"), b"stale")?;

    store.cleanup()?;

    assert_eq!(temporary_files(&store)?, Vec::<String>::new());
    assert!(store.contains(id)?);

    Ok(())
}

#[test]
fn cleanup_succeeds_without_a_temporary_directory() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = BlobStore::new(directory.path().join("missing"));

    store.cleanup()?;

    Ok(())
}

#[test]
fn contains_and_open_report_missing_blobs() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let id = store.put(&b"present"[..])?;
    let missing = BlobId(*blake3::hash(b"absent").as_bytes());

    assert!(store.contains(id)?);
    assert!(!store.contains(missing)?);
    assert_eq!(
        store
            .open(missing)
            .expect_err("the blob does not exist")
            .kind(),
        io::ErrorKind::NotFound,
    );

    Ok(())
}
