#![deny(missing_docs)]
//! Headless core. No I/O, no threads, no global state.

mod cpu;

pub use cpu::Cpu;
