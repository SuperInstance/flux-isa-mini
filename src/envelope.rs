//! The envelope around a program that says which FLUX version it is for.
//!
//! The five FLUX versions use the same opcode numbers for different things.
//! The envelope goes around [`encode::encode`]'s bytes and renumbers nothing.
//! Like the rest of the crate it allocates nothing: [`seal`] writes into your
//! buffer and [`open`] borrows from your bytes. Specification:
//! <https://github.com/SuperInstance/flux-isa/blob/main/docs/ENVELOPE.md>
//!
//! | Offset | Size | What |
//! |---|---|---|
//! | 0 | 4 | `89 46 4C 58` |
//! | 4 | 1 | envelope version: 1 |
//! | 5 | 1 | dialect |
//! | 6 | 2 | zero |
//! | 8 | 4 | payload length, little-endian |
//! | 12 | 4 | CRC-32 of bytes 4 to 11 and the payload, little-endian |
//! | 16 | | payload |
//!
//! The CRC finds accidents, not attackers.

use core::fmt;

use crate::encode;
use crate::instruction::{FluxInstruction, FLUX_INSTRUCTION_SIZE};
use crate::vm::FluxError;

/// First four bytes of every envelope.
pub const MAGIC: [u8; 4] = [0x89, b'F', b'L', b'X'];
/// Envelope version written and read here.
pub const VERSION: u8 = 1;
/// The dialect of this crate.
pub const DIALECT: u8 = 5;
/// Bytes before the payload.
pub const HEADER_SIZE: usize = 16;

/// Why [`seal`] or [`open`] refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeError {
    NotAnEnvelope,
    UnsupportedVersion(u8),
    /// Bytes 6 and 7 are not zero.
    NotZero,
    /// A program for another FLUX version: its dialect number.
    WrongDialect(u8),
    /// More or fewer bytes than the envelope says.
    WrongLength,
    BadCrc,
    /// A sound envelope around a bad program.
    Payload(FluxError),
    /// [`seal`] needs [`sealed_len`] bytes.
    BufferTooSmall,
    /// More than 65535 instructions.
    TooManyInstructions,
}

impl fmt::Display for EnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::NotAnEnvelope => f.write_str("not a FLUX envelope"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported envelope version {v}"),
            Self::NotZero => f.write_str("bytes 6 and 7 of the envelope are not zero"),
            Self::WrongDialect(d) => write!(
                f,
                "program is for dialect {d} ({}), this is {DIALECT} (mini)",
                dialect_name(d)
            ),
            Self::WrongLength => {
                f.write_str("wrong length: more or fewer bytes than the envelope says")
            }
            Self::BadCrc => f.write_str("CRC does not match: the program is damaged"),
            Self::Payload(e) => write!(f, "bad program in a sound envelope: {e:?}"),
            Self::BufferTooSmall => f.write_str("buffer too small"),
            Self::TooManyInstructions => f.write_str("too many instructions"),
        }
    }
}

/// The name of a dialect number.
pub fn dialect_name(dialect: u8) -> &'static str {
    match dialect {
        1 => "python",
        2 => "std",
        3 => "edge",
        4 => "c",
        5 => "mini",
        _ => "unknown",
    }
}

/// Bytes a sealed program of `count` instructions takes.
pub const fn sealed_len(count: usize) -> usize {
    // 4 is the payload's own header: "FL" and the count.
    HEADER_SIZE + 4 + count * FLUX_INSTRUCTION_SIZE
}

/// The zlib CRC-32 of the two slices one after the other. No table: flash and
/// RAM are worth more here than speed.
fn crc32(head: &[u8], payload: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in head.iter().chain(payload) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Put the envelope around a program, into `buf`. Returns the bytes written.
pub fn seal(instructions: &[FluxInstruction], buf: &mut [u8]) -> Result<usize, EnvelopeError> {
    if instructions.len() > usize::from(u16::MAX) {
        return Err(EnvelopeError::TooManyInstructions);
    }
    let total = sealed_len(instructions.len());
    let out = buf.get_mut(..total).ok_or(EnvelopeError::BufferTooSmall)?;
    let (head, payload) = out.split_at_mut(HEADER_SIZE);
    encode::encode(instructions, payload);
    head[..4].copy_from_slice(&MAGIC);
    head[4..8].copy_from_slice(&[VERSION, DIALECT, 0, 0]);
    // At most 4 + 65535 × 24, which fits.
    head[8..12].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    let crc = crc32(&head[4..12], payload);
    head[12..16].copy_from_slice(&crc.to_le_bytes());
    Ok(total)
}

/// Take a sealed program out of its envelope. The instructions are borrowed
/// from `bytes`. Never accepts a bare program.
pub fn open(bytes: &[u8]) -> Result<&[FluxInstruction], EnvelopeError> {
    if bytes.len() < HEADER_SIZE {
        return Err(EnvelopeError::WrongLength);
    }
    let (head, payload) = bytes.split_at(HEADER_SIZE);
    if head[..4] != MAGIC {
        return Err(EnvelopeError::NotAnEnvelope);
    }
    if head[4] != VERSION {
        return Err(EnvelopeError::UnsupportedVersion(head[4]));
    }
    if head[6..8] != [0, 0] {
        return Err(EnvelopeError::NotZero);
    }
    if head[5] != DIALECT {
        return Err(EnvelopeError::WrongDialect(head[5]));
    }
    let length = u32::from_le_bytes([head[8], head[9], head[10], head[11]]);
    // Not `as usize`: a `usize` can be narrower than the length field.
    if u32::try_from(payload.len()) != Ok(length) {
        return Err(EnvelopeError::WrongLength);
    }
    let crc = u32::from_le_bytes([head[12], head[13], head[14], head[15]]);
    if crc32(&head[4..12], payload) != crc {
        return Err(EnvelopeError::BadCrc);
    }
    let instructions = encode::decode(payload).map_err(EnvelopeError::Payload)?;
    // `decode` ignores bytes after the last instruction. They are not part of
    // any program, so refuse them here.
    if payload.len() != 4 + instructions.len() * FLUX_INSTRUCTION_SIZE {
        return Err(EnvelopeError::Payload(FluxError::InvalidInstruction(0)));
    }
    Ok(instructions)
}
