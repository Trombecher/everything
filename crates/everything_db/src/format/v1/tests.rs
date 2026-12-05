use everything::{
    knowledge::{Knowledge, Statement},
    model::{
        Atom, ByteComposite, BytesComposite, CharacterComposite, Composite, Construction, Object,
        TextComposite,
    },
    num_bigint::BigInt,
};

use crate::{
    StatementChange,
    format::{
        FileFormatApi, FileFormatApiContract, ParseError,
        v1::{
            ALIGNMENT_UNIT, COMMIT_RECORD_KIND, COMMIT_RECORD_LENGTH, FileFormatApiV1,
            OBJECT_TYPE_ATOM, OBJECT_TYPE_BYTES, OBJECT_TYPE_NEGATIVE_INTEGER,
            OBJECT_TYPE_POSITIVE_INTEGER, OBJECT_TYPE_ZERO, STATEMENT_CHANGE_ADD,
        },
    },
};

/// The length of a change record that adds or removes an atom statement.
const ATOM_CHANGE_RECORD_LENGTH: u64 = 1 + 16 + 1 + 16;

fn write_and_read(knowledge: &Knowledge) -> Knowledge {
    let mut bytes = Vec::new();

    FileFormatApi::write_knowledge(knowledge, &mut bytes);

    FileFormatApi::read_knowledge(&bytes).expect("the knowledge base must be parseable")
}

fn statement(atom: u128, object: Object) -> Statement {
    Statement {
        atom: Atom(atom),
        object,
    }
}

fn construction(constructor: Object, value: Object) -> Object {
    Construction::new(constructor, value).into()
}

/// Returns the raw bytes of the first object written for a knowledge base that
/// contains a single statement.
fn first_object_bytes(knowledge: &Knowledge) -> Vec<u8> {
    let mut bytes = Vec::new();

    FileFormatApiV1::write_knowledge(knowledge, &mut bytes);

    // The version 1 payload consists of the base length (8 bytes), 24 reserved
    // bytes, and the base. The base starts with the statement's atom (16 bytes)
    // and the composite's value count (one LEB128 byte for a single value).
    let base_length = u64::from_le_bytes(
        bytes[..8]
            .try_into()
            .expect("the base length has eight bytes"),
    );
    let base_start = 32;
    let base_end = base_start + usize::try_from(base_length).expect("the base fits in a usize");

    bytes[base_start + 16 + 1..base_end].to_vec()
}

#[test]
fn round_trips_atoms() {
    let mut knowledge = Knowledge::empty();

    knowledge.add_statement(statement(1, Object::Atom(Atom(2))));
    knowledge.add_statement(statement(1, Object::Atom(Atom(3))));
    knowledge.add_statement(statement(4, Object::Atom(Atom(5))));

    let parsed = write_and_read(&knowledge);

    assert_eq!(parsed.map, knowledge.map);
}

#[test]
fn round_trips_atom_zero() {
    let mut knowledge = Knowledge::empty();

    knowledge.add_statement(statement(1, Object::Atom(Atom::ZERO)));

    let parsed = write_and_read(&knowledge);

    assert_eq!(parsed.map, knowledge.map);
}

#[test]
fn round_trips_integers() {
    for integer in [
        BigInt::from(1),
        BigInt::from(-1),
        BigInt::from(i64::MAX),
        BigInt::from(i64::MIN),
        BigInt::from(u64::MAX) + BigInt::from(1),
        -(BigInt::from(u64::MAX) + BigInt::from(1)),
        BigInt::from(u128::MAX),
        -BigInt::from(u128::MAX),
    ] {
        let mut knowledge = Knowledge::empty();

        knowledge.add_statement(statement(1, Object::new_integer(integer.clone())));

        let parsed = write_and_read(&knowledge);

        assert_eq!(parsed.map, knowledge.map, "integer {integer}");
    }
}

#[test]
fn writes_atom_zero_as_zero_object() {
    let mut knowledge = Knowledge::empty();

    knowledge.add_statement(statement(1, Object::Atom(Atom::ZERO)));

    assert_eq!(first_object_bytes(&knowledge), vec![OBJECT_TYPE_ZERO]);
}

#[test]
fn writes_non_zero_atoms_as_atom_objects() {
    let mut knowledge = Knowledge::empty();

    knowledge.add_statement(statement(1, Object::Atom(Atom(0))));

    let mut expected = vec![OBJECT_TYPE_ATOM];
    expected.extend_from_slice(&0_u128.to_le_bytes());

    assert_eq!(first_object_bytes(&knowledge), expected);
}

