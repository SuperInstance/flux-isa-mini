# Changelog

## 0.2.0

- New `envelope::seal` and `envelope::open`: an envelope that says which FLUX version a program is for. A sealed program for another version, or a damaged one, is refused. No allocation: you give the buffers.

## [0.1.2] - 2026-12-25

### Documentation

- README: one install section pointing at the current version, and a version history.

## 0.1.1

- The licence is MIT everywhere. `LICENSE` already said so; `Cargo.toml` and the README said Apache-2.0.
- **ASSERT and CHECK fail on "not a number".** They used to pass, because NaN != 0.
- The decoder rejects malformed programs.
- `encode` panics on more than 65535 instructions instead of writing a wrong count.
- `FluxVm` implements `Default`.
- The STM32 example moved to `firmware/`, so `cargo test` passes on a host.
- Added tests with random programs and CI, including a bare-target build.
- Build outputs are no longer tracked.
