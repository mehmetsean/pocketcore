use crate::bus::Bus;
use crate::regs::{Regs, FLAG_C, FLAG_H, FLAG_N, FLAG_Z};
use crate::snapshot::{Loaded, Reader, Writer};

/// SM83 CPU.
#[derive(Clone, Debug, Default)]
pub struct Cpu {
    /// Registers.
    pub regs: Regs,
    /// Master enable.
    pub ime: bool,
    /// Halt flag.
    pub halted: bool,
    /// Locked.
    pub locked: bool,
    ei_delay: u8,
    halt_bug: bool,
    /// M-cycles.
    pub m_cycles: u64,
}

impl Cpu {
    /// New CPU.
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

    // reg index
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

    // pair index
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

    fn push16(&mut self, bus: &mut impl Bus, v: u16) {
        let [lo, hi] = v.to_le_bytes();
        self.idle(bus);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        self.write(bus, self.regs.sp, hi);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        self.write(bus, self.regs.sp, lo);
    }

    fn pop16(&mut self, bus: &mut impl Bus) -> u16 {
        let lo = self.read(bus, self.regs.sp);
        self.regs.sp = self.regs.sp.wrapping_add(1);
        let hi = self.read(bus, self.regs.sp);
        self.regs.sp = self.regs.sp.wrapping_add(1);
        u16::from_le_bytes([lo, hi])
    }

    // condition index
    fn cond(&self, i: u8) -> bool {
        match i & 3 {
            0 => !self.regs.flag(FLAG_Z),
            1 => self.regs.flag(FLAG_Z),
            2 => !self.regs.flag(FLAG_C),
            _ => self.regs.flag(FLAG_C),
        }
    }

    fn shift(&mut self, kind: u8, v: u8) -> u8 {
        let c_in = self.regs.flag(FLAG_C) as u8;
        let (res, c_out) = match kind {
            0 => (v.rotate_left(1), v >> 7),
            1 => (v.rotate_right(1), v & 1),
            2 => ((v << 1) | c_in, v >> 7),
            3 => ((v >> 1) | (c_in << 7), v & 1),
            4 => (v << 1, v >> 7),
            5 => ((v >> 1) | (v & 0x80), v & 1),
            6 => (v.rotate_left(4), 0),
            _ => (v >> 1, v & 1),
        };
        self.regs.f = 0;
        self.regs.set_flag(FLAG_Z, res == 0);
        self.regs.set_flag(FLAG_C, c_out == 1);
        res
    }

    fn daa(&mut self) {
        let mut a = self.regs.a;
        let n = self.regs.flag(FLAG_N);
        let mut carry = self.regs.flag(FLAG_C);
        if n {
            if carry {
                a = a.wrapping_sub(0x60);
            }
            if self.regs.flag(FLAG_H) {
                a = a.wrapping_sub(0x06);
            }
        } else {
            if carry || a > 0x99 {
                a = a.wrapping_add(0x60);
                carry = true;
            }
            if self.regs.flag(FLAG_H) || a & 0xF > 9 {
                a = a.wrapping_add(0x06);
            }
        }
        self.regs.a = a;
        self.regs.set_flag(FLAG_Z, a == 0);
        self.regs.set_flag(FLAG_H, false);
        self.regs.set_flag(FLAG_C, carry);
    }

    fn cb_step(&mut self, bus: &mut impl Bus) {
        let op = self.fetch(bus);
        let t = op & 7;
        let n = (op >> 3) & 7;
        let v = self.get_r(bus, t);
        match op >> 6 {
            0 => {
                let res = self.shift(n, v);
                self.set_r(bus, t, res);
            }
            1 => {
                self.regs.set_flag(FLAG_Z, v & (1 << n) == 0);
                self.regs.set_flag(FLAG_N, false);
                self.regs.set_flag(FLAG_H, true);
            }
            2 => self.set_r(bus, t, v & !(1 << n)),
            _ => self.set_r(bus, t, v | (1 << n)),
        }
    }

    fn dispatch(&mut self, bus: &mut impl Bus, pending: u8) {
        let bit = pending.trailing_zeros() as u8;
        self.ime = false;
        bus.clear_if(bit);
        self.idle(bus);
        self.idle(bus);
        if self.halt_bug {
            self.halt_bug = false;
            self.regs.pc = self.regs.pc.wrapping_sub(1);
        }
        self.push16(bus, self.regs.pc);
        self.regs.pc = 0x40 + 8 * bit as u16;
    }