#[test]
fn writes_integers_as_integer_objects() {
    for (integer, object_type) in [
        (BigInt::from(1), OBJECT_TYPE_POSITIVE_INTEGER),
        (BigInt::from(-1), OBJECT_TYPE_NEGATIVE_INTEGER),
        (
            BigInt::from(u64::MAX) + BigInt::from(1),
            OBJECT_TYPE_POSITIVE_INTEGER,
        ),
        (BigInt::from(i64::MIN), OBJECT_TYPE_NEGATIVE_INTEGER),
    ] {
        let mut knowledge = Knowledge::empty();

        knowledge.add_statement(statement(1, Object::new_integer(integer.clone())));

        let object_bytes = first_object_bytes(&knowledge);

        assert_eq!(object_bytes[0], object_type, "integer {integer}");
    }
}

#[test]
fn round_trips_empty_knowledge() {
    let knowledge = Knowledge::empty();

    let parsed = write_and_read(&knowledge);

    assert_eq!(parsed.map, knowledge.map);
}

#[test]
fn round_trips_nested_character_composites() {
    for character in ['A', '\u{DF}', '\u{20AC}', '\u{800}', '\u{1F600}'] {
        let mut knowledge = Knowledge::empty();

        knowledge.add_statement(statement(
            1,
            Object::Composite(Composite::Character(CharacterComposite {
                representing: character,
            })),
        ));

        let parsed = write_and_read(&knowledge);

        assert_eq!(parsed.map, knowledge.map, "character {character:?}");
    }
}

#[test]
fn round_trips_nested_text_composites() {
    for text in [
        "a",
        "hello",
        "äöü",
        "€",
        "😀",
        &"x".repeat(200),
        "a longer text with multiple bytes per character: äöü €😀",
    ] {
        let mut knowledge = Knowledge::empty();

        knowledge.add_statement(statement(
            1,
            Object::Composite(Composite::Text(
                TextComposite::new(text.into()).expect("the text is not empty"),
            )),
        ));

        let parsed = write_and_read(&knowledge);

        assert_eq!(parsed.map, knowledge.map, "text {text:?}");
    }
}

#[test]
fn round_trips_nested_byte_composites() {
    for byte in [0x00, 0x2A, 0xFF] {
        let mut knowledge = Knowledge::empty();

        knowledge.add_statement(statement(
            1,
            Object::Composite(Composite::Byte(ByteComposite(byte))),
        ));

        let parsed = write_and_read(&knowledge);

        assert_eq!(parsed.map, knowledge.map, "byte {byte:#04X}");
    }
}

#[test]
fn round_trips_nested_bytes_composites() {
    for bytes in [
        vec![0x00],
        vec![0xA5, 0x00],
        (0..=u8::MAX).collect(),
        vec![0x42; 100],
    ] {
        let mut knowledge = Knowledge::empty();

        knowledge.add_statement(statement(
            1,
            Object::Composite(Composite::Bytes(
                BytesComposite::new(bytes.clone()).expect("the bytes are not empty"),
            )),
        ));

        let parsed = write_and_read(&knowledge);

        assert_eq!(parsed.map, knowledge.map, "bytes {bytes:?}");
    }
}

#[test]
fn writes_bytes_lists_as_bytes_objects() {
    let mut knowledge = Knowledge::empty();

    knowledge.add_statement(statement(
        1,
        Object::Composite(Composite::Bytes(
            BytesComposite::new([0x2A, 0x00]).expect("the bytes are not empty"),
        )),
    ));

    assert_eq!(
        first_object_bytes(&knowledge),
        vec![OBJECT_TYPE_BYTES, 2, 0x2A, 0x00]
    );
}

#[test]
fn round_trips_constructions() {
    let mut knowledge = Knowledge::empty();

    knowledge.add_statement(statement(
        1,
        construction(Object::Atom(Atom(2)), Object::Atom(Atom(3))),
    ));

    let parsed = write_and_read(&knowledge);

    assert_eq!(parsed.map, knowledge.map);
}

#[test]
fn round_trips_nested_constructions() {
    let mut knowledge = Knowledge::empty();

    // Constructions associate to the right: `1 2 3` is `1 (2 3)`.
    knowledge.add_statement(statement(
        1,
        construction(
            Object::Atom(Atom(2)),
            construction(Object::Atom(Atom(3)), Object::Atom(Atom(4))),
        ),
    ));

    let parsed = write_and_read(&knowledge);

    assert_eq!(parsed.map, knowledge.map);
}

