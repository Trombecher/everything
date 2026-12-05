use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use everything::{
    knowledge::{Knowledge, Statement},
    model::{Atom, Object},
};

use crate::format::{FileFormatApi, FileFormatApiContract};

use super::*;

/// A temporary directory that is removed when it goes out of scope.
struct TempDirectory(PathBuf);

impl TempDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after the Unix epoch")
            .as_nanos();
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            env::temp_dir().join(format!("everything_db_test_{}_{nanos}_{id}", process::id()));

        fs::create_dir_all(&path).expect("the temporary directory must be creatable");

        Self(path)
    }

    fn database_path(&self) -> PathBuf {
        self.0.join("knowledge.everything")
    }
}

impl Drop for TempDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn statement(atom: u128, object: Object) -> Statement {
    Statement {
        atom: Atom(atom),
        object,
    }
}

fn knowledge_with(statements: &[Statement]) -> Knowledge {
    let mut knowledge = Knowledge::empty();

    for statement in statements {
        knowledge.add_statement(statement.clone());
    }

    knowledge
}

fn load(path: &Path) -> PersistentKnowledge {
    PersistentKnowledge::load(path, false).expect("the database must be loadable")
}

/// Builds a legacy file with `records` placed directly after a base containing
/// `base`.
fn legacy_file(base: &Knowledge, records: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    FileFormatApi::write_knowledge(base, &mut bytes);

    let base_length = u64::from_le_bytes(
        bytes[32..40]
            .try_into()
            .expect("the base length has eight bytes"),
    );
    let change_log_start = 64 + usize::try_from(base_length).expect("the base fits in a usize");

    bytes.truncate(change_log_start);
    bytes.extend_from_slice(records);

    bytes
}

/// Encodes an add or remove change for an atom statement.
fn atom_record(kind: u8, atom: u128, value: u128) -> Vec<u8> {
    let mut record = vec![kind];
    record.extend_from_slice(&atom.to_le_bytes());
    record.push(1); // The atom object type.
    record.extend_from_slice(&value.to_le_bytes());
    record
}

fn append_to_file(path: &Path, bytes: &[u8]) {
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(path)
        .expect("the database file must be openable for appending");

    file.write_all(bytes).expect("the tail must be appended");
}

/// Stores `first` and `second` in a fresh database, then releases the lock.
fn stored_twice(directory: &TempDirectory) -> (PathBuf, Statement, Statement) {
    let path = directory.database_path();
    let first = statement(1, Object::Atom(Atom(2)));
    let second = statement(3, Object::Atom(Atom(4)));

    {
        let mut database =
            PersistentKnowledge::load(&path, true).expect("the database must be created");

        database
            .store([StatementChange::Add(&first)].into_iter())
            .expect("the first change must be stored");
        database
            .store([StatementChange::Add(&second)].into_iter())
            .expect("the second change must be stored");
    }

    (path, first, second)
}

#[test]
fn load_creates_an_empty_database_if_missing() {
    let directory = TempDirectory::new();
    let path = directory.database_path();

    let database = PersistentKnowledge::load(&path, true).expect("the database must be created");

    assert!(path.is_file());
    assert_eq!(database.path(), path.as_path());
    assert!(database.knowledge().map.is_empty());
}

#[test]
fn load_without_create_fails_for_a_missing_file() {
    let directory = TempDirectory::new();
    let path = directory.database_path();

    match PersistentKnowledge::load(&path, false) {
        Err(Error::Open(_)) => {}
        Err(error) => panic!("unexpected error: {error}"),
        Ok(_) => panic!("the database must not be created"),
    }

    assert!(!path.exists());
}

#[test]
fn load_does_not_overwrite_an_existing_database() {
    let directory = TempDirectory::new();
    let path = directory.database_path();

    {
        let mut database =
            PersistentKnowledge::load(&path, true).expect("the database must be created");
        let statement = statement(1, Object::Atom(Atom(2)));

        database
            .store([StatementChange::Add(&statement)].into_iter())
            .expect("the change must be stored");
    }

    let database = PersistentKnowledge::load(&path, true).expect("the database must be loaded");

    assert_eq!(database.knowledge().map.len(), 1);
}

#[test]
fn load_recreates_a_zero_byte_file() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    fs::write(&path, []).expect("the empty file must be created");

    assert_eq!(
        fs::metadata(&path)
            .expect("the database file must exist")
            .len(),
        0
    );

    let database = PersistentKnowledge::load(&path, true).expect("the database must be recreated");

    assert!(database.knowledge().map.is_empty());
    assert_eq!(
        fs::metadata(&path)
            .expect("the database file must exist")
            .len(),
        4096
    );
}

