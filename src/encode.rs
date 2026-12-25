//! Binary wire format — zero-copy decode, 2-byte magic.
//!
//! Wire layout:
//!   [0..2]   magic 0x464C ("FL")
//!   [2..4]   instruction count (u16 LE)
//!   [4..]    instruction array (24 bytes each)

use crate::instruction::{FluxInstruction, FLUX_INSTRUCTION_SIZE};
use crate::opcode::FluxOpcode;
use crate::vm::FluxError;

/// Wire magic: "FL" = 0x464C.
const MAGIC: [u8; 2] = [0x46, 0x4C];

/// Encode instructions into a byte buffer. Returns bytes written.
///
/// Panics if the buffer is too small (need at least 4 + count × 24 bytes)
/// or if there are more than 65535 instructions.
pub fn encode(instructions: &[FluxInstruction], buf: &mut [u8]) -> usize {
    let needed = 4 + instructions.len() * FLUX_INSTRUCTION_SIZE;
    assert!(buf.len() >= needed, "encode buffer too small");

    assert!(
        instructions.len() <= u16::MAX as usize,
        "too many instructions for the wire format"
    );

    buf[0] = MAGIC[0];
    buf[1] = MAGIC[1];
    let count = instructions.len() as u16;
    buf[2] = count as u8;
    buf[3] = (count >> 8) as u8;

    let src = unsafe {
        core::slice::from_raw_parts(
            instructions.as_ptr() as *const u8,
            instructions.len() * FLUX_INSTRUCTION_SIZE,
        )
    };
    buf[4..4 + src.len()].copy_from_slice(src);
    needed
}

/// Decode a byte buffer as FLUX instructions — zero-copy.
///
/// Returns a slice of `FluxInstruction` pointing into the original buffer.
/// Rejects malformed programs. Any buffer alignment is accepted.
pub fn decode(buf: &[u8]) -> Result<&[FluxInstruction], FluxError> {
    if buf.len() < 4 {
        return Err(FluxError::InvalidInstruction(0));
    }
    if buf[0] != MAGIC[0] || buf[1] != MAGIC[1] {
        return Err(FluxError::InvalidInstruction(buf[0]));
    }
    let count = u16::from_le_bytes([buf[2], buf[3]]) as usize;
    let data_start = 4;
    let data_len = count * FLUX_INSTRUCTION_SIZE;
    if buf.len() < data_start + data_len {
        return Err(FluxError::InvalidInstruction(0));
    }

    // Every opcode byte must name an opcode before the bytes are treated as
    // instructions: any other value is not a valid `FluxOpcode`.
    let data = &buf[data_start..data_start + data_len];
    for instruction in data.chunks_exact(FLUX_INSTRUCTION_SIZE) {
        if FluxOpcode::from_u8(instruction[0]).is_none() {
            return Err(FluxError::InvalidInstruction(instruction[0]));
        }
    }

    // Safety: `data` holds exactly `count` instructions of 24 bytes, the struct
    // is packed (alignment 1), its opcode bytes were checked above, and every
    // bit pattern is valid for the other fields. The slice borrows `buf`.
    let ptr = data.as_ptr() as *const FluxInstruction;
    Ok(unsafe { core::slice::from_raw_parts(ptr, count) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let instrs = [
            FluxInstruction::new(FluxOpcode::Load, 42.0, 0.0),
            FluxInstruction::new(FluxOpcode::Halt, 0.0, 0.0),
        ];
        let mut buf = [0u8; 128];
        let n = encode(&instrs, &mut buf);
        assert_eq!(n, 4 + 2 * FLUX_INSTRUCTION_SIZE);

        let decoded = decode(&buf[..n]).unwrap();
        assert_eq!(decoded.len(), 2);
    }
}