#[test]
fn round_trips_composites_of_constructions() {
    let mut knowledge = Knowledge::empty();

    let one = construction(Object::Atom(Atom(2)), Object::Atom(Atom(3)));
    let another = construction(Object::Atom(Atom(4)), Object::Atom(Atom(5)));

    // A single construction is specialized to a one-construction composite, while
    // two different constructions end up in an arbitrary composite.
    knowledge.add_statement(statement(
        1,
        Object::Composite(Composite::from([one.clone()])),
    ));
    knowledge.add_statement(statement(
        6,
        Object::Composite(Composite::from([one, another])),
    ));

    let parsed = write_and_read(&knowledge);

    assert_eq!(parsed.map, knowledge.map);
}

#[test]
fn round_trips_nested_sets() {
    let mut knowledge = Knowledge::empty();

    // A set with two items and an unrelated member, which is preserved as
    // the set's rest.
    knowledge.add_statement(statement(
        1,
        Object::Composite(Composite::from([
            construction(Atom::CONTAINS.into(), Object::Atom(Atom(2))),
            construction(Atom::CONTAINS.into(), Object::Atom(Atom(3))),
            construction(Object::Atom(Atom(4)), Object::Atom(Atom(5))),
        ])),
    ));

    // The empty composite is the empty set.
    knowledge.add_statement(statement(6, Object::Composite(Composite::empty())));

    let parsed = write_and_read(&knowledge);

    assert_eq!(parsed.map, knowledge.map);
}

#[test]
fn applies_incremental_changes_after_a_full_write() {
    let mut knowledge = Knowledge::empty();
    knowledge.add_statement(statement(1, Object::Atom(Atom(2))));

    let added = statement(3, Object::Atom(Atom(4)));
    let removed = statement(1, Object::Atom(Atom(2)));

    let mut bytes = Vec::new();
    FileFormatApi::write_knowledge(&knowledge, &mut bytes);

    let file_offset = u64::try_from(bytes.len()).expect("the file fits in a u64");
    FileFormatApi::change_knowledge_incremental(
        [
            StatementChange::Add(&added),
            StatementChange::Remove(&removed),
        ]
        .into_iter(),
        file_offset,
        &mut bytes,
    );

    let mut expected = knowledge.clone();
    expected.add_statement(added);
    expected.remove_statement(&removed);

    let parsed =
        FileFormatApi::read_knowledge(&bytes).expect("the knowledge base must be parseable");

    assert_eq!(parsed.map, expected.map);
}

fn checksum(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}

fn full_write(knowledge: &Knowledge) -> Vec<u8> {
    let mut bytes = Vec::new();
    FileFormatApi::write_knowledge(knowledge, &mut bytes);
    bytes
}

fn append_batch<'a>(
    bytes: &mut Vec<u8>,
    changes: impl IntoIterator<Item = StatementChange<'a>>,
) -> u64 {
    let batch_start = u64::try_from(bytes.len()).expect("the file fits in a u64");

    // `bytes` starts at file offset 0, so the new records must start on an
    // alignment boundary at its current length.
    FileFormatApi::change_knowledge_incremental(changes.into_iter(), 0, bytes);

    batch_start
}

/// Encodes an add or remove change for an atom statement.
fn atom_record(kind: u8, atom: u128, value: u128) -> Vec<u8> {
    let mut record = vec![kind];
    record.extend_from_slice(&atom.to_le_bytes());
    record.push(OBJECT_TYPE_ATOM);
    record.extend_from_slice(&value.to_le_bytes());
    record
}

/// Builds a legacy file with an empty base and the given change records.
fn legacy_file(records: &[u8]) -> Vec<u8> {
    let mut bytes = full_write(&Knowledge::empty());
    bytes.truncate(64);
    bytes.extend_from_slice(records);
    bytes
}

struct BatchFixture {
    bytes: Vec<u8>,
    /// `states[i]` is the knowledge after the first `i` commit records. It
    /// therefore starts with the knowledge before any commit record.
    states: Vec<Knowledge>,
    /// The file offsets just past each commit record.
    commit_ends: Vec<u64>,
    /// The file offsets at which each commit record (or batch) starts.
    batch_starts: Vec<u64>,
}

