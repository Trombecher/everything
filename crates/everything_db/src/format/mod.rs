#![forbid(unsafe_code)]

use std::ops::Range;

use everything::knowledge::Knowledge;
use num_enum::TryFromPrimitive;
use zerocopy::{FromBytes, Immutable, KnownLayout, little_endian::U32};

use crate::{StatementChange, format::v1::FileFormatApiV1};

mod ext;
mod leb128;
mod v1;

/// The length of the file header: the magic bytes followed by the version.
pub(crate) const FILE_HEADER_LENGTH: u64 = 32;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("invalid magic bytes")]
    InvalidMagicBytes,
    #[error("invalid version")]
    InvalidVersion,
    #[error("content is too short for the header")]
    ContentIsTooShortForHeader,
    #[error("content is too short for version 1 of the file format")]
    ContentIsTooShortForV1,
    #[error("content is too short for parsing an atom")]
    ContentIsTooShortForAtom,
    #[error("content is too short for parsing an object")]
    ContentIsTooShortForObject,
    #[error("invalid object type, found {found:02X}")]
    InvalidObjectType { found: u8 },
    #[error("invalid character code point, found {found:02X}")]
    InvalidCharacter { found: u32 },
    #[error("invalid composite value count")]
    InvalidCompositeValueCount,
    #[error("invalid text length")]
    InvalidTextLength,
    #[error("content is too short for parsing text")]
    ContentIsTooShortForText,
    #[error("text is not valid UTF-8")]
    InvalidText,
    #[error("text is empty")]
    EmptyText,
    #[error("invalid bytes length")]
    InvalidBytesLength,
    #[error("content is too short for parsing bytes")]
    ContentIsTooShortForBytes,
    #[error("bytes are empty")]
    EmptyBytes,
    #[error("content is too short for statement change")]
    ContentIsTooShortForStatementChange,
    #[error("expected statement change byte, found {found_byte:02X}")]
    InvalidStatementChange { found_byte: u8 },
    #[error("invalid integer length")]
    InvalidIntegerLength,
    #[error("content too short for integer")]
    ContentTooShortForInteger,
    #[error("invalid integer encoding, found 0")]
    InvalidIntegerEncodingFound0,
    #[error("the commit record is truncated")]
    TruncatedCommitRecord,
    #[error("the commit record does not match the changes it covers")]
    CommitRecordMismatch,
    #[error("changes are not followed by a commit record")]
    ChangesNotFollowedByCommitRecord,
    #[error("found a non-zero byte inside the padding")]
    NonZeroByteInPadding,
}

/// Knowledge read from a file together with the state of its change log.
pub struct RecoveredKnowledge {
    pub knowledge: Knowledge,
    /// The file offset just past the last committed byte, including the zero
    /// padding after the last valid commit record.
    pub committed_end: u64,
    /// The checksum the writer must put into the adoption commit record before
    /// appending the first batch to a legacy file.
    pub unframed_log_checksum: Option<[u8; 32]>,
    /// The file range that was ignored because it is not committed.
    pub discarded: Option<Range<u64>>,
    /// Why the discarded range was ignored. Used to turn a recovered file into a
    /// precise [`ParseError`] when a strict read is requested.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) discard_reason: Option<DiscardReason>,
}

/// The reason why a recovering read discarded the tail of a file.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum DiscardReason {
    TruncatedCommitRecord,
    CommitRecordMismatch,
    ChangesNotFollowedByCommitRecord,
    NonZeroByteInPadding,
}

impl DiscardReason {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn into_parse_error(self) -> ParseError {
        match self {
            Self::TruncatedCommitRecord => ParseError::TruncatedCommitRecord,
            Self::CommitRecordMismatch => ParseError::CommitRecordMismatch,
            Self::ChangesNotFollowedByCommitRecord => ParseError::ChangesNotFollowedByCommitRecord,
            Self::NonZeroByteInPadding => ParseError::NonZeroByteInPadding,
        }
    }
}

pub const MAGIC_BYTES: [u8; 28] = [
    // U128 LE everything file format atom
    189, 225, 166, 125, 187, 246, 207, 98, 45, 183, 146, 233, 93, 133, 161, 1, b'E', b'V', b'E',
    b'R', b'Y', b'T', b'H', b'I', b'N', b'G', b'K', b'B',
];

#[derive(Copy, Clone, PartialEq, Eq, Debug, TryFromPrimitive)]
#[repr(u32)]
pub enum Version {
    V1 = 1,
}

#[derive(FromBytes, KnownLayout, Immutable)]
#[repr(C)]
struct MappedKnowledgeBaseFile {
    pub header: MappedHeader,
    pub rest: [u8],
}

#[derive(FromBytes, KnownLayout, Immutable)]
#[repr(C)]
struct MappedHeader {
    pub magic_bytes: [u8; 28],
    pub version: U32,
}

