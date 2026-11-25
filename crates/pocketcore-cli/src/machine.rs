use crate::error::CliError;
use pocketcore_core::{Cartridge, Cpu, SysBus};

pub use pocketcore_core::FRAME_CYCLES;

/// Serial buffer cap.
pub const MAX_SERIAL_BYTES: usize = 64 * 1024;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a, 64 bit.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

/// Test result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Serial Passed.
    SerialPass,
    /// Serial Failed.
    SerialFail,
    /// Register signature.
    SignaturePass,
    /// All 0x42.
    SignatureFail,
}

impl Verdict {
    /// Is pass.
    pub fn passed(self) -> bool {
        matches!(self, Verdict::SerialPass | Verdict::SignaturePass)
    }

    /// Text.
    pub fn detail(self) -> &'static str {
        match self {
            Verdict::SerialPass => "serial Passed",
            Verdict::SerialFail => "serial Failed",
            Verdict::SignaturePass => "register signature 3 5 8 13 21 34",
            Verdict::SignatureFail => "register signature 0x42",
        }
    }
}

/// Emulated system.
pub struct Machine {
    cpu: Cpu,
    bus: SysBus,
    serial: Vec<u8>,
    verdict: Option<Verdict>,
}

fn peek(bus: &SysBus, addr: u16) -> u8 {
    match (&bus.cart, addr) {
        (Some(c), 0x0000..=0x7FFF | 0xA000..=0xBFFF) => c.read(addr),
        _ => bus.mem[addr as usize],
    }
}

impl Machine {
    /// New machine.
    pub fn new(rom: &[u8], save: Option<&[u8]>) -> Result<Machine, CliError> {
        let mut cart = Cartridge::parse(rom).map_err(CliError::Cart)?;
        if let Some(bytes) = save {
            if cart.has_battery() {
                cart.load_ram(bytes).map_err(CliError::Save)?;
            }
        }
        let mut bus = SysBus::with_cartridge(cart);
        let _ = bus.ppu.write(0xFF40, 0x91);
        let _ = bus.ppu.write(0xFF47, 0xFC);
        let mut cpu = Cpu::new();
        cpu.regs.a = 0x01;
        cpu.regs.f = 0xB0;
        cpu.regs.c = 0x13;
        cpu.regs.e = 0xD8;
        cpu.regs.h = 0x01;
        cpu.regs.l = 0x4D;
        cpu.regs.sp = 0xFFFE;
        cpu.regs.pc = 0x0100;
        Ok(Machine {
            cpu,
            bus,
            serial: Vec::new(),
            verdict: None,
        })
    }

    /// Run frames.
    pub fn run(&mut self, frames: u64, stop_on_verdict: bool) {
        let budget = frames.saturating_mul(pocketcore_core::FRAME_DOTS);
        let mut done: u64 = 0;
        while done < budget {
            let op = peek(&self.bus, self.cpu.regs.pc);
            let start = self.cpu.m_cycles;
            let rate = pocketcore_core::cycle_dots(&self.bus);
            self.cpu.step(&mut self.bus);
            done = done.saturating_add((self.cpu.m_cycles - start).saturating_mul(rate));
            self.poll_serial();
            if op == 0x40 {
                self.check_signature();
            }
            if stop_on_verdict && self.verdict.is_some() {
                break;
            }
        }
    }

    fn poll_serial(&mut self) {
        if self.bus.mem[0xFF02] & 0x81 != 0x81 {
            return;
        }
        if self.serial.len() < MAX_SERIAL_BYTES {
            self.serial.push(self.bus.mem[0xFF01]);
        }
        self.bus.mem[0xFF02] &= 0x7F;
        if self.verdict.is_none() {
            if self.serial.ends_with(b"Passed") {
                self.verdict = Some(Verdict::SerialPass);
            } else if self.serial.ends_with(b"Failed") {
                self.verdict = Some(Verdict::SerialFail);
            }
        }
    }

    fn check_signature(&mut self) {
        if self.verdict.is_some() {
            return;
        }
        let r = &self.cpu.regs;
        let seen = [r.b, r.c, r.d, r.e, r.h, r.l];
        if seen == [3, 5, 8, 13, 21, 34] {
            self.verdict = Some(Verdict::SignaturePass);
        } else if seen == [0x42; 6] {
            self.verdict = Some(Verdict::SignatureFail);
        }
    }

    /// Verdict.
    pub fn verdict(&self) -> Option<Verdict> {
        self.verdict
    }

    /// Serial bytes.
    pub fn serial(&self) -> &[u8] {
        &self.serial
    }

    /// M-cycles run.
    pub fn cycles(&self) -> u64 {
        self.cpu.m_cycles
    }

    /// Frame hash.
    pub fn frame_hash(&self) -> u64 {
        if self.bus.cgb.enabled {
            fnv1a(self.bus.ppu.framebuffer_rgb())
        } else {
            fnv1a(self.bus.ppu.framebuffer())
        }
    }

    /// Cartridge title.
    pub fn title(&self) -> String {
        match &self.bus.cart {
            Some(c) => c.header().title.clone(),
            None => String::new(),
        }
    }

    /// Battery bytes.
    pub fn battery_save(&self) -> Option<Vec<u8>> {
        match &self.bus.cart {
            Some(c) if c.has_battery() => Some(c.save_ram()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_known_vectors() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn fnv_small_buffers_match_python() {
        assert_eq!(fnv1a(&[0]), 0xaf63_bd4c_8601_b7df);
        assert_eq!(fnv1a(&[1, 2, 3]), 0xd0aa_6218_672c_f5ab);
    }
}