/// Builds a file with a full write for an empty knowledge base followed by
/// three batches of atom statements.
fn batch_fixture() -> BatchFixture {
    let add_one = statement(1, Object::Atom(Atom(2)));
    let add_two = statement(3, Object::Atom(Atom(4)));
    let add_three = statement(5, Object::Atom(Atom(6)));

    let empty = Knowledge::empty();
    let mut bytes = full_write(&empty);

    let mut states = vec![empty.clone()];
    let mut commit_ends = vec![64 + COMMIT_RECORD_LENGTH];
    let mut batch_starts = vec![64];

    states.push(empty.clone());

    let mut expected = empty;

    let start = append_batch(
        &mut bytes,
        [
            StatementChange::Add(&add_one),
            StatementChange::Add(&add_two),
        ],
    );
    batch_starts.push(start);
    expected.add_statement(add_one.clone());
    expected.add_statement(add_two.clone());
    commit_ends.push(start + 2 * ATOM_CHANGE_RECORD_LENGTH + COMMIT_RECORD_LENGTH);
    states.push(expected.clone());

    let start = append_batch(&mut bytes, [StatementChange::Remove(&add_one)]);
    batch_starts.push(start);
    expected.remove_statement(&add_one);
    commit_ends.push(start + ATOM_CHANGE_RECORD_LENGTH + COMMIT_RECORD_LENGTH);
    states.push(expected.clone());

    let start = append_batch(&mut bytes, [StatementChange::Add(&add_three)]);
    batch_starts.push(start);
    expected.add_statement(add_three);
    commit_ends.push(start + ATOM_CHANGE_RECORD_LENGTH + COMMIT_RECORD_LENGTH);
    states.push(expected);

    assert_eq!(
        u64::try_from(bytes.len()).expect("the file fits in a u64") % ALIGNMENT_UNIT,
        0
    );

    BatchFixture {
        bytes,
        states,
        commit_ends,
        batch_starts,
    }
}

#[test]
fn a_full_write_is_aligned_and_commits_an_empty_batch() {
    let bytes = full_write(&Knowledge::empty());

    assert_eq!(bytes.len(), 4096);
    assert_eq!(
        u64::try_from(bytes.len()).expect("the file fits in a u64") % ALIGNMENT_UNIT,
        0
    );

    let base_length = u64::from_le_bytes(
        bytes[32..40]
            .try_into()
            .expect("the base length has eight bytes"),
    );
    let commit_start =
        usize::try_from(64 + base_length).expect("the commit record fits in a usize");

    assert_eq!(bytes[commit_start], COMMIT_RECORD_KIND);
    assert_eq!(&bytes[commit_start + 1..commit_start + 33], &checksum(&[]));
    assert!(bytes[commit_start + 33..].iter().all(|&byte| byte == 0));
}

#[test]
fn round_trips_a_full_write_and_several_batches() {
    let fixture = batch_fixture();

    for &start in &fixture.batch_starts[1..] {
        assert_eq!(start % ALIGNMENT_UNIT, 0);
    }

    let expected = fixture.states.last().expect("the fixture has states");

    let parsed =
        FileFormatApi::read_knowledge(&fixture.bytes).expect("the knowledge base is parseable");
    assert_eq!(parsed.map, expected.map);

    let recovered = FileFormatApi::recover_knowledge(&fixture.bytes)
        .expect("the knowledge base is recoverable");
    assert_eq!(recovered.knowledge.map, expected.map);
    assert_eq!(
        recovered.committed_end,
        u64::try_from(fixture.bytes.len()).expect("the file fits in a u64")
    );
    assert_eq!(recovered.discarded, None);
    assert_eq!(recovered.unframed_log_checksum, None);
}

