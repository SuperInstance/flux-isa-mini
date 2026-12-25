# flux-isa-mini

Minimal `no_std` FLUX ISA constraint VM for bare-metal ARM Cortex-M microcontrollers.

## Install

```sh
cargo add flux-isa-mini
```

or in Cargo.toml:

```toml
[dependencies]
flux-isa-mini = "0.2.0"
```

Latest release: **0.2.0** — [docs.rs](https://docs.rs/flux-isa-mini) · [source](https://github.com/SuperInstance/flux-isa-mini) · [CHANGELOG](CHANGELOG.md)

## Version history

| Version | Released | What changed |
|---|---|---|
| 0.2.0 | see crates.io | An envelope that says which FLUX version a program is for. |
| 0.1.2 | 2026-12-25 | Released 2026-12-25. |
| 0.1.1 | 2026-12-25 | The licence is MIT everywhere. `LICENSE` already said so; `Cargo.toml` and the README said Apache-2.0. **ASSERT and CHECK fail on "not a num |
| 0.1.0 | 2026-05-03 | Released 2026-05-03. |



Sensor nodes running sonar arrays validate constraint checks locally — on the metal — before forwarding data upstream. No OS. No allocator. No safety net.

## Why `no_std`?

Because your sensor node has **8KB SRAM** and doesn't run Linux.

- **Stack VM**: 32 × f64 = 256 bytes. Fits in a single Cortex-M stack frame.
- **Fixed-size instructions**: 24 bytes each. You own the program buffer: 64 instructions is 1.5KB.
- **Zero heap allocation**: No `Vec`, no `String`, no `Box`. Everything is stack or static.
- **Const-evaluated bounds**: Sonar constraints are checked against pre-computed Mackenzie limits, not computed at runtime.

Total memory footprint: **~2KB** for a typical constraint program.

## Memory Layout

```
┌──────────────────────┐ 0x2000_0000 (SRAM base)
│  .bss / .data        │
├──────────────────────┤
│  FluxVm stack [256B] │  32 × f64
│  Instruction buf     │  e.g. 64 × 24B = 1536B
│  Output buffer [64B] │  8 × f64
├──────────────────────┤
│  Stack (Cortex-M)    │  ~1KB remaining for call frames
└──────────────────────┘
```

## Supported Targets

| Target | Core | SRAM typical |
|--------|------|-------------|
| `thumbv6m-none-eabi` | Cortex-M0+ | 4–8 KB |
| `thumbv7em-none-eabi` | Cortex-M4F | 32–256 KB |
| `thumbv7m-none-eabi` | Cortex-M3 | 16–64 KB |

## Opcodes (21 of 35)

```
Arithmetic:  ADD SUB MUL DIV MOD
Comparison:  EQ  LT  GT  LTE GTE
Constraint:  ASSERT CHECK VALIDATE REJECT
Stack:       LOAD PUSH POP
Transform:   SNAP QUANTIZE
Control:     HALT NOP
```

## Quick Start

```rust
use flux_isa_mini::{FluxOpcode, FluxInstruction, FluxVm};

let mut vm = FluxVm::new();

// Validate depth is in [0, 200m]
let program = [
    FluxInstruction::new(FluxOpcode::Load, 45.3, 0.0),   // push measured depth
    FluxInstruction::new(FluxOpcode::Load, 0.0, 0.0),    // lower bound
    FluxInstruction::new(FluxOpcode::Load, 200.0, 0.0),  // upper bound
    FluxInstruction::new(FluxOpcode::Validate, 0.0, 0.0),
    FluxInstruction::new(FluxOpcode::Assert, 0.0, 0.0),
    FluxInstruction::new(FluxOpcode::Halt, 0.0, 0.0),
];

let result = vm.execute(&program).unwrap();
assert!(result.constraints_satisfied);
```

## Wire Format

```
[0x46 0x4C] [count:u16 LE] [instruction₀][instruction₁]...
   magic      2 bytes           24 bytes each
```

Zero-copy decode: `encode::decode` checks the buffer and returns it as `&[FluxInstruction]`. It rejects malformed programs.

## Envelope

Five FLUX versions use the same numbers for different things. An envelope says which version a program is for.

```rust
use flux_isa_mini::envelope::{open, seal, sealed_len};

let mut buf = [0u8; sealed_len(6)];
let n = seal(&program, &mut buf)?;
let again = open(&buf[..n])?; // borrowed from buf, nothing copied
```

It adds 16 bytes. It refuses other versions, damage and bare programs. Its CRC finds accidents, not attackers. [The specification](https://github.com/SuperInstance/flux-isa/blob/main/docs/ENVELOPE.md).

## Build and Test

```sh
cargo test                      # library, on your machine

rustup target add thumbv7em-none-eabihf
cargo build --release --target thumbv7em-none-eabihf
cd firmware && cargo build --release --target thumbv7em-none-eabihf
```

`firmware/` is the STM32 sensor loop. It is a separate crate because it only builds for a bare target. Its sensor, UART and LED are stubs.

## Sonar Constraint Checks

Pre-built const-evaluated checks for common sonar validation:

- `check_sound_speed(c, min, max)` — validate against Mackenzie bounds
- `check_depth_pressure(depth, max_depth)` — depth safety
- `check_frequency_range(freq_khz)` — valid sonar frequency

These don't compute — they validate. The MCU just checks a number is in range.

## License

MIT, see [LICENSE](LICENSE). (Version 0.1.0 on crates.io was published under Apache-2.0 and stays so.)
