use super::parts::Length;
use crate::snapshot::{Loaded, Reader, Writer};

#[derive(Clone, Debug, Default)]
pub(super) struct Wave {
    pub(super) on: bool,
    pub(super) dac: bool,
    pub(super) len: Length,
    pub(super) code: u8,
    pub(super) freq: u16,
    pub(super) ram: [u8; 16],
    pub(super) pos: u8,
    timer: u32,
}

impl Wave {
    fn reload(&self) -> u32 {
        (2048 - self.freq as u32) * 2
    }

    pub(super) fn tick(&mut self) {
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.timer = self.reload();
            self.pos = (self.pos + 1) & 31;
        }
    }

    pub(super) fn out(&self) -> u8 {
        if !self.on {
            return 0;
        }
        let byte = self.ram[self.pos as usize / 2];
        let nibble = if self.pos & 1 == 0 {
            byte >> 4
        } else {
            byte & 15
        };
        nibble >> [4, 0, 1, 2][self.code as usize & 3]
    }

    pub(super) fn trigger(&mut self) {
        self.on = self.dac;
        self.len.trigger(256);
        self.timer = self.reload();
        self.pos = 0;
    }

    pub(super) fn clock_length(&mut self) {
        if self.len.clock() {
            self.on = false;
        }
    }
}

impl Wave {
    pub(super) fn save(&self, w: &mut Writer) {
        w.bool(self.on);
        w.bool(self.dac);
        w.bytes(&[self.code, self.pos]);
        w.u16(self.freq);
        w.u32(self.timer);
        w.bytes(&self.ram);
        self.len.save(w);
    }

    pub(super) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.on = r.bool()?;
        self.dac = r.bool()?;
        self.code = r.u8_max(3, "wave code")?;
        self.pos = r.u8_max(31, "wave position")?;
        self.freq = r.u16_max(2047, "frequency")?;
        self.timer = r.u32()?;
        r.fill(&mut self.ram)?;
        self.len.load(r)
    }
}