#[test]
fn recovers_the_last_committed_batch_for_every_cut() {
    let fixture = batch_fixture();
    let end = u64::try_from(fixture.bytes.len()).expect("the file fits in a u64");

    // Cuts inside the header or the base are fatal, not recoverable.
    for cut in 0..fixture.batch_starts[0] {
        let prefix = &fixture.bytes[..usize::try_from(cut).expect("the cut fits in a usize")];
        assert!(
            FileFormatApi::recover_knowledge(prefix).is_err(),
            "cut {cut}"
        );
    }

    for cut in fixture.batch_starts[0]..=end {
        let truncated = &fixture.bytes[..usize::try_from(cut).expect("the cut fits in a usize")];
        let recovered =
            FileFormatApi::recover_knowledge(truncated).expect("the prefix is recoverable");

        let committed_count = fixture
            .commit_ends
            .iter()
            .filter(|&&commit_end| commit_end <= cut)
            .count();

        assert_eq!(
            recovered.knowledge.map, fixture.states[committed_count].map,
            "cut {cut}"
        );

        let expected_discarded = fixture
            .batch_starts
            .get(committed_count)
            .and_then(|&start| (cut > start).then_some(start..cut));

        assert_eq!(recovered.discarded, expected_discarded, "cut {cut}");
        assert_eq!(
            recovered.committed_end,
            expected_discarded.as_ref().map_or(cut, |range| range.start),
            "cut {cut}"
        );
    }

    for cut in fixture.batch_starts[0]..=end {
        let cut = usize::try_from(cut).expect("the cut fits in a usize");
        let mut zero_filled = fixture.bytes[..cut].to_vec();
        zero_filled.resize(fixture.bytes.len(), 0);

        let recovered = FileFormatApi::recover_knowledge(&zero_filled)
            .expect("the zero-filled file is recoverable");

        let cut = u64::try_from(cut).expect("the cut fits in a u64");
        let committed_count = fixture
            .commit_ends
            .iter()
            .filter(|&&commit_end| commit_end <= cut)
            .count();

        assert_eq!(
            recovered.knowledge.map, fixture.states[committed_count].map,
            "zero-filled cut {cut}"
        );

        let expected_discarded = match fixture.batch_starts.get(committed_count) {
            // No batch follows: the zeros are only padding.
            None => None,
            // The cut is inside the next commit record, so its kind byte is
            // still present and the zeroed hash does not match.
            Some(&region_start) if cut > region_start => Some(region_start..end),
            // The cut is in (or before) the next batch, so the zeros are
            // harmless padding up to the next boundary and the zeroed batch
            // that follows is discarded.
            Some(_) => {
                let last_committed_position = if committed_count == 0 {
                    fixture.batch_starts[0]
                } else {
                    fixture.commit_ends[committed_count - 1]
                };
                let next_boundary =
                    last_committed_position.div_ceil(ALIGNMENT_UNIT) * ALIGNMENT_UNIT;

                (next_boundary < end).then_some(next_boundary..end)
            }
        };

        assert_eq!(
            recovered.discarded, expected_discarded,
            "zero-filled cut {cut}"
        );
        assert_eq!(
            recovered.committed_end,
            expected_discarded.as_ref().map_or(end, |range| range.start),
            "zero-filled cut {cut}"
        );
    }
}

#[test]
fn a_changed_byte_discards_its_batch_and_all_later_batches() {
    let mut fixture = batch_fixture();
    let batch_start = usize::try_from(fixture.batch_starts[2]).expect("the offset fits in a usize");
    fixture.bytes[batch_start + 10] ^= 0xFF;

    let recovered = FileFormatApi::recover_knowledge(&fixture.bytes)
        .expect("the file is recoverable up to the changed byte");

    assert_eq!(recovered.knowledge.map, fixture.states[2].map);
    assert_eq!(
        recovered.discarded,
        Some(
            fixture.batch_starts[2]
                ..u64::try_from(fixture.bytes.len()).expect("the file fits in a u64")
        )
    );
    assert_eq!(recovered.committed_end, fixture.batch_starts[2]);

    assert!(matches!(
        FileFormatApi::read_knowledge(&fixture.bytes),
        Err(ParseError::CommitRecordMismatch)
    ));
}

#[test]
fn the_strict_reader_rejects_uncommitted_tails_and_invalid_commit_records() {
    let fixture = batch_fixture();

    let mut uncommitted = fixture.bytes.clone();
    uncommitted.extend_from_slice(&atom_record(STATEMENT_CHANGE_ADD, 7, 8));
    assert!(matches!(
        FileFormatApi::read_knowledge(&uncommitted),
        Err(ParseError::ChangesNotFollowedByCommitRecord)
    ));

    let third_batch_start = fixture.batch_starts[3];
    let third_records_end = third_batch_start + ATOM_CHANGE_RECORD_LENGTH;

    let mut truncated = fixture.bytes.clone();
    truncated.truncate(usize::try_from(third_records_end + 10).expect("the cut fits in a usize"));
    assert!(matches!(
        FileFormatApi::read_knowledge(&truncated),
        Err(ParseError::TruncatedCommitRecord)
    ));

    let mut corrupted = fixture.bytes.clone();
    corrupted[usize::try_from(third_records_end + 1).expect("the offset fits in a usize")] ^= 0xFF;
    assert!(matches!(
        FileFormatApi::read_knowledge(&corrupted),
        Err(ParseError::CommitRecordMismatch)
    ));
}

