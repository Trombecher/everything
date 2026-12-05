use everything::{
    knowledge::{Knowledge, Properties, Statement},
    model::{Atom, Composite, CompositeApi, NonZeroBigInt, Object, TextComposite},
    num_bigint::Sign,
};

use crate::{
    StatementChange,
    format::{
        leb128,
        v1::{
            ALIGNMENT_UNIT, COMMIT_RECORD_KIND, OBJECT_TYPE_ATOM, OBJECT_TYPE_BYTE,
            OBJECT_TYPE_BYTES, OBJECT_TYPE_CHARACTER_1, OBJECT_TYPE_CHARACTER_2,
            OBJECT_TYPE_CHARACTER_3, OBJECT_TYPE_CHARACTER_4, OBJECT_TYPE_COMPOSITE,
            OBJECT_TYPE_CONSTRUCTION, OBJECT_TYPE_NEGATIVE_INTEGER, OBJECT_TYPE_POSITIVE_INTEGER,
            OBJECT_TYPE_TEXT, OBJECT_TYPE_ZERO, STATEMENT_CHANGE_ADD, STATEMENT_CHANGE_REMOVE,
        },
    },
};

/// Writes the knowledge base content (the version 1 payload) to `out`.
///
/// Everything is written into the base. The change log consists of the commit
/// record for an empty batch followed by the zero padding up to the next
/// alignment boundary, so the full write always ends on a boundary.
///
/// `file_offset` is the file offset at which `out[0]` will be written.
pub(super) fn write_knowledge(knowledge: &Knowledge, file_offset: u64, out: &mut Vec<u8>) {
    // Reserve the base length and the reserved bytes (32 bytes in total).
    // The base length is filled in once the base has been written.
    let base_length_position = out.len();
    out.extend_from_slice(&[0_u8; 32]);

    let base_position = out.len();

    for (atom, properties) in &knowledge.map {
        write_atom(*atom, out);
        write_properties(properties, out);
    }

    let base_length_in_bytes =
        u64::try_from(out.len() - base_position).expect("the base fits in a u64");

    out[base_length_position..base_length_position + 8]
        .copy_from_slice(&base_length_in_bytes.to_le_bytes());

    // The full write commits an empty batch, so that a change log that starts
    // on a boundary can never be mistaken for a torn first batch.
    write_commit_record(out, &[]);
    pad_to_alignment(file_offset, out);
}

/// Writes a whole batch: the change records, their commit record, and the
/// padding up to the next alignment boundary.
///
/// `file_offset` is the file offset at which `out[0]` will be written. `out` may
/// already contain an adoption commit and its padding.
pub(super) fn change_knowledge_incremental<'a>(
    changes: impl Iterator<Item = StatementChange<'a>>,
    file_offset: u64,
    out: &mut Vec<u8>,
) {
    let records_start = out.len();
    let records_file_offset =
        file_offset + u64::try_from(records_start).expect("the output fits in a u64");

    assert!(
        records_file_offset.is_multiple_of(ALIGNMENT_UNIT),
        "a batch must start on an alignment boundary"
    );

    write_changes(changes, out);

    let batch_checksum = checksum(&out[records_start..]);
    write_commit_record_for_checksum(batch_checksum, out);
    pad_to_alignment(file_offset, out);
}

/// Appends a commit record for `records` to `out`.
pub(super) fn write_commit_record(out: &mut Vec<u8>, records: &[u8]) {
    write_commit_record_for_checksum(checksum(records), out);
}

/// Appends a commit record for an already computed checksum to `out`.
pub(super) fn write_commit_record_for_checksum(checksum: [u8; 32], out: &mut Vec<u8>) {
    out.push(COMMIT_RECORD_KIND);
    out.extend_from_slice(&checksum);
}

/// Appends zeros to `out` until `file_offset + out.len()` is a multiple of the
/// alignment unit.
pub(super) fn pad_to_alignment(file_offset: u64, out: &mut Vec<u8>) {
    let length = file_offset + u64::try_from(out.len()).expect("the output fits in a u64");

    if !length.is_multiple_of(ALIGNMENT_UNIT) {
        let padding = usize::try_from(ALIGNMENT_UNIT - length % ALIGNMENT_UNIT)
            .expect("the padding fits in a usize");

        out.resize(out.len() + padding, 0);
    }
}

/// The BLAKE3-256 hash of `bytes`.
fn checksum(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}

/// Appends the given statement changes to `out` as change records.
///
/// This writes only the records. It neither appends a commit record nor
/// padding, and never modifies the base.
pub(super) fn write_changes<'a>(
    changes: impl Iterator<Item = StatementChange<'a>>,
    out: &mut Vec<u8>,
) {
    for change in changes {
        match change {
            StatementChange::Add(statement) => {
                out.push(STATEMENT_CHANGE_ADD);
                write_statement(statement, out);
            }
            StatementChange::Remove(statement) => {
                out.push(STATEMENT_CHANGE_REMOVE);
                write_statement(statement, out);
            }
        }
    }
}

