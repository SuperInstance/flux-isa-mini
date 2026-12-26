//! The envelope, against the vectors shared by the five FLUX versions.

use flux_isa_mini::encode;
use flux_isa_mini::envelope::{open, seal, sealed_len, EnvelopeError};
use flux_isa_mini::{FluxError, FluxInstruction, FluxOpcode as Op, FluxVm};

/// The file holds one vector to a line. This crate has no JSON reader.
fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let pattern = format!("\"{key}\": \"");
    line.split_once(&pattern)
        .map_or("", |(_, rest)| rest.split('"').next().unwrap())
}

/// (reader, why it is damaged or "", bytes)
fn vectors() -> Vec<(String, String, Vec<u8>)> {
    include_str!("../test-vectors/envelope.json")
        .lines()
        .filter(|line| line.contains("\"hex\""))
        .map(|line| {
            let hex = field(line, "hex");
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            (
                field(line, "reader").into(),
                field(line, "why").into(),
                bytes,
            )
        })
        .collect()
}

fn mine() -> Vec<u8> {
    vectors()
        .into_iter()
        .find(|v| v.0 == "mini" && v.1.is_empty())
        .unwrap()
        .2
}

/// Push two numbers, add, halt.
fn program() -> [FluxInstruction; 4] {
    [
        FluxInstruction::new(Op::Push, 2.0, 0.0),
        FluxInstruction::new(Op::Push, 3.0, 0.0),
        FluxInstruction::new(Op::Add, 0.0, 0.0),
        FluxInstruction::new(Op::Halt, 0.0, 0.0),
    ]
}

#[test]
fn seals_to_exactly_the_vector_and_opens_again() {
    let mut buf = [0xAAu8; 256];
    let n = seal(&program(), &mut buf).unwrap();
    assert_eq!(buf[..n], mine()[..]);
    assert_eq!(n, sealed_len(4));
    assert!(
        buf[n..].iter().all(|&b| b == 0xAA),
        "wrote past what it said"
    );

    let good = mine();
    let opened = open(&good).unwrap();
    assert_eq!(opened.len(), 4);
    let result = FluxVm::new().execute(opened).unwrap();
    assert_eq!(result.outputs[..result.output_count], [5.0]);
}

#[test]
fn a_buffer_too_small_is_an_error() {
    for size in 0..sealed_len(4) {
        let mut buf = vec![0u8; size];
        assert_eq!(
            seal(&program(), &mut buf),
            Err(EnvelopeError::BufferTooSmall),
            "{size}"
        );
    }
}

#[test]
fn more_instructions_than_the_payload_can_count_is_an_error() {
    let many = vec![program()[0]; 65536];
    let mut buf = vec![0u8; sealed_len(many.len())];
    assert_eq!(
        seal(&many, &mut buf),
        Err(EnvelopeError::TooManyInstructions)
    );
}

#[test]
fn refuses_the_other_four_and_says_which() {
    let mut refused = 0;
    for (reader, why, bytes) in vectors() {
        if reader == "mini" || !why.is_empty() {
            continue;
        }
        let error = open(&bytes).unwrap_err();
        assert_eq!(error, EnvelopeError::WrongDialect(bytes[5]));
        assert!(
            error.to_string().contains(&format!("({reader})")),
            "{error}"
        );
        refused += 1;
    }
    assert_eq!(refused, 4);
}

#[test]
fn refuses_every_damaged_vector_and_says_why() {
    let mut seen = 0;
    for (reader, why, bytes) in vectors() {
        if why.is_empty() {
            continue;
        }
        let error = open(&bytes).unwrap_err();
        if reader != "mini" {
            continue;
        }
        let expected = match why.as_str() {
            "magic" => EnvelopeError::NotAnEnvelope,
            "version" => EnvelopeError::UnsupportedVersion(2),
            "dialect" => EnvelopeError::WrongDialect(6),
            "reserved" => EnvelopeError::NotZero,
            "too_short" | "too_long" => EnvelopeError::WrongLength,
            "crc" => EnvelopeError::BadCrc,
            other => panic!("unknown kind of damage: {other}"),
        };
        assert_eq!(error, expected, "{why}");
        seen += 1;
    }
    assert_eq!(seen, 7);
}

#[test]
fn refuses_every_single_bit_flip() {
    let good = mine();
    for bit in 0..good.len() * 8 {
        let mut bad = good.clone();
        bad[bit / 8] ^= 1 << (bit % 8);
        assert!(open(&bad).is_err(), "bit {bit}");
    }
}

#[test]
fn refuses_every_shorter_prefix_and_never_the_bare_form() {
    let good = mine();
    for n in 0..good.len() {
        assert!(open(&good[..n]).is_err(), "{n} bytes");
    }
    let mut buf = [0u8; 256];
    let n = encode::encode(&program(), &mut buf);
    assert!(open(&buf[..n]).is_err());
}

#[test]
fn a_byte_left_over_in_the_payload_is_refused() {
    // Sound envelope, payload "FL", no instructions, one byte more.
    // The CRC-32 is zlib's, worked out outside this crate.
    let mut bytes = vec![0x89, 0x46, 0x4C, 0x58, 1, 5, 0, 0, 5, 0, 0, 0];
    bytes.extend_from_slice(&0x06A7E734u32.to_le_bytes());
    bytes.extend_from_slice(b"FL\0\0\0");
    assert_eq!(
        open(&bytes).unwrap_err(),
        EnvelopeError::Payload(FluxError::InvalidInstruction(0))
    );
}

#[test]
fn random_bytes_never_crash() {
    let mut state = 1u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let good = mine();
    for i in 0..100_000 {
        let mut junk: Vec<u8> = (0..next() % 64).map(|_| next() as u8).collect();
        if i % 2 == 0 {
            // A good start, so that the later checks are reached.
            let keep = next() as usize % 17;
            junk.splice(0..0, good[..keep].iter().copied());
        }
        assert!(open(&junk).is_err());
    }
}
