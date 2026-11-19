#![deny(missing_docs)]
//! Headless core. No I/O, no threads, no global state.

mod bus;
mod cpu;
mod regs;

pub use bus::{Bus, RamBus};
pub use cpu::Cpu;
pub use regs::{Regs, FLAG_C, FLAG_H, FLAG_N, FLAG_Z};
