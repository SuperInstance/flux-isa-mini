//! Random programs through the decoder and the VM. Nothing may panic, and a
//! run can never take more steps than the program has instructions.
//! The generator is seeded, so a failure repeats.

use flux_isa_mini::encode::decode;
use flux_isa_mini::instruction::FLUX_INSTRUCTION_SIZE;
use flux_isa_mini::{FluxOpcode, FluxVm};

const PROGRAMS: u32 = 300_000;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> usize {
        (self.next() % n) as usize
    }

    fn operand(&mut self) -> f64 {
        const SPECIAL: [f64; 9] = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            f64::MAX,
            f64::MIN_POSITIVE,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        match self.below(3) {
            0 => f64::from_bits(self.next()),
            1 => SPECIAL[self.below(SPECIAL.len() as u64)],
            _ => self.below(20) as f64 - 5.0,
        }
    }

    fn opcode(&mut self) -> u8 {
        const KNOWN: [u8; 21] = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x10, 0x11, 0x12, 0x13, 0x14, 0x20, 0x21, 0x22, 0x23,
            0x30, 0x31, 0x32, 0x40, 0x41, 0xF0, 0xFF,
        ];
        match self.below(100) {
            0 => self.next() as u8,
            // Push often, or most programs underflow on the first instruction.
            1..=40 => 0x31,
            _ => KNOWN[self.below(KNOWN.len() as u64)],
        }
    }

    /// A wire-format program, sometimes damaged.
    fn program(&mut self) -> Vec<u8> {
        let count = if self.below(20) == 0 {
            self.below(200)
        } else {
            self.below(16)
        };
        let mut buf = vec![0x46, 0x4C];
        buf.extend_from_slice(&(count as u16).to_le_bytes());
        for _ in 0..count {
            let start = buf.len();
            buf.resize(start + FLUX_INSTRUCTION_SIZE, 0);
            buf[start] = self.opcode();
            for at in [start + 2, start + 10] {
                let value = self.operand();
                buf[at..at + 8].copy_from_slice(&value.to_le_bytes());
            }
        }
        if self.below(5) == 0 {
            for _ in 0..=self.below(4) {
                let at = self.below(buf.len() as u64);
                buf[at] = self.next() as u8;
            }
            if self.below(2) == 0 {
                buf.truncate(self.below(buf.len() as u64 + 1));
            }
        }
        buf
    }
}

#[test]
fn random_programs_never_panic() {
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    let mut vm = FluxVm::new();
    let (mut decoded, mut finished) = (0, 0);

    for _ in 0..PROGRAMS {
        let buf = rng.program();
        let Ok(program) = decode(&buf) else { continue };
        decoded += 1;
        for instr in program {
            assert!(FluxOpcode::from_u8(instr.opcode as u8).is_some());
        }
        // Half the time, start on whatever the last program left behind.
        if rng.below(2) == 0 {
            vm.reset();
        }
        if let Ok(result) = vm.execute(program) {
            finished += 1;
            assert!(result.steps_executed <= program.len());
            assert!(result.output_count <= result.outputs.len());
        }
    }

    println!("programs={PROGRAMS} decoded={decoded} ran_to_end={finished}");
    assert!(decoded > PROGRAMS / 2 && finished > PROGRAMS / 20);
}

#[test]
fn random_noise_never_panics() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..PROGRAMS {
        let mut buf = vec![0x46, 0x4C];
        for _ in 0..rng.below(80) {
            buf.push(rng.next() as u8);
        }
        let start = rng.below(3);
        if let Ok(program) = decode(&buf[start.min(buf.len())..]) {
            let _ = FluxVm::new().execute(program);
        }
    }
}
