/// Timer unit.
#[derive(Clone, Debug, Default)]
pub struct Timer {
    counter: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    reload: bool,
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

    /// One M-cycle. True when the interrupt fires.
    pub fn tick(&mut self) -> bool {
        let mut irq = false;
        if self.reload {
            self.reload = false;
            self.tima = self.tma;
            irq = true;
        }
        let old = self.signal();
        self.counter = self.counter.wrapping_add(4);
        self.edge(old);
        irq
    }

    /// Read 0xFF04 to 0xFF07.
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.counter >> 8) as u8,
            0xFF05 => self.tima,
            0xFF06 => self.tma,
            _ => self.tac | 0xF8,
        }
    }

    /// Write 0xFF04 to 0xFF07.
    pub fn write(&mut self, addr: u16, v: u8) {
        let old = self.signal();
        match addr {
            0xFF04 => {
                self.counter = 0;
                self.edge(old);
            }
            0xFF05 => {
                self.tima = v;
                self.reload = false;
            }
            0xFF06 => self.tma = v,
            _ => {
                self.tac = v & 7;
                self.edge(old);
            }
        }
    }
}
