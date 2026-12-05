use std::ops::Range;

use everything::{
    knowledge::{Knowledge, Properties, Statement},
    model::{
        Atom, ByteComposite, BytesComposite, CharacterComposite, Composite, Construction, Object,
        TextComposite,
    },
    num_bigint::{BigInt, BigUint, Sign},
};
use scursor::ReadCursor;
use zerocopy::TryFromBytes;

use crate::format::{
    DiscardReason, FILE_HEADER_LENGTH, ParseError, RecoveredKnowledge,
    ext::ReadCursorExt,
    u64_to_usize,
    v1::{
        ALIGNMENT_UNIT, COMMIT_RECORD_KIND, COMMIT_RECORD_LENGTH, MappedKnowledgeBaseContent,
        ObjectType, PAYLOAD_HEADER_LENGTH, STATEMENT_CHANGE_ADD, STATEMENT_CHANGE_REMOVE,
        StatementChangeKind,
    },
};

#[cfg(test)]
mod tests;

#[cfg_attr(not(test), allow(dead_code))]
pub fn parse_knowledge(bytes: &[u8]) -> Result<Knowledge, ParseError> {
    let recovered = recover_knowledge(bytes)?;

    if recovered.discarded.is_some() {
        return Err(recovered
            .discard_reason
            .unwrap_or(DiscardReason::ChangesNotFollowedByCommitRecord)
            .into_parse_error());
    }

    Ok(recovered.knowledge)
}

/// Reads as much as possible from a version 1 payload.
///
/// The offsets in the returned value are file offsets, i.e. they include the
/// 32-byte file header that precedes the payload.
pub fn recover_knowledge(bytes: &[u8]) -> Result<RecoveredKnowledge, ParseError> {
    let file: &MappedKnowledgeBaseContent = MappedKnowledgeBaseContent::try_ref_from_bytes(bytes)
        .map_err(|_| ParseError::ContentIsTooShortForV1)?;

    let base_length_in_bytes = file.base_length_in_bytes.get();

    let (base, change_log) = file
        .data
        .split_at_checked(u64_to_usize(base_length_in_bytes))
        .ok_or(ParseError::ContentIsTooShortForV1)?;

    let mut knowledge = Knowledge::empty();

    collect_base(base, &mut knowledge)?;

    let change_log_file_offset = FILE_HEADER_LENGTH + PAYLOAD_HEADER_LENGTH + base_length_in_bytes;

    Ok(recover_changes(
        change_log,
        change_log_file_offset,
        knowledge,
    ))
}

fn parse_atom(cursor: &mut ReadCursor) -> Result<Atom, ParseError> {
    let atom_id = cursor
        .read_u128_le()
        .map_err(|_| ParseError::ContentIsTooShortForAtom)?;

    Ok(Atom(atom_id))
}