    /// One step.
    pub fn step(&mut self, bus: &mut impl Bus) -> u32 {
        let start = self.m_cycles;
        if self.locked {
            self.idle(bus);
            return 1;
        }
        let pending = bus.pending();
        if self.halted {
            if pending == 0 {
                self.idle(bus);
                return 1;
            }
            self.halted = false;
        }
        if self.ime && pending != 0 {
            self.dispatch(bus, pending);
            return (self.m_cycles - start) as u32;
        }
        let op = if self.halt_bug {
            self.halt_bug = false;
            self.read(bus, self.regs.pc)
        } else {
            self.fetch(bus)
        };
        match op {
            0x00 => {}
            0x10 => {
                self.fetch(bus);
                if !bus.speed_switch() {
                    self.halted = true;
                }
            }
            0x76 => {
                if !self.ime && pending != 0 {
                    self.halt_bug = true;
                } else {
                    self.halted = true;
                }
            }
            0xF3 => {
                self.ime = false;
                self.ei_delay = 0;
            }
            0xFB => {
                if self.ei_delay == 0 {
                    self.ei_delay = 2;
                }
            }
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
            0x18 => {
                let e = self.fetch(bus) as i8;
                self.regs.pc = self.regs.pc.wrapping_add(e as u16);
                self.idle(bus);
            }
            0x20 | 0x28 | 0x30 | 0x38 => {
                let e = self.fetch(bus) as i8;
                if self.cond(op >> 3) {
                    self.regs.pc = self.regs.pc.wrapping_add(e as u16);
                    self.idle(bus);
                }
            }
            0xC3 => {
                self.regs.pc = self.fetch16(bus);
                self.idle(bus);
            }
            0xC2 | 0xCA | 0xD2 | 0xDA => {
                let addr = self.fetch16(bus);
                if self.cond(op >> 3) {
                    self.regs.pc = addr;
                    self.idle(bus);
                }
            }
            0xE9 => self.regs.pc = self.regs.hl(),
            0xCD => {
                let addr = self.fetch16(bus);
                self.push16(bus, self.regs.pc);
                self.regs.pc = addr;
            }
            0xC4 | 0xCC | 0xD4 | 0xDC => {
                let addr = self.fetch16(bus);
                if self.cond(op >> 3) {
                    self.push16(bus, self.regs.pc);
                    self.regs.pc = addr;
                }
            }
            0xC9 | 0xD9 => {
                self.regs.pc = self.pop16(bus);
                self.idle(bus);
                if op == 0xD9 {
                    self.ime = true;
                    self.ei_delay = 0;
                }
            }
            0xC0 | 0xC8 | 0xD0 | 0xD8 => {
                self.idle(bus);
                if self.cond(op >> 3) {
                    self.regs.pc = self.pop16(bus);
                    self.idle(bus);
                }
            }
            0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
                self.push16(bus, self.regs.pc);
                self.regs.pc = (op & 0x38) as u16;
            }
            0xC5 | 0xD5 | 0xE5 | 0xF5 => {
                let v = match op {
                    0xC5 => self.regs.bc(),
                    0xD5 => self.regs.de(),
                    0xE5 => self.regs.hl(),
                    _ => u16::from_be_bytes([self.regs.a, self.regs.f]),
                };
                self.push16(bus, v);
            }
            0xC1 | 0xD1 | 0xE1 | 0xF1 => {
                let v = self.pop16(bus);
                match op {
                    0xC1 => self.regs.set_bc(v),
                    0xD1 => self.regs.set_de(v),
                    0xE1 => self.regs.set_hl(v),
                    _ => self.regs.set_af(v),
                }
            }
            0x07 | 0x0F | 0x17 | 0x1F => {
                let a = self.regs.a;
                self.regs.a = self.shift((op >> 3) & 3, a);
                self.regs.set_flag(FLAG_Z, false);
            }
            0x27 => self.daa(),
            0xCB => self.cb_step(bus),
            _ => self.locked = true,
        }
        if self.ei_delay > 0 {
            self.ei_delay -= 1;
            if self.ei_delay == 0 {
                self.ime = true;
            }
        }
        (self.m_cycles - start) as u32
    }

    /// Run steps.
    pub fn run(&mut self, bus: &mut impl Bus, max_steps: u32) -> u32 {
        let mut steps = 0;
        while !self.halted && !self.locked && steps < max_steps {
            self.step(bus);
            steps += 1;
        }
        steps
    }
}

impl Cpu {
    pub(crate) fn save(&self, w: &mut Writer) {
        let r = &self.regs;
        w.bytes(&[r.a, r.f, r.b, r.c, r.d, r.e, r.h, r.l]);
        w.u16(r.sp);
        w.u16(r.pc);
        w.bool(self.ime);
        w.bool(self.halted);
        w.bool(self.locked);
        w.u8(self.ei_delay);
        w.bool(self.halt_bug);
        w.u64(self.m_cycles);
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        let mut b = [0u8; 8];
        r.fill(&mut b)?;
        let regs = &mut self.regs;
        [
            regs.a, regs.f, regs.b, regs.c, regs.d, regs.e, regs.h, regs.l,
        ] = b;
        regs.sp = r.u16()?;
        regs.pc = r.u16()?;
        self.ime = r.bool()?;
        self.halted = r.bool()?;
        self.locked = r.bool()?;
        self.ei_delay = r.u8_max(2, "ei delay")?;
        self.halt_bug = r.bool()?;
        self.m_cycles = r.count("cycle count")?;
        Ok(())
    }
}

#[cfg(test)]
mod snap_tests {
    use super::*;

    #[test]
    fn every_field_survives_a_round_trip() {
        let a = Cpu {
            regs: Regs {
                a: 1,
                f: 0xB0,
                b: 3,
                c: 4,
                d: 5,
                e: 6,
                h: 7,
                l: 8,
                sp: 0x9ABC,
                pc: 0xDEF0,
            },
            ime: true,
            halted: true,
            locked: true,
            ei_delay: 2,
            halt_bug: true,
            m_cycles: 0x0102_0304_0506,
        };
        let mut w = Writer(Vec::new());
        a.save(&mut w);
        let mut b = Cpu::new();
        assert_eq!(b.load(&mut Reader::new(&w.0)), Ok(()));
        assert_eq!(b.regs, a.regs);
        assert!(b.ime && b.halted && b.locked && b.halt_bug);
        assert_eq!((b.ei_delay, b.m_cycles), (2, 0x0102_0304_0506));
        let fresh = Cpu::new();
        assert!(!fresh.ime && !fresh.halt_bug && fresh.ei_delay == 0);
    }
}
