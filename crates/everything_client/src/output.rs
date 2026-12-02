//! Panic-free standard output writing.
//!
//! `print!` and `println!` panic when stdout is closed. A closed pipe is a
//! normal end of output (for example `everything_client ... | head`), so this
//! module treats [`std::io::ErrorKind::BrokenPipe`] as success.

use std::io::{self, Write};

/// Writes bytes to stdout and flushes.
///
/// A closed stdout is treated as success because the reader no longer wants
/// the output. Any other error is returned so the caller can report it.
pub fn write(bytes: &[u8]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut stdout = stdout.lock();

    match stdout.write_all(bytes).and_then(|()| stdout.flush()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(error),
    }
}

/// Writes one line to stdout.
pub fn line(text: &str) -> io::Result<()> {
    let mut bytes = Vec::with_capacity(text.len() + 1);
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(b'\n');

    write(&bytes)
}