fn parse_object(cursor: &mut ReadCursor) -> Result<Object, ParseError> {
    let raw_object_type = cursor
        .read_u8()
        .map_err(|_| ParseError::ContentIsTooShortForObject)?;

    let object_type =
        ObjectType::try_from(raw_object_type).map_err(|_| ParseError::InvalidObjectType {
            found: raw_object_type,
        })?;

    match object_type {
        ObjectType::Atom => Ok(Object::Atom(parse_atom(cursor)?)),
        ObjectType::Zero => Ok(Object::Atom(Atom::ZERO)),
        ObjectType::PositiveInteger => {
            let uint = parse_unsigned_non_zero_integer(cursor)?;

            Ok(Object::new_integer(BigInt::from_biguint(Sign::Plus, uint)))
        }
        ObjectType::NegativeInteger => {
            let uint = parse_unsigned_non_zero_integer(cursor)?;

            Ok(Object::new_integer(BigInt::from_biguint(Sign::Minus, uint)))
        }
        ObjectType::Construction => Ok(Object::Construction(parse_construction(cursor)?)),
        ObjectType::Character1 => {
            let byte = cursor
                .read_u8()
                .map_err(|_| ParseError::ContentIsTooShortForObject)?;

            let character =
                char::try_from(u32::from(byte)).map_err(|_| ParseError::InvalidCharacter {
                    found: u32::from(byte),
                })?;

            Ok(Object::Composite(Composite::Character(
                CharacterComposite {
                    representing: character,
                },
            )))
        }
        ObjectType::Character2 => {
            let read_bytes: [u8; 2] = cursor
                .read_array()
                .map_err(|_| ParseError::ContentIsTooShortForObject)?;

            let code_point = u32::from_le_bytes([read_bytes[0], read_bytes[1], 0, 0]);

            let character = char::try_from(code_point)
                .map_err(|_| ParseError::InvalidCharacter { found: code_point })?;

            Ok(Object::Composite(Composite::Character(
                CharacterComposite {
                    representing: character,
                },
            )))
        }
        ObjectType::Character3 => {
            let read_bytes: [u8; 3] = cursor
                .read_array()
                .map_err(|_| ParseError::ContentIsTooShortForObject)?;

            let code_point = u32::from_le_bytes([read_bytes[0], read_bytes[1], read_bytes[2], 0]);

            let character = char::try_from(code_point)
                .map_err(|_| ParseError::InvalidCharacter { found: code_point })?;

            Ok(Object::Composite(Composite::Character(
                CharacterComposite {
                    representing: character,
                },
            )))
        }
        ObjectType::Character4 => {
            let read_bytes: [u8; 4] = cursor
                .read_array()
                .map_err(|_| ParseError::ContentIsTooShortForObject)?;

            let code_point = u32::from_le_bytes(read_bytes);

            let character = char::try_from(code_point)
                .map_err(|_| ParseError::InvalidCharacter { found: code_point })?;

            Ok(Object::Composite(Composite::Character(
                CharacterComposite {
                    representing: character,
                },
            )))
        }
        ObjectType::Text => Ok(Object::Composite(Composite::Text(parse_text(cursor)?))),
        ObjectType::Bytes => Ok(Object::Composite(Composite::Bytes(parse_bytes(cursor)?))),
        ObjectType::Composite => Ok(Object::Composite(parse_composite(cursor)?)),
        ObjectType::Byte => Ok(Object::Composite(Composite::Byte(parse_byte(cursor)?))),
    }
}

fn parse_unsigned_non_zero_integer(cursor: &mut ReadCursor) -> Result<BigUint, ParseError> {
    let length = cursor
        .read_leb128_u64()
        .map_err(|_| ParseError::InvalidIntegerLength)?;

    let bytes = cursor
        .read_bytes(u64_to_usize(length))
        .map_err(|_| ParseError::ContentTooShortForInteger)?;

    let uint = BigUint::from_bytes_le(bytes);

    if uint == BigUint::ZERO {
        Err(ParseError::InvalidIntegerEncodingFound0)
    } else {
        Ok(uint)
    }
}

/// Parses a construction: the constructor object followed by the value object.
fn parse_construction(cursor: &mut ReadCursor) -> Result<Construction, ParseError> {
    let constructor = parse_object(cursor)?;
    let value = parse_object(cursor)?;

    Ok(Construction::new(constructor, value))
}

fn parse_statement(cursor: &mut ReadCursor) -> Result<Statement, ParseError> {
    let atom = parse_atom(cursor)?;
    let is_object = parse_object(cursor)?;

    Ok(Statement {
        atom,
        object: is_object,
    })
}

fn parse_composite(cursor: &mut ReadCursor) -> Result<Composite, ParseError> {
    let value_count = cursor
        .read_leb128_u64()
        .map_err(|_| ParseError::InvalidCompositeValueCount)?;

    let mut properties = Vec::new();

    for _ in 0..value_count {
        properties.push(parse_object(cursor)?);
    }

    Ok(Composite::from(properties.as_mut_slice()))
}

