//! The decoder rejects malformed programs.

use flux_isa_mini::encode::{decode, encode};
use flux_isa_mini::instruction::FLUX_INSTRUCTION_SIZE;
use flux_isa_mini::{FluxError, FluxInstruction, FluxOpcode};

#[test]
fn decode_rejects_unknown_opcodes() {
    let program = [
        FluxInstruction::new(FluxOpcode::Load, 1.0, 0.0),
        FluxInstruction::new(FluxOpcode::Halt, 0.0, 0.0),
    ];
    let mut buf = [0u8; 4 + 2 * FLUX_INSTRUCTION_SIZE];
    encode(&program, &mut buf);

    for byte in 0..=255u8 {
        buf[4 + FLUX_INSTRUCTION_SIZE] = byte;
        match FluxOpcode::from_u8(byte) {
            Some(op) => assert_eq!(decode(&buf).unwrap()[1].opcode, op),
            None => assert_eq!(
                decode(&buf).unwrap_err(),
                FluxError::InvalidInstruction(byte)
            ),
        }
    }
}

#[test]
#[should_panic(expected = "too many instructions")]
fn encode_refuses_a_count_that_does_not_fit() {
    let program = vec![FluxInstruction::new(FluxOpcode::Nop, 0.0, 0.0); 65_536];
    let mut buf = vec![0u8; 4 + program.len() * FLUX_INSTRUCTION_SIZE];
    encode(&program, &mut buf);
}