#[test]
fn loading_the_same_path_twice_fails_while_the_first_handle_is_open() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    let first = PersistentKnowledge::load(&path, true).expect("the database must be created");

    match PersistentKnowledge::load(&path, false) {
        Err(Error::Locked) => {}
        Err(error) => panic!("unexpected error: {error}"),
        Ok(_) => panic!("the second load must fail"),
    }

    drop(first);

    PersistentKnowledge::load(&path, false).expect("the database must load after the lock is gone");
}

#[test]
fn store_persists_changes_and_updates_the_knowledge() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    let statement = statement(1, Object::Atom(Atom(2)));

    {
        let mut database =
            PersistentKnowledge::load(&path, true).expect("the database must be created");

        database
            .store([StatementChange::Add(&statement)].into_iter())
            .expect("the change must be stored");

        assert!(database.knowledge().map.contains_key(&Atom(1)));
    }

    let database = load(&path);
    assert_eq!(
        database.knowledge().map,
        knowledge_with(std::slice::from_ref(&statement)).map
    );
    drop(database);

    {
        let mut database = load(&path);

        database
            .store([StatementChange::Remove(&statement)].into_iter())
            .expect("the change must be stored");

        assert!(database.knowledge().map.is_empty());
    }

    assert!(load(&path).knowledge().map.is_empty());
}

#[test]
fn compact_preserves_the_knowledge_and_removes_the_change_log() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    let mut database =
        PersistentKnowledge::load(&path, true).expect("the database must be created");

    let statements = [
        statement(1, Object::Atom(Atom(2))),
        statement(3, Object::Atom(Atom(4))),
    ];

    database
        .store(
            [
                StatementChange::Add(&statements[0]),
                StatementChange::Add(&statements[1]),
                StatementChange::Remove(&statements[1]),
            ]
            .into_iter(),
        )
        .expect("the changes must be stored");

    let size_before = fs::metadata(&path)
        .expect("the database file must exist")
        .len();
    database.compact().expect("the database must compact");
    let size_after = fs::metadata(&path)
        .expect("the database file must exist")
        .len();

    assert!(size_after < size_before);
    assert!(!compacted_path(&path).exists());
    assert_eq!(database.knowledge().map.len(), 1);

    let expected = database.knowledge().clone();
    drop(database);

    assert_eq!(load(&path).knowledge().map, expected.map);
}

#[test]
fn store_after_compact_appends_incremental_changes() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    let mut database =
        PersistentKnowledge::load(&path, true).expect("the database must be created");

    let first = statement(1, Object::Atom(Atom(2)));

    database
        .store([StatementChange::Add(&first)].into_iter())
        .expect("the change must be stored");
    database.compact().expect("the database must compact");

    let second = statement(3, Object::Atom(Atom(4)));

    database
        .store([StatementChange::Add(&second)].into_iter())
        .expect("the change must be stored");

    let expected = database.knowledge().clone();
    assert_eq!(expected.map.len(), 2);
    drop(database);

    let reloaded = load(&path);

    assert_eq!(reloaded.knowledge().map, expected.map);
    assert_eq!(reloaded.knowledge().map.len(), 2);
}

#[test]
fn stores_end_on_alignment_boundaries() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    let mut database =
        PersistentKnowledge::load(&path, true).expect("the database must be created");

    let first = statement(1, Object::Atom(Atom(2)));
    let second = statement(3, Object::Atom(Atom(4)));

    database
        .store([StatementChange::Add(&first)].into_iter())
        .expect("the first change must be stored");
    assert_eq!(
        fs::metadata(&path)
            .expect("the database file must exist")
            .len()
            % 4096,
        0
    );

    database
        .store([StatementChange::Add(&second)].into_iter())
        .expect("the second change must be stored");
    assert_eq!(
        fs::metadata(&path)
            .expect("the database file must exist")
            .len()
            % 4096,
        0
    );
}

#[test]
fn load_discards_a_truncated_last_batch() {
    let directory = TempDirectory::new();
    let (path, first, _second) = stored_twice(&directory);

    assert_eq!(
        fs::metadata(&path)
            .expect("the database file must exist")
            .len(),
        3 * 4096
    );

    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("the database file must be openable")
        .set_len(2 * 4096 + 10)
        .expect("the database file must be truncated");

    let database = load(&path);

    assert_eq!(
        database.knowledge().map,
        knowledge_with(std::slice::from_ref(&first)).map
    );

    let recovery = database.recovery().expect("a recovery must be reported");
    assert_eq!(recovery.discarded_from, 2 * 4096);
    assert_eq!(recovery.discarded_bytes, 10);
    assert_eq!(
        fs::metadata(&path)
            .expect("the database file must exist")
            .len(),
        2 * 4096
    );
    drop(database);

    let third = statement(5, Object::Atom(Atom(6)));

    {
        let mut database = load(&path);
        database
            .store([StatementChange::Add(&third)].into_iter())
            .expect("the change must be stored");
    }

    assert_eq!(
        load(&path).knowledge().map,
        knowledge_with(&[first, third]).map
    );
}