/// Parses the properties of a subject: a LEB128 count followed by that many objects.
fn parse_properties(cursor: &mut ReadCursor) -> Result<Properties, ParseError> {
    let property_count = cursor
        .read_leb128_u64()
        .map_err(|_| ParseError::InvalidCompositeValueCount)?;

    let mut properties = Properties::empty();

    for _ in 0..property_count {
        properties.insert(parse_object(cursor)?);
    }

    Ok(properties)
}

/// Parses a text composite: a LEB128 length in bytes followed by that many bytes
/// of UTF-8 text.
fn parse_text(cursor: &mut ReadCursor) -> Result<TextComposite, ParseError> {
    let length_in_bytes = cursor
        .read_leb128_u64()
        .map_err(|_| ParseError::InvalidTextLength)?;

    let bytes = cursor
        .read_bytes(u64_to_usize(length_in_bytes))
        .map_err(|_| ParseError::ContentIsTooShortForText)?;

    let string = std::str::from_utf8(bytes).map_err(|_| ParseError::InvalidText)?;

    // A text composite is never empty (see `TextComposite::new`).
    TextComposite::new(string.into()).ok_or(ParseError::EmptyText)
}

/// Parses a bytes composite: a LEB128 length in bytes followed by that many raw
/// bytes.
fn parse_bytes(cursor: &mut ReadCursor) -> Result<BytesComposite, ParseError> {
    let length_in_bytes = cursor
        .read_leb128_u64()
        .map_err(|_| ParseError::InvalidBytesLength)?;

    let bytes = cursor
        .read_bytes(u64_to_usize(length_in_bytes))
        .map_err(|_| ParseError::ContentIsTooShortForBytes)?;

    // A bytes composite is never empty (see `BytesComposite::new`).
    BytesComposite::new(bytes).ok_or(ParseError::EmptyBytes)
}

/// Parses a byte composite: a single byte holding the eight bits of the composite.
fn parse_byte(cursor: &mut ReadCursor) -> Result<ByteComposite, ParseError> {
    let byte = cursor
        .read_u8()
        .map_err(|_| ParseError::ContentIsTooShortForObject)?;

    Ok(ByteComposite(byte))
}

fn collect_base(base: &[u8], knowledge: &mut Knowledge) -> Result<(), ParseError> {
    let mut cursor = ReadCursor::new(base);

    while cursor.remaining() > 0 {
        let atom = parse_atom(&mut cursor)?;
        let properties = parse_properties(&mut cursor)?;

        if !properties.is_empty() {
            knowledge.map.insert(atom, properties);
        }
    }

    Ok(())
}

/// Why the change record reader stopped.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum RecordStop {
    /// The next byte is a commit record.
    Commit,
    /// The change log ended.
    End,
    /// The next byte does not start a change record.
    Invalid,
    /// A change record is incomplete or invalid.
    Incomplete,
}

/// Reads change records until a commit record, the end of the data, or an
/// invalid or incomplete record.
///
/// The cursor is left at the first byte that is not part of a complete change
/// record.
fn read_change_records(
    cursor: &mut ReadCursor,
) -> (Vec<(StatementChangeKind, Statement)>, RecordStop) {
    let mut records = Vec::new();

    loop {
        let mut trial = *cursor;

        let kind = match trial.read_u8() {
            Ok(COMMIT_RECORD_KIND) => return (records, RecordStop::Commit),
            Ok(STATEMENT_CHANGE_ADD) => StatementChangeKind::Add,
            Ok(STATEMENT_CHANGE_REMOVE) => StatementChangeKind::Remove,
            Ok(_) => return (records, RecordStop::Invalid),
            Err(_) => return (records, RecordStop::End),
        };

        match parse_statement(&mut trial) {
            Ok(statement) => {
                records.push((kind, statement));
                *cursor = trial;
            }
            Err(_) => return (records, RecordStop::Incomplete),
        }
    }
}

