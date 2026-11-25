use super::parts::{Envelope, Length};
use crate::snapshot::{Loaded, Reader, Writer};

const DUTY: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];

#[derive(Clone, Debug, Default)]
pub(super) struct Square {
    pub(super) on: bool,
    pub(super) has_sweep: bool,
    pub(super) duty: u8,
    pub(super) len: Length,
    pub(super) env: Envelope,
    pub(super) freq: u16,
    pub(super) sweep_period: u8,
    pub(super) sweep_negate: bool,
    pub(super) sweep_shift: u8,
    timer: u32,
    pos: u8,
    shadow: u16,
    sweep_timer: u8,
    sweep_on: bool,
}

impl Square {
    pub(super) fn new(has_sweep: bool) -> Square {
        Square {
            has_sweep,
            ..Square::default()
        }
    }

    fn reload(&self) -> u32 {
        (2048 - self.freq as u32) * 4
    }

    pub(super) fn tick(&mut self) {
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.timer = self.reload();
            self.pos = (self.pos + 1) & 7;
        }
    }

    pub(super) fn out(&self) -> u8 {
        if self.on {
            DUTY[self.duty as usize & 3][self.pos as usize] * self.env.volume
        } else {
            0
        }
    }

    fn calc(&self) -> u16 {
        let delta = self.shadow >> self.sweep_shift;
        if self.sweep_negate {
            self.shadow - delta
        } else {
            self.shadow + delta
        }
    }

    pub(super) fn trigger(&mut self) {
        self.on = self.env.dac();
        self.len.trigger(64);
        self.env.trigger();
        self.timer = self.reload();
        if self.has_sweep {
            self.shadow = self.freq;
            self.sweep_timer = if self.sweep_period == 0 {
                8
            } else {
                self.sweep_period
            };
            self.sweep_on = self.sweep_period != 0 || self.sweep_shift != 0;
            if self.sweep_shift != 0 && self.calc() > 2047 {
                self.on = false;
            }
        }
    }

    pub(super) fn clock_sweep(&mut self) {
        if !self.has_sweep {
            return;
        }
        self.sweep_timer = self.sweep_timer.saturating_sub(1);
        if self.sweep_timer > 0 {
            return;
        }
        self.sweep_timer = if self.sweep_period == 0 {
            8
        } else {
            self.sweep_period
        };
        if !self.sweep_on || self.sweep_period == 0 {
            return;
        }
        let next = self.calc();
        if next > 2047 {
            self.on = false;
        } else if self.sweep_shift != 0 {
            self.shadow = next;
            self.freq = next;
            if self.calc() > 2047 {
                self.on = false;
            }
        }
    }

    pub(super) fn clock_length(&mut self) {
        if self.len.clock() {
            self.on = false;
        }
    }
}

impl Square {
    pub(super) fn save(&self, w: &mut Writer) {
        w.bool(self.on);
        w.bool(self.sweep_negate);
        w.bool(self.sweep_on);
        w.bytes(&[self.duty, self.sweep_period, self.sweep_shift, self.pos]);
        w.u8(self.sweep_timer);
        w.u16(self.freq);
        w.u16(self.shadow);
        w.u32(self.timer);
        self.len.save(w);
        self.env.save(w);
    }

    pub(super) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.on = r.bool()?;
        self.sweep_negate = r.bool()?;
        self.sweep_on = r.bool()?;
        self.duty = r.u8_max(3, "duty")?;
        self.sweep_period = r.u8_max(7, "sweep period")?;
        self.sweep_shift = r.u8_max(7, "sweep shift")?;
        self.pos = r.u8_max(7, "duty position")?;
        self.sweep_timer = r.u8()?;
        self.freq = r.u16_max(2047, "frequency")?;
        self.shadow = r.u16_max(2047, "sweep shadow")?;
        self.timer = r.u32()?;
        self.len.load(r)?;
        self.env.load(r)
    }
}
