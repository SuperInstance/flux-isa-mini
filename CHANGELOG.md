# Changelog

## 0.1.1

- **ASSERT and CHECK fail on "not a number".** They used to pass, because NaN != 0.
- The decoder rejects malformed programs.
- `encode` panics on more than 65535 instructions instead of writing a wrong count.
- `FluxVm` implements `Default`.
- The STM32 example moved to `firmware/`, so `cargo test` passes on a host.
- Added tests with random programs and CI, including a bare-target build.
- Build outputs are no longer tracked.
