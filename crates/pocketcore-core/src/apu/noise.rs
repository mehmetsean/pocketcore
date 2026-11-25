use super::parts::{Envelope, Length};
use crate::snapshot::{Loaded, Reader, Writer};

const DIVISORS: [u32; 8] = [8, 16, 32, 48, 64, 80, 96, 112];

#[derive(Clone, Debug)]
pub(super) struct Noise {
    pub(super) on: bool,
    pub(super) len: Length,
    pub(super) env: Envelope,
    pub(super) shift: u8,
    pub(super) narrow: bool,
    pub(super) divisor: u8,
    pub(super) lfsr: u16,
    timer: u32,
}

impl Default for Noise {
    fn default() -> Noise {
        Noise {
            on: false,
            len: Length::default(),
            env: Envelope::default(),
            shift: 0,
            narrow: false,
            divisor: 0,
            lfsr: 0x7FFF,
            timer: 0,
        }
    }
}

impl Noise {
    fn reload(&self) -> u32 {
        DIVISORS[self.divisor as usize & 7] << self.shift
    }

    pub(super) fn clock_lfsr(&mut self) {
        let x = (self.lfsr ^ (self.lfsr >> 1)) & 1;
        self.lfsr >>= 1;
        self.lfsr = (self.lfsr & !0x4000) | (x << 14);
        if self.narrow {
            self.lfsr = (self.lfsr & !0x40) | (x << 6);
        }
    }

    pub(super) fn tick(&mut self) {
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.timer = self.reload();
            if self.shift < 14 {
                self.clock_lfsr();
            }
        }
    }

    pub(super) fn out(&self) -> u8 {
        if self.on && self.lfsr & 1 == 0 {
            self.env.volume
        } else {
            0
        }
    }

    pub(super) fn trigger(&mut self) {
        self.on = self.env.dac();
        self.len.trigger(64);
        self.env.trigger();
        self.lfsr = 0x7FFF;
        self.timer = self.reload();
    }

    pub(super) fn clock_length(&mut self) {
        if self.len.clock() {
            self.on = false;
        }
    }
}

impl Noise {
    pub(super) fn save(&self, w: &mut Writer) {
        w.bool(self.on);
        w.bool(self.narrow);
        w.bytes(&[self.shift, self.divisor]);
        w.u16(self.lfsr);
        w.u32(self.timer);
        self.len.save(w);
        self.env.save(w);
    }

    pub(super) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.on = r.bool()?;
        self.narrow = r.bool()?;
        self.shift = r.u8_max(15, "noise shift")?;
        self.divisor = r.u8_max(7, "noise divisor")?;
        self.lfsr = r.u16()?;
        self.timer = r.u32()?;
        self.len.load(r)?;
        self.env.load(r)
    }
}
