use std::{
    fs,
    io::{self, Read},
};

use fallible_iterator::FallibleIterator;
use tempfile::TempDir;

use super::{BlobId, BlobStore, RemoveBlobMode};

fn store(directory: &TempDir) -> BlobStore {
    BlobStore::new(directory.path().join("blobs"))
}

fn sorted_ids(store: &BlobStore) -> io::Result<Vec<BlobId>> {
    let mut ids = store.blob_ids()?.collect::<Vec<_>>()?;
    ids.sort_unstable();

    Ok(ids)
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
fn copy_to_keeps_the_blob_and_writes_the_destination() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let content: &[u8] = b"to be copied";
    let id = store.put(content)?;
    let destination = directory.path().join("copied").join("blob.bin");

    store.copy_to(id, &destination)?;

    assert!(store.contains(id)?);
    assert_eq!(fs::read(&destination)?, content);
    assert_eq!(read_blob(&store, id)?, content);

    Ok(())
}

#[test]
fn copy_to_reports_a_missing_blob() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let missing = BlobId(*blake3::hash(b"absent").as_bytes());
    let destination = directory.path().join("copied.bin");

    let error = store
        .copy_to(missing, &destination)
        .expect_err("the blob does not exist");

    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(!destination.exists());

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

#[test]
fn blob_id_display_and_from_str_round_trip() {
    for content in [&b"first blob"[..], b"second blob", b"third blob"] {
        let id = BlobId(*blake3::hash(content).as_bytes());
        let formatted = id.to_string();

        assert_eq!(formatted.len(), 64);
        assert!(
            formatted
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        );
        assert_eq!(formatted.parse::<BlobId>().expect("the id is valid"), id);
        assert_eq!(format!("{id:?}"), formatted);
    }

    assert_eq!(BlobId([0; BlobId::LENGTH]).to_string(), "0".repeat(64));
}

#[test]
fn blob_id_from_str_is_strict() {
    let valid = "0123456789abcdef".repeat(4);
    assert_eq!(valid.len(), 64);
    assert!(valid.parse::<BlobId>().is_ok());

    let invalid = [
        valid.to_uppercase(),
        valid[..63].to_owned(),
        format!("{valid}0"),
        valid.replacen('a', "g", 1),
        format!(" {valid}"),
        format!("{valid} "),
        format!("\n{valid}"),
        format!("0x{}", &valid[2..]),
    ];

    for string in invalid {
        let error = string
            .parse::<BlobId>()
            .expect_err("the string is not a valid blob id");

        assert!(
            error.to_string().contains("invalid blob id"),
            "unexpected message: {error}"
        );
    }
}

#[test]
fn blob_ids_lists_exactly_the_stored_blobs() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);

    let mut expected = vec![
        store.put(&b"alpha"[..])?,
        store.put(&b"beta"[..])?,
        store.put(&b"gamma"[..])?,
    ];

    // A duplicate does not add another id.
    store.put(&b"alpha"[..])?;

    let temporary_directory = store.root.join(BlobStore::TEMPORARY_PATH);
    fs::create_dir_all(&temporary_directory)?;
    fs::write(temporary_directory.join("stale"), b"stale")?;
    fs::write(store.root.join("README"), b"not a blob")?;

    let blob_directory = expected[0]
        .path(&store.root)
        .parent()
        .expect("the blob path has a parent")
        .to_path_buf();
    fs::write(blob_directory.join("not-a-blob"), b"not a blob")?;

    // A valid id whose first character does not match its directory prefix.
    let mut wrong_prefix = expected[0].to_string();
    let first = if wrong_prefix.starts_with('0') {
        "1"
    } else {
        "0"
    };
    wrong_prefix.replace_range(..1, first);
    fs::write(blob_directory.join(wrong_prefix), b"wrong prefix")?;

    expected.sort_unstable();

    assert_eq!(sorted_ids(&store)?, expected);
    assert_eq!(store.blobs_stored()?, 3);

    Ok(())
}

#[test]
fn bytes_stored_sums_the_stored_blob_sizes() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);

    store.put(&b"abc"[..])?;
    store.put(&b"12345"[..])?;
    store.put(&b"abc"[..])?;

    let temporary_directory = store.root.join(BlobStore::TEMPORARY_PATH);
    fs::create_dir_all(&temporary_directory)?;
    fs::write(temporary_directory.join("stale"), vec![0_u8; 100])?;
    fs::write(store.root.join("README"), vec![0_u8; 100])?;

    assert_eq!(store.bytes_stored()?, 8);

    Ok(())
}

#[test]
fn size_of_returns_the_content_length() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let content: &[u8] = b"0123456789";
    let id = store.put(content)?;

    assert_eq!(store.size_of(id)?, content.len() as u64);

    let missing = BlobId(*blake3::hash(b"missing").as_bytes());
    assert_eq!(
        store
            .size_of(missing)
            .expect_err("the blob does not exist")
            .kind(),
        io::ErrorKind::NotFound,
    );

    Ok(())
}

#[test]
fn last_modified_reports_the_file_time() -> io::Result<()> {
    use std::{
        fs::FileTimes,
        time::{Duration, SystemTime},
    };

    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    let id = store.put(&b"timed blob"[..])?;

    let target = SystemTime::now() - Duration::from_hours(2);
    let file = fs::OpenOptions::new()
        .write(true)
        .open(id.path(&store.root))?;
    file.set_times(FileTimes::new().set_modified(target))?;
    drop(file);

    let reported = store.last_modified(id)?;
    let difference = reported
        .duration_since(target)
        .unwrap_or_else(|error| error.duration());

    // Some filesystems store timestamps with a coarse granularity.
    assert!(
        difference <= Duration::from_secs(1),
        "the reported time differs by {difference:?}"
    );

    let missing = BlobId(*blake3::hash(b"missing").as_bytes());
    assert_eq!(
        store
            .last_modified(missing)
            .expect_err("the blob does not exist")
            .kind(),
        io::ErrorKind::NotFound,
    );

    Ok(())
}

#[test]
fn empty_store_yields_no_ids_and_zero_bytes() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = store(&directory);
    fs::create_dir_all(&store.root)?;

    assert_eq!(store.blob_ids()?.collect::<Vec<_>>()?, Vec::<BlobId>::new());
    assert_eq!(store.bytes_stored()?, 0);
    assert_eq!(store.blobs_stored()?, 0);

    Ok(())
}

#[test]
fn missing_store_directory_reports_not_found() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = BlobStore::new(directory.path().join("missing"));

    assert_eq!(
        store
            .blob_ids()
            .err()
            .expect("the store directory does not exist")
            .kind(),
        io::ErrorKind::NotFound,
    );
    assert_eq!(
        store
            .bytes_stored()
            .expect_err("the store directory does not exist")
            .kind(),
        io::ErrorKind::NotFound,
    );

    Ok(())
}
