mod read;
mod write;

#[cfg(test)]
mod tests;

use everything::knowledge::Knowledge;
use num_enum::TryFromPrimitive;
use zerocopy::{FromBytes, Immutable, KnownLayout, little_endian::U64};

use crate::format::{FileFormatApiContract, ParseError, RecoveredKnowledge};

// Wire discriminants. Reading and writing must agree on these, so they
// are defined once here and referenced by both the enums and the writer.

const STATEMENT_CHANGE_ADD: u8 = 1;
const STATEMENT_CHANGE_REMOVE: u8 = 2;
const COMMIT_RECORD_KIND: u8 = 3;

/// The length of a commit record: its kind byte and a 32-byte BLAKE3 hash.
const COMMIT_RECORD_LENGTH: u64 = 33;

/// The alignment unit of the file format, measured from the start of the file.
const ALIGNMENT_UNIT: u64 = 4096;

/// The length of the version 1 payload header (base length and reserved bytes).
const PAYLOAD_HEADER_LENGTH: u64 = 32;

const OBJECT_TYPE_ATOM: u8 = 1;
const OBJECT_TYPE_ZERO: u8 = 2;
const OBJECT_TYPE_CONSTRUCTION: u8 = 3;
const OBJECT_TYPE_CHARACTER_1: u8 = 4;
const OBJECT_TYPE_CHARACTER_2: u8 = 5;
const OBJECT_TYPE_CHARACTER_3: u8 = 6;
const OBJECT_TYPE_CHARACTER_4: u8 = 7;
const OBJECT_TYPE_TEXT: u8 = 8;
const OBJECT_TYPE_BYTES: u8 = 9;
const OBJECT_TYPE_COMPOSITE: u8 = 10;
const OBJECT_TYPE_BYTE: u8 = 11;
const OBJECT_TYPE_POSITIVE_INTEGER: u8 = 12;
const OBJECT_TYPE_NEGATIVE_INTEGER: u8 = 13;

#[derive(Copy, Clone, PartialEq, Eq, Debug, TryFromPrimitive)]
#[repr(u8)]
enum StatementChangeKind {
    Add = STATEMENT_CHANGE_ADD,
    Remove = STATEMENT_CHANGE_REMOVE,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, TryFromPrimitive)]
#[repr(u8)]
enum ObjectType {
    Atom = OBJECT_TYPE_ATOM,
    Zero = OBJECT_TYPE_ZERO,
    PositiveInteger = OBJECT_TYPE_POSITIVE_INTEGER,
    NegativeInteger = OBJECT_TYPE_NEGATIVE_INTEGER,
    Construction = OBJECT_TYPE_CONSTRUCTION,
    Character1 = OBJECT_TYPE_CHARACTER_1,
    Character2 = OBJECT_TYPE_CHARACTER_2,
    Character3 = OBJECT_TYPE_CHARACTER_3,
    Character4 = OBJECT_TYPE_CHARACTER_4,
    Text = OBJECT_TYPE_TEXT,
    Bytes = OBJECT_TYPE_BYTES,
    Composite = OBJECT_TYPE_COMPOSITE,
    Byte = OBJECT_TYPE_BYTE,
}

#[derive(FromBytes, Immutable, KnownLayout)]
#[repr(C)]
struct MappedKnowledgeBaseContent {
    base_length_in_bytes: U64,
    _reserved: [u8; 24],
    data: [u8],
}

pub struct FileFormatApiV1;

impl FileFormatApiV1 {
    /// Writes the version 1 payload at `file_offset` in the file.
    pub(super) fn write_knowledge_at(knowledge: &Knowledge, file_offset: u64, out: &mut Vec<u8>) {
        write::write_knowledge(knowledge, file_offset, out);
    }

    pub(super) fn write_commit_record_for_checksum(checksum: [u8; 32], out: &mut Vec<u8>) {
        write::write_commit_record_for_checksum(checksum, out);
    }

    pub(super) fn pad_to_alignment(file_offset: u64, out: &mut Vec<u8>) {
        write::pad_to_alignment(file_offset, out);
    }
}

impl FileFormatApiContract for FileFormatApiV1 {
    fn read_knowledge(bytes: &[u8]) -> Result<Knowledge, ParseError> {
        read::parse_knowledge(bytes)
    }

    fn recover_knowledge(bytes: &[u8]) -> Result<RecoveredKnowledge, ParseError> {
        read::recover_knowledge(bytes)
    }

    fn write_knowledge(knowledge: &Knowledge, out: &mut Vec<u8>) {
        // A version 1 payload always starts after the 32-byte file header.
        Self::write_knowledge_at(knowledge, crate::format::FILE_HEADER_LENGTH, out);
    }

    fn change_knowledge_incremental<'a>(
        changes: impl Iterator<Item = crate::StatementChange<'a>>,
        file_offset: u64,
        out: &mut Vec<u8>,
    ) {
        write::change_knowledge_incremental(changes, file_offset, out);
    }
}
