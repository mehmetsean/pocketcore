//! Frame helpers.
use crate::{Cpu, SysBus};

/// M-cycles in one frame.
pub const FRAME_CYCLES: u64 = 17_556;
/// Largest fast forward multiplier.
pub const MAX_SPEED: u32 = 16;

/// Run whole frames, counted in M-cycles.
pub fn run_frames(cpu: &mut Cpu, bus: &mut SysBus, frames: u64) {
    let limit = cpu
        .m_cycles
        .saturating_add(frames.saturating_mul(FRAME_CYCLES));
    while cpu.m_cycles < limit {
        cpu.step(bus);
    }
}

/// Run one output frame at a speed multiplier, clamped to 1 to `MAX_SPEED`. Returns the frames run.
pub fn fast_forward(cpu: &mut Cpu, bus: &mut SysBus, speed: u32) -> u32 {
    let n = speed.clamp(1, MAX_SPEED);
    run_frames(cpu, bus, n as u64);
    n
}
