use crate::snapshot::{Loaded, Reader, Writer};
/// Timer unit.
#[derive(Clone, Debug, Default)]
pub struct Timer {
    counter: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    reload: bool,
    loading: bool,
}

impl Timer {
    /// New timer.
    pub fn new() -> Timer {
        Timer::default()
    }

    fn signal(&self) -> bool {
        let bit = [9, 3, 5, 7][(self.tac & 3) as usize];
        self.tac & 4 != 0 && (self.counter >> bit) & 1 == 1
    }

    fn edge(&mut self, old: bool) {
        if old && !self.signal() {
            let (v, over) = self.tima.overflowing_add(1);
            self.tima = v;
            self.reload = over;
        }
    }

    /// Returns IRQ.
    pub fn tick(&mut self) -> bool {
        let mut irq = false;
        self.loading = false;
        if self.reload {
            self.loading = true;
            self.reload = false;
            self.tima = self.tma;
            irq = true;
        }
        let old = self.signal();
        self.counter = self.counter.wrapping_add(4);
        self.edge(old);
        irq
    }

    /// Sequencer input.
    pub fn div_bit(&self) -> bool {
        (self.counter >> 12) & 1 == 1
    }

    /// Sequencer bit.
    pub fn div_bit_fast(&self) -> bool {
        (self.counter >> 13) & 1 == 1
    }

    /// Read registers.
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.counter >> 8) as u8,
            0xFF05 => self.tima,
            0xFF06 => self.tma,
            _ => self.tac | 0xF8,
        }
    }

    /// Write registers.
    pub fn write(&mut self, addr: u16, v: u8) {
        let old = self.signal();
        match addr {
            0xFF04 => {
                self.counter = 0;
                self.edge(old);
            }
            0xFF05 => {
                if !self.loading {
                    self.tima = v;
                    self.reload = false;
                }
            }
            0xFF06 => {
                self.tma = v;
                if self.loading {
                    self.tima = v;
                }
            }
            _ => {
                self.tac = v & 7;
                self.edge(old);
            }
        }
    }
}

impl Timer {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.u16(self.counter);
        w.bytes(&[self.tima, self.tma, self.tac]);
        w.bool(self.reload);
        w.bool(self.loading);
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.counter = r.u16()?;
        self.tima = r.u8()?;
        self.tma = r.u8()?;
        self.tac = r.u8_max(7, "timer control")?;
        self.reload = r.bool()?;
        self.loading = r.bool()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(counter: u16) -> Timer {
        Timer {
            counter,
            ..Timer::new()
        }
    }

    #[test]
    fn div_bit_is_bit_12_of_the_counter() {
        assert!(!with(0x0000).div_bit());
        assert!(!with(0x0FFF).div_bit());
        assert!(with(0x1000).div_bit());
        assert!(with(0x1FFF).div_bit());
        assert!(!with(0x2000).div_bit());
        assert!(!with(0xEFFF).div_bit());
        assert!(with(0xF000).div_bit());
    }

    #[test]
    fn div_bit_follows_ticks() {
        let mut t = Timer::new();
        for _ in 0..1023 {
            t.tick();
        }
        assert!(!t.div_bit());
        t.tick();
        assert!(t.div_bit());
    }

    fn round(t: &Timer) -> Timer {
        let mut w = Writer(Vec::new());
        t.save(&mut w);
        let mut out = Timer::new();
        assert_eq!(out.load(&mut Reader::new(&w.0)), Ok(()));
        out
    }

    fn busy() -> Timer {
        Timer {
            counter: 0xABC0,
            tima: 0x12,
            tma: 0x34,
            tac: 5,
            reload: true,
            loading: true,
        }
    }

    #[test]
    fn every_field_survives_a_round_trip() {
        let b = round(&busy());
        assert_eq!((b.counter, b.tima, b.tma, b.tac), (0xABC0, 0x12, 0x34, 5));
        assert!(b.reload && b.loading);
        let fresh = Timer::new();
        assert!(!fresh.reload && !fresh.loading);
    }

    #[test]
    fn a_restored_loading_flag_blocks_a_tima_write() {
        let mut b = round(&busy());
        b.write(0xFF05, 0x77);
        assert_eq!(b.read(0xFF05), 0x12);
        let mut fresh = Timer::new();
        fresh.write(0xFF05, 0x77);
        assert_eq!(fresh.read(0xFF05), 0x77);
    }

    #[test]
    fn a_restored_reload_flag_fires_on_the_next_tick() {
        let mut b = round(&Timer {
            loading: false,
            ..busy()
        });
        assert!(b.tick());
        assert_eq!(b.read(0xFF05), 0x34);
        assert!(!Timer::new().tick());
    }
}
