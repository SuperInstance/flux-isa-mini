//! STM32 sensor loop: read depth, validate it with FLUX, forward it.
//!
//! The sensor read, UART and LED are stubs: this shows the VM API on a real
//! target, not a driver. Target: STM32F411 (Cortex-M4F).
//!
//! Build:
//!   rustup target add thumbv7em-none-eabihf
//!   cd firmware && cargo build --release --target thumbv7em-none-eabihf

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use flux_isa_mini::{sonar_check, FluxInstruction, FluxOpcode, FluxVm};
use panic_halt as _;

/// Stand-in for a pressure sensor read → depth in meters.
fn read_depth() -> f64 {
    45.3 // placeholder
}

/// Send validated data upstream via UART.
fn forward_upstream(_depth: f64, _sound_speed: f64) {
    // Real: uart.bwrite_all(&encode(&results, &mut buf))
}

/// Blink error LED — ASSERT failed, don't forward.
fn blink_error() {
    // Real: led.set_high(); delay(200.ms()); led.set_low();
}

/// Main sensor loop — read, validate, forward.
#[entry]
fn main() -> ! {
    let mut vm = FluxVm::new();

    loop {
        let depth = read_depth();

        // Build constraint program:
        //   LOAD depth → VALIDATE [0, max_depth] → ASSERT → HALT
        let program: [FluxInstruction; 5] = [
            FluxInstruction::new(FluxOpcode::Load, depth, 0.0), // push depth
            FluxInstruction::new(FluxOpcode::Load, 0.0, 0.0),   // push lower bound
            FluxInstruction::new(FluxOpcode::Load, 200.0, 0.0), // push upper bound (200m rated)
            FluxInstruction::new(FluxOpcode::Validate, 0.0, 0.0), // depth in [0, 200]?
            FluxInstruction::new(FluxOpcode::Assert, 0.0, 0.0), // fail fast if out of bounds
        ];

        // Also run sonar const-checks before bothering the VM
        let depth_ok = sonar_check::check_depth_pressure(depth, 200.0);
        if !depth_ok {
            blink_error();
            continue;
        }

        match vm.execute(&program) {
            Ok(result) if result.constraints_satisfied => {
                // Pre-computed sound speed for deployment site
                let sound_speed = 1500.0;
                if sonar_check::check_sound_speed(sound_speed, 1430.0, 1560.0) {
                    forward_upstream(depth, sound_speed);
                } else {
                    blink_error();
                }
            }
            _ => {
                // Constraint violation — don't forward garbage data
                blink_error();
            }
        }

        vm.reset();

        // Real: delay(100.ms()); — 10 Hz sample rate
    }
}
