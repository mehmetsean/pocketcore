use crate::snapshot::{Loaded, Reader, Writer};
#[derive(Clone, Debug, Default)]
pub(super) struct Length {
    pub(super) counter: u16,
    pub(super) enabled: bool,
}

impl Length {
    pub(super) fn trigger(&mut self, max: u16) {
        if self.counter == 0 {
            self.counter = max;
        }
    }

    pub(super) fn clock(&mut self) -> bool {
        if self.enabled && self.counter > 0 {
            self.counter -= 1;
            return self.counter == 0;
        }
        false
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Envelope {
    pub(super) initial: u8,
    pub(super) up: bool,
    pub(super) period: u8,
    pub(super) volume: u8,
    timer: u8,
}

impl Envelope {
    pub(super) fn set(&mut self, v: u8) {
        self.initial = v >> 4;
        self.up = v & 8 != 0;
        self.period = v & 7;
    }

    pub(super) fn dac(&self) -> bool {
        self.initial != 0 || self.up
    }

    pub(super) fn trigger(&mut self) {
        self.volume = self.initial;
        self.timer = if self.period == 0 { 8 } else { self.period };
    }

    pub(super) fn clock(&mut self) {
        if self.period == 0 {
            return;
        }
        self.timer = self.timer.saturating_sub(1);
        if self.timer == 0 {
            self.timer = self.period;
            if self.up && self.volume < 15 {
                self.volume += 1;
            } else if !self.up && self.volume > 0 {
                self.volume -= 1;
            }
        }
    }
}

impl Length {
    pub(super) fn save(&self, w: &mut Writer) {
        w.u16(self.counter);
        w.bool(self.enabled);
    }

    pub(super) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.counter = r.u16()?;
        self.enabled = r.bool()?;
        Ok(())
    }
}

impl Envelope {
    pub(super) fn save(&self, w: &mut Writer) {
        w.bytes(&[self.initial, self.period, self.volume, self.timer]);
        w.bool(self.up);
    }

    pub(super) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.initial = r.u8_max(15, "envelope initial")?;
        self.period = r.u8_max(7, "envelope period")?;
        self.volume = r.u8_max(15, "envelope volume")?;
        self.timer = r.u8()?;
        self.up = r.bool()?;
        Ok(())
    }
}
