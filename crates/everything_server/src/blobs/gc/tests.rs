use std::{
    fs, io,
    path::Path,
    time::{Duration, SystemTime},
};

use everything::{
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, Construction, Object},
};
use everything_blobs::{BlobId, BlobStore};
use everything_wire::JsonBlobId;

use super::{BLOB_GARBAGE_GRACE_PERIOD, collect_garbage_blocking, marked_blob_ids};

/// Builds the `blob_reference ·· <canonical 32 id bytes>` marker construction.
fn blob_reference_property(bytes: &[u8]) -> Object {
    Construction::new(Atom::BLOB_REFERENCE.into(), Composite::from(bytes).into()).into()
}

/// Builds a canonical reference object: a composite with exactly one
/// `blob_reference` marker property.
fn blob_reference_bytes(bytes: &[u8]) -> Object {
    Composite::from([blob_reference_property(bytes)]).into()
}

fn blob_reference(id: &str) -> Object {
    let id = id.parse::<BlobId>().expect("the test uses a valid blob id");

    blob_reference_bytes(&id.0)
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
fn marks_a_reference_inside_a_set() {
    let id = "4444444444444444".repeat(4);
    let reference = blob_reference(&id);
    let set: Object =
        Composite::from([Construction::new(Atom::CONTAINS.into(), reference).into()]).into();

    let marked = marked_blob_ids(&knowledge_with(set));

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
fn marks_a_bare_reference_construction_conservatively() {
    let id = [0x5A_u8; 32];

    // Base validation rejects a bare `blob_reference` construction as an
    // object, but GC deliberately marks a valid marker so a reference is not
    // lost when it appears without the enclosing reference-object composite.
    let bare = blob_reference_property(&id);

    let marked = marked_blob_ids(&knowledge_with(bare));

    assert_eq!(marked.into_iter().collect::<Vec<_>>(), vec![BlobId(id)]);
}

#[test]
fn ignores_open_reference_values() {
    let id = [0x5A_u8; 32];

    // An open byte list is not the canonical `Composite::Bytes` specialization.
    let open: Object = Composite::from(id.as_slice())
        .add_object(Atom::TRUE.into())
        .into();
    let reference: Object =
        Composite::from([Construction::new(Atom::BLOB_REFERENCE.into(), open).into()]).into();

    assert!(marked_blob_ids(&knowledge_with(reference)).is_empty());
}

#[test]
fn ignores_malformed_references() {
    let text_id = "a".repeat(64);
    let short = [0_u8; 31];
    let long = [0_u8; 33];
    let mut non_bytes = (0..32)
        .map(|i| Atom(1000 + i).into())
        .collect::<Vec<Object>>();
    let non_bytes: Object = Composite::from(non_bytes.as_mut_slice()).into();

    let knowledge = knowledge_with(
        Composite::from([
            // The value is text, not canonical bytes.
            Composite::from([Construction::new(
                Atom::BLOB_REFERENCE.into(),
                Composite::from(text_id.as_str()).into(),
            )
            .into()])
            .into(),
            // The byte list has the wrong length.
            blob_reference_bytes(&short),
            blob_reference_bytes(&long),
            // The list has 32 elements, but they are not bytes.
            Composite::from([Construction::new(Atom::BLOB_REFERENCE.into(), non_bytes).into()])
                .into(),
            // A bare `blob_reference` construction whose value is not canonical
            // bytes is malformed.
            Construction::new(Atom::BLOB_REFERENCE.into(), Object::Atom(Atom(2))).into(),
            // The atom `blob_reference` alone is not a reference.
            Atom::BLOB_REFERENCE.into(),
        ])
        .into(),
    );

    assert!(marked_blob_ids(&knowledge).is_empty());
}

#[test]
fn raw_byte_lists_are_not_references() {
    let id = [0x42_u8; 32];

    // A canonical 32-byte list without the `blob_reference` marker is data, not
    // a reference, even when it is nested like a value would be.
    let raw: Object = Composite::from(id.as_slice()).into();
    let object: Object =
        Composite::from([Construction::new(Atom::CONTAINS.into(), raw).into()]).into();

    assert!(marked_blob_ids(&knowledge_with(object)).is_empty());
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