fn assert_appended_tail_is_discarded(garbage: &[u8]) {
    let directory = TempDirectory::new();
    let (path, first, second) = stored_twice(&directory);
    let original_length = fs::metadata(&path)
        .expect("the database file must exist")
        .len();

    append_to_file(&path, garbage);

    let database = load(&path);

    assert_eq!(
        database.knowledge().map,
        knowledge_with(&[first.clone(), second.clone()]).map
    );

    let recovery = database.recovery().expect("a recovery must be reported");
    assert_eq!(recovery.discarded_from, original_length);
    assert_eq!(
        recovery.discarded_bytes,
        u64::try_from(garbage.len()).expect("the garbage fits in a u64")
    );
    assert_eq!(
        fs::metadata(&path)
            .expect("the database file must exist")
            .len(),
        original_length
    );
    drop(database);

    let third = statement(5, Object::Atom(Atom(6)));

    {
        let mut database = load(&path);
        database
            .store([StatementChange::Add(&third)].into_iter())
            .expect("the change must be stored");
    }

    assert_eq!(
        load(&path).knowledge().map,
        knowledge_with(&[first, second, third]).map
    );
}

#[test]
fn load_discards_an_appended_garbage_tail() {
    assert_appended_tail_is_discarded(&[0xFF; 64]);
}

#[test]
fn load_discards_an_appended_zero_tail() {
    assert_appended_tail_is_discarded(&[0; 64]);
}

#[test]
fn a_legacy_file_is_upgraded_with_an_adoption_commit() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    let add_one = statement(1, Object::Atom(Atom(2)));
    let add_three = statement(3, Object::Atom(Atom(4)));
    let records = atom_record(1, 1, 2);

    fs::write(&path, legacy_file(&Knowledge::empty(), &records))
        .expect("the legacy file must be written");

    let mut database = load(&path);

    assert_eq!(
        database.knowledge().map,
        knowledge_with(std::slice::from_ref(&add_one)).map
    );
    assert!(database.recovery().is_none());

    database
        .store([StatementChange::Add(&add_three)].into_iter())
        .expect("the change must be stored");

    let stored = fs::read(&path).expect("the database file must be readable");
    let legacy_end = 64 + records.len();

    assert_eq!(stored[legacy_end], 3);
    assert_eq!(
        &stored[legacy_end + 1..legacy_end + 33],
        &blake3::hash(&records).as_bytes()[..]
    );

    drop(database);

    let database = load(&path);

    assert_eq!(
        database.knowledge().map,
        knowledge_with(&[add_one, add_three]).map
    );
    assert!(database.recovery().is_none());
}

#[test]
fn compact_overwrites_a_stale_compacting_file() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    let mut database =
        PersistentKnowledge::load(&path, true).expect("the database must be created");
    let added = statement(1, Object::Atom(Atom(2)));

    database
        .store([StatementChange::Add(&added)].into_iter())
        .expect("the change must be stored");

    fs::write(compacted_path(&path), b"stale").expect("the stale file must be written");

    database
        .compact()
        .expect("compact must succeed despite the stale file");

    assert!(!compacted_path(&path).exists());
    assert_eq!(database.knowledge().map, knowledge_with(&[added]).map);
}

#[test]
fn storing_no_changes_writes_nothing() {
    let directory = TempDirectory::new();
    let path = directory.database_path();
    let mut database =
        PersistentKnowledge::load(&path, true).expect("the database must be created");

    let before = fs::read(&path).expect("the database file must be readable");

    database
        .store(std::iter::empty::<StatementChange<'static>>())
        .expect("storing no changes must succeed");

    drop(database);

    assert_eq!(
        fs::read(&path).expect("the database file must be readable"),
        before
    );

    let legacy_directory = TempDirectory::new();
    let legacy_path = legacy_directory.database_path();
    let records = atom_record(1, 1, 2);
    fs::write(&legacy_path, legacy_file(&Knowledge::empty(), &records))
        .expect("the legacy file must be written");

    let mut database = load(&legacy_path);
    let before = fs::read(&legacy_path).expect("the database file must be readable");

    database
        .store(std::iter::empty::<StatementChange<'static>>())
        .expect("storing no changes must succeed");

    drop(database);

    assert_eq!(
        fs::read(&legacy_path).expect("the database file must be readable"),
        before
    );
}