fn apply_records(records: Vec<(StatementChangeKind, Statement)>, knowledge: &mut Knowledge) {
    for (kind, statement) in records {
        match kind {
            StatementChangeKind::Add => knowledge.add_statement(statement),
            StatementChangeKind::Remove => knowledge.remove_statement(&statement),
        }
    }
}

/// The state after reading the prefix of a change log: the legacy log and its
/// adoption commit.
struct RecoveredPrefix {
    p: u64,
    committed_end: u64,
    unframed_log_checksum: Option<[u8; 32]>,
    /// `Some` when reading stopped in the prefix, so no batch can follow.
    finished: Option<(Option<Range<u64>>, Option<DiscardReason>)>,
}

/// Recovers the change log that starts at `change_log_file_offset`.
///
/// The returned offsets are file offsets.
fn recover_changes(
    change_log: &[u8],
    change_log_file_offset: u64,
    mut knowledge: Knowledge,
) -> RecoveredKnowledge {
    let RecoveredPrefix {
        p,
        committed_end,
        unframed_log_checksum,
        finished,
    } = recover_prefix(change_log, change_log_file_offset, &mut knowledge);

    let (committed_end, discarded, discard_reason) = match finished {
        Some((discarded, discard_reason)) => (committed_end, discarded, discard_reason),
        None => recover_batches(
            change_log,
            change_log_file_offset,
            p,
            committed_end,
            &mut knowledge,
        ),
    };

    RecoveredKnowledge {
        knowledge,
        committed_end,
        unframed_log_checksum,
        discarded,
        discard_reason,
    }
}

fn recover_prefix(
    change_log: &[u8],
    change_log_file_offset: u64,
    knowledge: &mut Knowledge,
) -> RecoveredPrefix {
    let end_of_file = change_log_file_offset
        + u64::try_from(change_log.len()).expect("the change log fits in a u64");

    let byte = |offset: u64| change_log[u64_to_usize(offset - change_log_file_offset)];
    let range = |start: u64, end: u64| {
        &change_log[u64_to_usize(start - change_log_file_offset)
            ..u64_to_usize(end - change_log_file_offset)]
    };

    let mut p = change_log_file_offset;
    let mut committed_end = change_log_file_offset;
    let mut unframed_log_checksum = None;

    if p == end_of_file {
        // A file that ends right after the base is a legacy file with an empty
        // change log. Its first append still writes an adoption commit.
        return RecoveredPrefix {
            p,
            committed_end: end_of_file,
            unframed_log_checksum: Some(checksum(&[])),
            finished: Some((None, None)),
        };
    }

    let legacy =
        p < end_of_file && matches!(byte(p), STATEMENT_CHANGE_ADD | STATEMENT_CHANGE_REMOVE);

    if legacy {
        let mut cursor = ReadCursor::new(change_log);
        let (records, stop) = read_change_records(&mut cursor);

        apply_records(records, knowledge);

        p += u64::try_from(cursor.position()).expect("the change log fits in a u64");
        committed_end = p;
        unframed_log_checksum = Some(checksum(range(change_log_file_offset, p)));

        match stop {
            RecordStop::Commit => {}
            RecordStop::End => {
                // A legacy log that ends exactly after a complete record is
                // accepted: all of its records are committed.
                return RecoveredPrefix {
                    p,
                    committed_end,
                    unframed_log_checksum,
                    finished: Some((None, None)),
                };
            }
            RecordStop::Invalid | RecordStop::Incomplete => {
                return RecoveredPrefix {
                    p,
                    committed_end,
                    unframed_log_checksum,
                    finished: Some((
                        Some(p..end_of_file),
                        Some(DiscardReason::ChangesNotFollowedByCommitRecord),
                    )),
                };
            }
        }
    }

    if p < end_of_file && byte(p) == COMMIT_RECORD_KIND {
        // This is the adoption commit of a legacy log, or the commit record of
        // a full write.
        let commit_start = p;

        let finished = if end_of_file - commit_start < COMMIT_RECORD_LENGTH {
            Some((
                Some(commit_start..end_of_file),
                Some(DiscardReason::TruncatedCommitRecord),
            ))
        } else {
            let records = range(change_log_file_offset, commit_start);
            let stored = range(commit_start + 1, commit_start + COMMIT_RECORD_LENGTH);

            (checksum(records).as_slice() != stored).then_some((
                Some(commit_start..end_of_file),
                Some(DiscardReason::CommitRecordMismatch),
            ))
        };

        if let Some(finished) = finished {
            return RecoveredPrefix {
                p,
                committed_end,
                unframed_log_checksum,
                finished: Some(finished),
            };
        }

        p += COMMIT_RECORD_LENGTH;
        committed_end = p;
        // The legacy log is now covered by a commit record, so the writer must
        // not append another adoption commit.
        unframed_log_checksum = None;
    }

    RecoveredPrefix {
        p,
        committed_end,
        unframed_log_checksum,
        finished: None,
    }
}

