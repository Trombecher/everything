use std::ffi::OsStr;

use crate::store::BlobId;

#[cfg(test)]
mod tests;

pub fn os_str_is_hash_directory(file_name: &OsStr) -> Option<u8> {
    let file_name = file_name.to_str()?;

    let [first_byte, second_byte] = file_name.as_bytes() else {
        return None;
    };

    let a = lower_ascii_hex_value(*first_byte)?;
    let b = lower_ascii_hex_value(*second_byte)?;

    Some((a << 4) | b)
}

pub fn lower_ascii_hex_value(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

pub fn hex_to_lower_ascii(hex: u8) -> u8 {
    if hex < 10 {
        hex + b'0'
    } else {
        hex - 10 + b'a'
    }
}

pub fn os_str_blob_id(file_name: &OsStr, prefix_1: u8, prefix_2: u8) -> Option<BlobId> {
    let file_name = file_name.to_str()?;

    if !str_is_blob_file_name(file_name, prefix_1, prefix_2) {
        return None;
    }

    file_name.parse().ok()
}

fn str_is_blob_file_name(file_name: &str, prefix_1: u8, prefix_2: u8) -> bool {
    let bytes = file_name.as_bytes();
    if bytes.len() != 64 {
        return false;
    }

    for &byte in bytes {
        if !matches!(byte, b'0'..=b'9' | b'a'..=b'f') {
            return false;
        }
    }

    bytes[0] == hex_to_lower_ascii(prefix_1 >> 4)
        && bytes[1] == hex_to_lower_ascii(prefix_1 & 0b1111)
        && bytes[2] == hex_to_lower_ascii(prefix_2 >> 4)
        && bytes[3] == hex_to_lower_ascii(prefix_2 & 0b1111)
}
