use std::{
    fs, io,
    path::Path,
    time::{Duration, SystemTime},
};

use everything::{
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, Construction, Object},
};
use everything_blobs::BlobStore;
use everything_wire::JsonBlobId;

use super::{BLOB_GARBAGE_GRACE_PERIOD, collect_garbage_blocking, marked_blob_ids};

fn blob_reference(id: &str) -> Object {
    Construction::new(Atom::BLOB.into(), Composite::from(id).into()).into()
}

fn knowledge_with(object: Object) -> Knowledge {
    let mut knowledge = Knowledge::empty();
    knowledge.add_statement(Statement {
        atom: Atom(1),
        object,
    });

    knowledge
}

#[test]
fn marks_a_top_level_reference() {
    let id = "0123456789abcdef".repeat(4);
    let marked = marked_blob_ids(&knowledge_with(blob_reference(&id)));

    let marked = marked.iter().map(ToString::to_string).collect::<Vec<_>>();

    assert_eq!(marked, vec![id]);
}

#[test]
fn marks_references_nested_in_constructions_and_composites() {
    let construction_id = "1111111111111111".repeat(4);
    let composite_id = "2222222222222222".repeat(4);

    let nested_construction: Object = Construction::new(
        Atom::CONTAINS.into(),
        Construction::new(Atom::CONTAINS.into(), blob_reference(&construction_id)).into(),
    )
    .into();
    let nested_composite: Object =
        Composite::from([Composite::from([blob_reference(&composite_id)]).into()]).into();
    let object: Object = Composite::from([nested_construction, nested_composite]).into();

    let marked = marked_blob_ids(&knowledge_with(object));

    let marked = marked.iter().map(ToString::to_string).collect::<Vec<_>>();

    assert_eq!(marked, vec![construction_id, composite_id]);
}

#[test]
fn ignores_malformed_references() {
    let uppercase = "A".repeat(64);
    let short = "a".repeat(63);

    let knowledge = knowledge_with(
        Composite::from([
            blob_reference(&uppercase),
            blob_reference(&short),
            // A `blob` construction whose value is not text.
            Construction::new(Atom::BLOB.into(), Object::Atom(Atom(2))).into(),
            // The atom `blob` alone is not a reference.
            Atom::BLOB.into(),
        ])
        .into(),
    );

    assert!(marked_blob_ids(&knowledge).is_empty());
}

fn backdate(root: &Path, id: everything_blobs::BlobId, time: SystemTime) -> io::Result<()> {
    let file = fs::OpenOptions::new().write(true).open(id.path(root))?;
    file.set_times(fs::FileTimes::new().set_modified(time))?;

    Ok(())
}

#[test]
fn sweep_protects_recent_blobs_and_removes_old_ones() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("blobs");
    let store = BlobStore::new(root.clone());
    let old_content: &[u8] = b"old";
    let old = store.put(old_content)?;
    let recent = store.put(&b"recent"[..])?;
    let now = SystemTime::now();

    backdate(&root, old, now - 2 * BLOB_GARBAGE_GRACE_PERIOD)?;

    let response = collect_garbage_blocking(&store, &Knowledge::empty(), true, now)?;

    assert!(response.dry_run);
    assert_eq!(response.candidates, vec![JsonBlobId::from(old)]);
    assert!(response.removed.is_empty());
    assert_eq!(response.bytes_freed, 0);
    assert_eq!(response.skipped_recent, vec![JsonBlobId::from(recent)]);
    assert!(store.contains(old)?);

    let response = collect_garbage_blocking(&store, &Knowledge::empty(), false, now)?;

    assert!(!response.dry_run);
    assert_eq!(response.candidates, vec![JsonBlobId::from(old)]);
    assert_eq!(response.removed, vec![JsonBlobId::from(old)]);
    assert_eq!(response.bytes_freed, old_content.len() as u64);
    assert_eq!(response.skipped_recent, vec![JsonBlobId::from(recent)]);
    assert!(!store.contains(old)?);
    assert!(store.contains(recent)?);

    Ok(())
}

#[test]
fn sweep_keeps_a_referenced_blob() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("blobs");
    let store = BlobStore::new(root.clone());
    let id = store.put(&b"referenced"[..])?;
    let now = SystemTime::now();

    backdate(&root, id, now - 2 * BLOB_GARBAGE_GRACE_PERIOD)?;

    let knowledge = knowledge_with(blob_reference(&id.to_string()));
    let response = collect_garbage_blocking(&store, &knowledge, false, now)?;

    assert!(response.candidates.is_empty());
    assert!(response.removed.is_empty());
    assert!(store.contains(id)?);

    Ok(())
}

#[test]
fn a_missing_store_directory_is_empty() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let store = BlobStore::new(directory.path().join("missing"));

    let response = collect_garbage_blocking(&store, &Knowledge::empty(), false, SystemTime::now())?;

    assert!(response.candidates.is_empty());
    assert!(response.removed.is_empty());
    assert_eq!(response.bytes_freed, 0);
    assert!(response.skipped_recent.is_empty());

    Ok(())
}

#[test]
fn a_future_modified_time_is_skipped() -> io::Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("blobs");
    let store = BlobStore::new(root.clone());
    let id = store.put(&b"future"[..])?;
    let now = SystemTime::now();

    backdate(&root, id, now + Duration::from_secs(60 * 60))?;

    let response = collect_garbage_blocking(&store, &Knowledge::empty(), false, now)?;

    assert!(response.candidates.is_empty());
    assert!(response.removed.is_empty());
    assert_eq!(response.skipped_recent, vec![JsonBlobId::from(id)]);
    assert!(store.contains(id)?);

    Ok(())
}