/// Recovers the batches that follow the prefix.
///
/// Returns the committed end, the discarded range, and the reason for
/// discarding it.
fn recover_batches(
    change_log: &[u8],
    change_log_file_offset: u64,
    mut p: u64,
    mut committed_end: u64,
    knowledge: &mut Knowledge,
) -> (u64, Option<Range<u64>>, Option<DiscardReason>) {
    let end_of_file = change_log_file_offset
        + u64::try_from(change_log.len()).expect("the change log fits in a u64");

    let byte = |offset: u64| change_log[u64_to_usize(offset - change_log_file_offset)];
    let range = |start: u64, end: u64| {
        &change_log[u64_to_usize(start - change_log_file_offset)
            ..u64_to_usize(end - change_log_file_offset)]
    };

    let mut discarded = None;
    let mut discard_reason = None;

    loop {
        let padding_start = committed_end;

        while p < end_of_file && !p.is_multiple_of(ALIGNMENT_UNIT) && byte(p) == 0 {
            p += 1;
        }

        if p == end_of_file {
            // Padding may be cut short by the end of the file; nothing is lost.
            committed_end = p;
            break;
        }

        if !p.is_multiple_of(ALIGNMENT_UNIT) {
            // A non-zero byte inside the padding. Discard from the end of the
            // last commit record, not from after the zeros already skipped.
            discarded = Some(padding_start..end_of_file);
            discard_reason = Some(DiscardReason::NonZeroByteInPadding);
            break;
        }

        // The padding up to the boundary is committed.
        committed_end = p;

        let batch_start = p;
        let mut cursor = ReadCursor::new(range(p, end_of_file));
        let (records, stop) = read_change_records(&mut cursor);
        let records_end =
            p + u64::try_from(cursor.position()).expect("the change log fits in a u64");

        if stop != RecordStop::Commit {
            discarded = Some(batch_start..end_of_file);
            discard_reason = Some(DiscardReason::ChangesNotFollowedByCommitRecord);
            break;
        }

        if end_of_file - records_end < COMMIT_RECORD_LENGTH {
            discarded = Some(batch_start..end_of_file);
            discard_reason = Some(DiscardReason::TruncatedCommitRecord);
            break;
        }

        let stored = range(records_end + 1, records_end + COMMIT_RECORD_LENGTH);

        if checksum(range(batch_start, records_end)).as_slice() != stored {
            discarded = Some(batch_start..end_of_file);
            discard_reason = Some(DiscardReason::CommitRecordMismatch);
            break;
        }

        apply_records(records, knowledge);

        p = records_end + COMMIT_RECORD_LENGTH;
        committed_end = p;
    }

    (committed_end, discarded, discard_reason)
}

/// The BLAKE3-256 hash of `bytes`.
fn checksum(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}
