//! The decoder rejects malformed programs.

use flux_isa_mini::encode::{decode, encode};
use flux_isa_mini::instruction::FLUX_INSTRUCTION_SIZE;
use flux_isa_mini::{FluxError, FluxInstruction, FluxOpcode, FluxVm};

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

/// A broken sensor gives "not a number". No constraint may call that met.
#[test]
fn not_a_number_meets_no_constraint() {
    let run = |then: &[FluxInstruction]| {
        let mut program = vec![FluxInstruction::new(FluxOpcode::Load, f64::NAN, 0.0)];
        program.extend_from_slice(then);
        FluxVm::new().execute(&program)
    };
    let op = |op| FluxInstruction::new(op, 0.0, 0.0);
    let load = |x| FluxInstruction::new(FluxOpcode::Load, x, 0.0);
    assert_eq!(
        run(&[op(FluxOpcode::Assert)]).unwrap_err(),
        FluxError::ConstraintViolation
    );
    let satisfied =
        |r: Result<flux_isa_mini::FluxResult, FluxError>| r.unwrap().constraints_satisfied;
    assert!(!satisfied(run(&[op(FluxOpcode::Check)])));
    assert!(!satisfied(run(&[
        load(0.0),
        load(10.0),
        op(FluxOpcode::Validate)
    ])));
}
