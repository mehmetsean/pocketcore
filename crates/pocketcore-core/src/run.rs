//! Frame runner.
use crate::{Cpu, SysBus};

/// Frame cycles.
pub const FRAME_CYCLES: u64 = 17_556;
/// Frame dots.
pub const FRAME_DOTS: u64 = 70_224;
/// Speed cap.
pub const MAX_SPEED: u32 = 16;

/// Dots per cycle.
pub fn cycle_dots(bus: &SysBus) -> u64 {
    if bus.cgb.double {
        2
    } else {
        4
    }
}

/// Run frames.
pub fn run_frames(cpu: &mut Cpu, bus: &mut SysBus, frames: u64) {
    let budget = frames.saturating_mul(FRAME_DOTS);
    let mut done: u64 = 0;
    while done < budget {
        let start = cpu.m_cycles;
        let rate = cycle_dots(bus);
        cpu.step(bus);
        done = done.saturating_add((cpu.m_cycles - start).saturating_mul(rate));
    }
}

/// Fast forward.
pub fn fast_forward(cpu: &mut Cpu, bus: &mut SysBus, speed: u32) -> u32 {
    let n = speed.clamp(1, MAX_SPEED);
    run_frames(cpu, bus, n as u64);
    n
}