#[test]
fn reads_a_legacy_log_that_ends_at_the_end_of_the_file() {
    let mut records = atom_record(STATEMENT_CHANGE_ADD, 1, 2);
    records.extend_from_slice(&atom_record(STATEMENT_CHANGE_ADD, 3, 4));

    let bytes = legacy_file(&records);
    let expected_end = 64 + u64::try_from(records.len()).expect("the records fit in a u64");

    let recovered =
        FileFormatApi::recover_knowledge(&bytes).expect("the legacy file is recoverable");

    assert_eq!(recovered.committed_end, expected_end);
    assert_eq!(recovered.discarded, None);
    assert_eq!(recovered.unframed_log_checksum, Some(checksum(&records)));

    let parsed = FileFormatApi::read_knowledge(&bytes)
        .expect("a complete legacy log is accepted by the strict reader");
    assert_eq!(parsed.map.len(), 2);
    assert!(parsed.map.contains_key(&Atom(1)));
    assert!(parsed.map.contains_key(&Atom(3)));
}

#[test]
fn reads_an_empty_legacy_log() {
    let bytes = legacy_file(&[]);

    assert_eq!(bytes.len(), 64);

    let recovered =
        FileFormatApi::recover_knowledge(&bytes).expect("the legacy file is recoverable");

    assert_eq!(recovered.committed_end, 64);
    assert_eq!(recovered.discarded, None);
    assert_eq!(recovered.unframed_log_checksum, Some(checksum(&[])));

    let parsed = FileFormatApi::read_knowledge(&bytes).expect("the strict reader accepts the file");
    assert!(parsed.map.is_empty());
}

#[test]
fn discards_an_incomplete_legacy_record() {
    let complete = atom_record(STATEMENT_CHANGE_ADD, 1, 2);
    let mut bytes = legacy_file(&complete);
    let discarded_from = u64::try_from(bytes.len()).expect("the file fits in a u64");
    bytes.extend_from_slice(&atom_record(STATEMENT_CHANGE_ADD, 3, 4)[..5]);

    let recovered =
        FileFormatApi::recover_knowledge(&bytes).expect("the complete prefix is recoverable");

    assert_eq!(recovered.knowledge.map.len(), 1);
    assert_eq!(recovered.committed_end, discarded_from);
    assert_eq!(
        recovered.discarded,
        Some(discarded_from..u64::try_from(bytes.len()).expect("the file fits in a u64"))
    );
    assert_eq!(recovered.unframed_log_checksum, Some(checksum(&complete)));

    assert!(matches!(
        FileFormatApi::read_knowledge(&bytes),
        Err(ParseError::ChangesNotFollowedByCommitRecord)
    ));
}

#[test]
fn reads_a_legacy_log_followed_by_an_adoption_commit_and_a_batch() {
    let add_three = statement(3, Object::Atom(Atom(4)));
    let remove_one = statement(1, Object::Atom(Atom(2)));

    let mut legacy_records = atom_record(STATEMENT_CHANGE_ADD, 1, 2);
    legacy_records.extend_from_slice(&atom_record(STATEMENT_CHANGE_ADD, 3, 4));

    let mut bytes = legacy_file(&legacy_records);
    let legacy_end = u64::try_from(bytes.len()).expect("the file fits in a u64");

    FileFormatApi::write_commit_record_for_checksum(checksum(&legacy_records), &mut bytes);
    assert_eq!(
        bytes[usize::try_from(legacy_end).expect("the offset fits in a usize")],
        COMMIT_RECORD_KIND
    );

    // `bytes` starts at file offset 0, so the padding and the batch alignment
    // are relative to the start of the whole file.
    FileFormatApi::pad_to_alignment(0, &mut bytes);
    FileFormatApi::change_knowledge_incremental(
        [StatementChange::Remove(&remove_one)].into_iter(),
        0,
        &mut bytes,
    );

    let recovered =
        FileFormatApi::recover_knowledge(&bytes).expect("the upgraded legacy file is recoverable");

    assert_eq!(
        recovered.committed_end,
        u64::try_from(bytes.len()).expect("the file fits in a u64")
    );
    assert_eq!(recovered.discarded, None);
    assert_eq!(recovered.unframed_log_checksum, None);

    let mut expected = Knowledge::empty();
    expected.add_statement(add_three);

    assert_eq!(recovered.knowledge.map, expected.map);

    let parsed = FileFormatApi::read_knowledge(&bytes).expect("the strict reader accepts the file");
    assert_eq!(parsed.map, expected.map);
}
