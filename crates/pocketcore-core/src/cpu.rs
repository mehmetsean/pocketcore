use crate::bus::Bus;
use crate::regs::{Regs, FLAG_C, FLAG_H, FLAG_N, FLAG_Z};

/// SM83 CPU. Load, store and ALU opcodes so far.
#[derive(Clone, Debug, Default)]
pub struct Cpu {
    /// Registers.
    pub regs: Regs,
    /// Set by HALT and by opcodes not built yet.
    pub halted: bool,
    /// Total M-cycles run.
    pub m_cycles: u64,
}

impl Cpu {
    /// Registers at zero.
    pub fn new() -> Cpu {
        Cpu::default()
    }

    fn read(&mut self, bus: &mut impl Bus, addr: u16) -> u8 {
        self.m_cycles += 1;
        bus.read(addr)
    }

    fn write(&mut self, bus: &mut impl Bus, addr: u16, v: u8) {
        self.m_cycles += 1;
        bus.write(addr, v);
    }

    fn idle(&mut self, bus: &mut impl Bus) {
        self.m_cycles += 1;
        bus.idle();
    }

    fn fetch(&mut self, bus: &mut impl Bus) -> u8 {
        let v = self.read(bus, self.regs.pc);
        self.regs.pc = self.regs.pc.wrapping_add(1);
        v
    }

    fn fetch16(&mut self, bus: &mut impl Bus) -> u16 {
        let lo = self.fetch(bus);
        let hi = self.fetch(bus);
        u16::from_le_bytes([lo, hi])
    }

    // index 0..7 is B C D E H L (HL) A
    fn get_r(&mut self, bus: &mut impl Bus, i: u8) -> u8 {
        let r = &self.regs;
        match i {
            0 => r.b,
            1 => r.c,
            2 => r.d,
            3 => r.e,
            4 => r.h,
            5 => r.l,
            6 => {
                let hl = r.hl();
                self.read(bus, hl)
            }
            _ => r.a,
        }
    }

    fn set_r(&mut self, bus: &mut impl Bus, i: u8, v: u8) {
        let r = &mut self.regs;
        match i {
            0 => r.b = v,
            1 => r.c = v,
            2 => r.d = v,
            3 => r.e = v,
            4 => r.h = v,
            5 => r.l = v,
            6 => {
                let hl = r.hl();
                self.write(bus, hl, v);
            }
            _ => r.a = v,
        }
    }

    // index 0..3 is BC DE HL SP
    fn get_rr(&self, i: u8) -> u16 {
        match i {
            0 => self.regs.bc(),
            1 => self.regs.de(),
            2 => self.regs.hl(),
            _ => self.regs.sp,
        }
    }

    fn set_rr(&mut self, i: u8, v: u16) {
        match i {
            0 => self.regs.set_bc(v),
            1 => self.regs.set_de(v),
            2 => self.regs.set_hl(v),
            _ => self.regs.sp = v,
        }
    }

    fn alu(&mut self, op: u8, v: u8) {
        let a = self.regs.a;
        let carry = (self.regs.flag(FLAG_C) && (op == 1 || op == 3)) as u8;
        let r = &mut self.regs;
        match op {
            0 | 1 => {
                let sum = a as u16 + v as u16 + carry as u16;
                r.a = sum as u8;
                r.f = 0;
                r.set_flag(FLAG_H, (a & 0xF) + (v & 0xF) + carry > 0xF);
                r.set_flag(FLAG_C, sum > 0xFF);
            }
            2 | 3 | 7 => {
                let diff = a as i16 - v as i16 - carry as i16;
                let res = diff as u8;
                if op != 7 {
                    r.a = res;
                }
                r.f = FLAG_N;
                r.set_flag(FLAG_H, (a & 0xF) < (v & 0xF) + carry);
                r.set_flag(FLAG_C, diff < 0);
                r.set_flag(FLAG_Z, res == 0);
                return;
            }
            4 => {
                r.a = a & v;
                r.f = FLAG_H;
            }
            5 => {
                r.a = a ^ v;
                r.f = 0;
            }
            _ => {
                r.a = a | v;
                r.f = 0;
            }
        }
        let z = r.a == 0;
        r.set_flag(FLAG_Z, z);
    }

    fn inc8(&mut self, v: u8) -> u8 {
        let res = v.wrapping_add(1);
        self.regs.set_flag(FLAG_Z, res == 0);
        self.regs.set_flag(FLAG_N, false);
        self.regs.set_flag(FLAG_H, v & 0xF == 0xF);
        res
    }

    fn dec8(&mut self, v: u8) -> u8 {
        let res = v.wrapping_sub(1);
        self.regs.set_flag(FLAG_Z, res == 0);
        self.regs.set_flag(FLAG_N, true);
        self.regs.set_flag(FLAG_H, v & 0xF == 0);
        res
    }

    fn sp_plus(&mut self, e: u8) -> u16 {
        let sp = self.regs.sp;
        self.regs.f = 0;
        self.regs
            .set_flag(FLAG_H, (sp & 0xF) + (e as u16 & 0xF) > 0xF);
        self.regs.set_flag(FLAG_C, (sp & 0xFF) + e as u16 > 0xFF);
        sp.wrapping_add(e as i8 as u16)
    }