impl Header {
    fn write(self, out: &mut Vec<u8>) {
        out.extend_from_slice(&MAGIC_BYTES);
        out.extend_from_slice(&(self.version as u32).to_le_bytes());
    }
}

impl MappedHeader {
    pub fn parse(&self) -> Result<Header, ParseError> {
        if self.magic_bytes != MAGIC_BYTES {
            return Err(ParseError::InvalidMagicBytes);
        }

        let version =
            Version::try_from(self.version.get()).map_err(|_| ParseError::InvalidVersion)?;

        Ok(Header { version })
    }
}

#[derive(Copy, Clone, Debug)]
struct Header {
    pub version: Version,
}

#[cfg(target_pointer_width = "64")]
#[must_use]
pub fn u64_to_usize(u: u64) -> usize {
    #[allow(clippy::cast_possible_truncation)]
    return u as usize;
}

pub struct FileFormatApi;

impl FileFormatApi {
    /// Appends a commit record for the given checksum to `out`.
    ///
    /// This is used during recovery to write the adoption commit record for a
    /// legacy change log before the first batch is appended.
    pub fn write_commit_record_for_checksum(checksum: [u8; 32], out: &mut Vec<u8>) {
        FileFormatApiV1::write_commit_record_for_checksum(checksum, out);
    }

    /// Appends zeros to `out` until `file_offset + out.len()` is a multiple of
    /// the alignment unit.
    ///
    /// `file_offset` is the file offset at which `out[0]` will be written.
    pub fn pad_to_alignment(file_offset: u64, out: &mut Vec<u8>) {
        FileFormatApiV1::pad_to_alignment(file_offset, out);
    }
}

impl FileFormatApiContract for FileFormatApi {
    fn read_knowledge(bytes: &[u8]) -> Result<Knowledge, ParseError> {
        let file = MappedKnowledgeBaseFile::ref_from_bytes(bytes)
            .map_err(|_| ParseError::ContentIsTooShortForHeader)?;

        let header = file.header.parse()?;

        match header.version {
            Version::V1 => FileFormatApiV1::read_knowledge(&file.rest),
        }
    }

    fn recover_knowledge(bytes: &[u8]) -> Result<RecoveredKnowledge, ParseError> {
        let file = MappedKnowledgeBaseFile::ref_from_bytes(bytes)
            .map_err(|_| ParseError::ContentIsTooShortForHeader)?;

        let header = file.header.parse()?;

        match header.version {
            Version::V1 => FileFormatApiV1::recover_knowledge(&file.rest),
        }
    }

    fn write_knowledge(knowledge: &Knowledge, out: &mut Vec<u8>) {
        // Latest
        let file_offset = u64::try_from(out.len()).expect("the output fits in a u64");
        Header {
            version: Version::V1,
        }
        .write(out);
        FileFormatApiV1::write_knowledge_at(knowledge, file_offset, out);
    }

    fn change_knowledge_incremental<'a>(
        changes: impl Iterator<Item = StatementChange<'a>>,
        file_offset: u64,
        out: &mut Vec<u8>,
    ) {
        // Latest
        FileFormatApiV1::change_knowledge_incremental(changes, file_offset, out);
    }
}

pub trait FileFormatApiContract {
    /// # Errors
    ///
    /// Returns a [`ParseError`] if the bytes are not a valid knowledge base
    /// file, including an uncommitted or corrupt change log tail.
    // The database always uses the recovering reader; the strict reader is part
    // of the format API and is exercised by the format tests.
    #[cfg_attr(not(test), allow(dead_code))]
    fn read_knowledge(bytes: &[u8]) -> Result<Knowledge, ParseError>;

    /// Recovers as much as possible from the bytes.
    ///
    /// Unlike [`Self::read_knowledge`], an uncommitted or corrupt change log
    /// tail is reported in [`RecoveredKnowledge::discarded`] instead of being an
    /// error.
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError`] if the header, the payload header, or the base
    /// cannot be parsed.
    fn recover_knowledge(bytes: &[u8]) -> Result<RecoveredKnowledge, ParseError>;

    fn write_knowledge(knowledge: &Knowledge, out: &mut Vec<u8>);

    /// Appends one batch to `out`: the change records, a commit record, and the
    /// zero padding up to the next alignment boundary.
    ///
    /// `file_offset` is the file offset at which `out[0]` will be written. The
    /// change records start at `file_offset + out.len()`, which must be a
    /// multiple of the alignment unit.
    ///
    /// # Panics
    ///
    /// Panics if the change records do not start on an alignment boundary.
    fn change_knowledge_incremental<'a>(
        changes: impl Iterator<Item = StatementChange<'a>>,
        file_offset: u64,
        out: &mut Vec<u8>,
    );
}
