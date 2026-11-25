#![deny(missing_docs)]
//! Headless core. No I/O, no threads, no global state.

mod apu;
mod bus;
mod cartridge;
mod cgb;
mod cpu;
mod hdma;
mod ppu;
mod regs;
mod rewind;
mod rtc;
mod run;
mod snapshot;
mod sysbus;
mod timer;

pub use apu::{Apu, RateError, CPU_HZ, MAX_FRAMES, MAX_RATE, MAX_SAMPLE, MIN_RATE};
pub use bus::{Bus, RamBus};
pub use cartridge::{CartError, Cartridge, Header, Mapper};
pub use cgb::{rgb888, Cgb, ColorRam};
pub use cpu::Cpu;
pub use ppu::{
    Ppu, DOTS_PER_FRAME, DOTS_PER_LINE, HEIGHT, IRQ_STAT, IRQ_VBLANK, LINES, VBLANK_LINE, WIDTH,
};
pub use regs::{Regs, FLAG_C, FLAG_H, FLAG_N, FLAG_Z};
pub use rewind::RewindBuffer;
pub use run::{cycle_dots, fast_forward, run_frames, FRAME_CYCLES, FRAME_DOTS, MAX_SPEED};
pub use snapshot::{restore, snapshot, SnapshotError, HEADER_LEN, MAGIC, VERSION};
pub use sysbus::SysBus;
pub use timer::Timer;