    /// Run one instruction. Returns M-cycles used.
    pub fn step(&mut self, bus: &mut impl Bus) -> u32 {
        let start = self.m_cycles;
        let op = self.fetch(bus);
        match op {
            0x00 => {}
            0x76 => self.halted = true,
            0x40..=0x7F => {
                let v = self.get_r(bus, op & 7);
                self.set_r(bus, (op >> 3) & 7, v);
            }
            0x80..=0xBF => {
                let v = self.get_r(bus, op & 7);
                self.alu((op >> 3) & 7, v);
            }
            0xC6 | 0xCE | 0xD6 | 0xDE | 0xE6 | 0xEE | 0xF6 | 0xFE => {
                let v = self.fetch(bus);
                self.alu((op >> 3) & 7, v);
            }
            0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x36 | 0x3E => {
                let v = self.fetch(bus);
                self.set_r(bus, (op >> 3) & 7, v);
            }
            0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x34 | 0x3C => {
                let i = (op >> 3) & 7;
                let v = self.get_r(bus, i);
                let res = self.inc8(v);
                self.set_r(bus, i, res);
            }
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D => {
                let i = (op >> 3) & 7;
                let v = self.get_r(bus, i);
                let res = self.dec8(v);
                self.set_r(bus, i, res);
            }
            0x01 | 0x11 | 0x21 | 0x31 => {
                let v = self.fetch16(bus);
                self.set_rr((op >> 4) & 3, v);
            }
            0x03 | 0x13 | 0x23 | 0x33 => {
                let i = (op >> 4) & 3;
                self.set_rr(i, self.get_rr(i).wrapping_add(1));
                self.idle(bus);
            }
            0x0B | 0x1B | 0x2B | 0x3B => {
                let i = (op >> 4) & 3;
                self.set_rr(i, self.get_rr(i).wrapping_sub(1));
                self.idle(bus);
            }
            0x09 | 0x19 | 0x29 | 0x39 => {
                let hl = self.regs.hl();
                let v = self.get_rr((op >> 4) & 3);
                let sum = hl as u32 + v as u32;
                self.regs.set_flag(FLAG_N, false);
                self.regs
                    .set_flag(FLAG_H, (hl & 0xFFF) + (v & 0xFFF) > 0xFFF);
                self.regs.set_flag(FLAG_C, sum > 0xFFFF);
                self.regs.set_hl(sum as u16);
                self.idle(bus);
            }
            0x02 => self.write(bus, self.regs.bc(), self.regs.a),
            0x12 => self.write(bus, self.regs.de(), self.regs.a),
            0x0A => self.regs.a = self.read(bus, self.regs.bc()),
            0x1A => self.regs.a = self.read(bus, self.regs.de()),
            0x22 | 0x32 => {
                let hl = self.regs.hl();
                self.write(bus, hl, self.regs.a);
                let next = if op == 0x22 {
                    hl.wrapping_add(1)
                } else {
                    hl.wrapping_sub(1)
                };
                self.regs.set_hl(next);
            }
            0x2A | 0x3A => {
                let hl = self.regs.hl();
                self.regs.a = self.read(bus, hl);
                let next = if op == 0x2A {
                    hl.wrapping_add(1)
                } else {
                    hl.wrapping_sub(1)
                };
                self.regs.set_hl(next);
            }
            0x08 => {
                let addr = self.fetch16(bus);
                let [lo, hi] = self.regs.sp.to_le_bytes();
                self.write(bus, addr, lo);
                self.write(bus, addr.wrapping_add(1), hi);
            }
            0xE0 => {
                let n = self.fetch(bus);
                self.write(bus, 0xFF00 | n as u16, self.regs.a);
            }
            0xF0 => {
                let n = self.fetch(bus);
                self.regs.a = self.read(bus, 0xFF00 | n as u16);
            }
            0xE2 => self.write(bus, 0xFF00 | self.regs.c as u16, self.regs.a),
            0xF2 => self.regs.a = self.read(bus, 0xFF00 | self.regs.c as u16),
            0xEA => {
                let addr = self.fetch16(bus);
                self.write(bus, addr, self.regs.a);
            }
            0xFA => {
                let addr = self.fetch16(bus);
                self.regs.a = self.read(bus, addr);
            }
            0xF9 => {
                self.regs.sp = self.regs.hl();
                self.idle(bus);
            }
            0xE8 => {
                let e = self.fetch(bus);
                self.regs.sp = self.sp_plus(e);
                self.idle(bus);
                self.idle(bus);
            }
            0xF8 => {
                let e = self.fetch(bus);
                let v = self.sp_plus(e);
                self.regs.set_hl(v);
                self.idle(bus);
            }
            0x2F => {
                self.regs.a = !self.regs.a;
                self.regs.set_flag(FLAG_N | FLAG_H, true);
            }
            0x37 => {
                self.regs.set_flag(FLAG_N | FLAG_H, false);
                self.regs.set_flag(FLAG_C, true);
            }
            0x3F => {
                let c = self.regs.flag(FLAG_C);
                self.regs.set_flag(FLAG_N | FLAG_H, false);
                self.regs.set_flag(FLAG_C, !c);
            }
            _ => self.halted = true,
        }
        (self.m_cycles - start) as u32
    }

    /// Run until halt or the step limit. Returns steps used.
    pub fn run(&mut self, bus: &mut impl Bus, max_steps: u32) -> u32 {
        let mut steps = 0;
        while !self.halted && steps < max_steps {
            self.step(bus);
            steps += 1;
        }
        steps
    }
}