fn write_atom(atom: Atom, out: &mut Vec<u8>) {
    out.extend_from_slice(&atom.0.to_le_bytes());
}

fn write_statement(statement: &Statement, out: &mut Vec<u8>) {
    write_atom(statement.atom, out);
    write_object(&statement.object, out);
}

fn write_object(object: &Object, out: &mut Vec<u8>) {
    match object {
        Object::Atom(Atom::ZERO) => out.push(OBJECT_TYPE_ZERO),
        Object::Atom(atom) => {
            out.push(OBJECT_TYPE_ATOM);
            write_atom(*atom, out);
        }
        Object::Construction(construction) => {
            out.push(OBJECT_TYPE_CONSTRUCTION);
            write_object(&construction.constructor, out);
            write_object(&construction.value, out);
        }
        Object::Composite(composite) => write_composite_object(composite, out),
    }
}

/// Writes a composite that occurs as an object (a nested composite).
fn write_composite_object(composite: &Composite, out: &mut Vec<u8>) {
    match composite {
        Composite::Integer(integer) => write_integer(&integer.representing, out),
        Composite::Character(character) => write_character(character.representing, out),
        Composite::Byte(byte) => {
            out.push(OBJECT_TYPE_BYTE);
            out.push(byte.0);
        }
        Composite::Text(text) => {
            out.push(OBJECT_TYPE_TEXT);
            write_text(text, out);
        }
        Composite::Bytes(bytes) => {
            out.push(OBJECT_TYPE_BYTES);
            write_bytes(bytes.as_slice(), out);
        }
        Composite::OneConstruction(_) | Composite::Set(_) | Composite::Any(_) => {
            out.push(OBJECT_TYPE_COMPOSITE);
            write_composite_properties(composite, out);
        }
    }
}

/// Writes an integer composite: its sign and the magnitude of the represented
/// integer as an unsigned non-zero integer.
fn write_integer(integer: &NonZeroBigInt, out: &mut Vec<u8>) {
    let (sign, magnitude) = integer.get_as_ref().to_bytes_le();

    match sign {
        Sign::Plus => out.push(OBJECT_TYPE_POSITIVE_INTEGER),
        Sign::Minus => out.push(OBJECT_TYPE_NEGATIVE_INTEGER),
        Sign::NoSign => unreachable!("an integer composite never represents zero"),
    }

    write_unsigned_non_zero_integer(&magnitude, out);
}

/// Writes an unsigned non-zero integer: its length in bytes (LEB128) followed
/// by its little-endian content.
fn write_unsigned_non_zero_integer(magnitude: &[u8], out: &mut Vec<u8>) {
    leb128::write_leb128_u64(
        u64::try_from(magnitude.len()).expect("the integer fits in a u64"),
        out,
    );
    out.extend_from_slice(magnitude);
}

/// Writes a text composite: its length in bytes (LEB128) followed by its UTF-8
/// content.
fn write_text(text: &TextComposite, out: &mut Vec<u8>) {
    let content = text.as_str();

    leb128::write_leb128_u64(
        u64::try_from(content.len()).expect("the text fits in a u64"),
        out,
    );
    out.extend_from_slice(content.as_bytes());
}

/// Writes a bytes composite: its length in bytes (LEB128) followed by its raw
/// contents.
fn write_bytes(bytes: &[u8], out: &mut Vec<u8>) {
    leb128::write_leb128_u64(
        u64::try_from(bytes.len()).expect("the bytes fit in a u64"),
        out,
    );
    out.extend_from_slice(bytes);
}

/// Writes the properties of a composite, prefixed by their count.
fn write_composite_properties(composite: &Composite, out: &mut Vec<u8>) {
    leb128::write_leb128_u64(composite.size(), out);

    for property in composite.clone() {
        write_object(&property, out);
    }
}

/// Writes the properties of a subject, prefixed by their count.
fn write_properties(properties: &Properties, out: &mut Vec<u8>) {
    leb128::write_leb128_u64(properties.size(), out);

    for property in properties.clone() {
        write_object(&property, out);
    }
}

/// Writes a character using the smallest of the four character object types.
fn write_character(character: char, out: &mut Vec<u8>) {
    let bytes = u32::from(character).to_le_bytes();

    let significant_byte_count = bytes
        .iter()
        .rposition(|&byte| byte != 0)
        .map_or(1, |index| index + 1);

    match significant_byte_count {
        1 => {
            out.push(OBJECT_TYPE_CHARACTER_1);
            out.push(bytes[0]);
        }
        2 => {
            out.push(OBJECT_TYPE_CHARACTER_2);
            out.extend_from_slice(&bytes[..2]);
        }
        3 => {
            out.push(OBJECT_TYPE_CHARACTER_3);
            out.extend_from_slice(&bytes[..3]);
        }
        4 => {
            out.push(OBJECT_TYPE_CHARACTER_4);
            out.extend_from_slice(&bytes);
        }
        _ => unreachable!("a `u32` has at most four bytes"),
    }
}
