/// Memory bus.
pub trait Bus {
    /// Read byte.
    fn read(&mut self, addr: u16) -> u8;
    /// Write byte.
    fn write(&mut self, addr: u16, value: u8);
    /// Idle cycle.
    fn idle(&mut self) {}
    /// Pending bits.
    fn pending(&mut self) -> u8 {
        0
    }
    /// Clear flag.
    fn clear_if(&mut self, _bit: u8) {}
    /// STOP with a speed switch armed. True if the speed changed.
    fn speed_switch(&mut self) -> bool {
        false
    }
}

/// Flat memory.
pub struct RamBus {
    /// Bytes.
    pub mem: Vec<u8>,
}

impl RamBus {
    /// Empty.
    pub fn new() -> RamBus {
        RamBus {
            mem: vec![0; 0x10000],
        }
    }

    /// Copy bytes.
    pub fn load(&mut self, addr: u16, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.mem[addr.wrapping_add(i as u16) as usize] = *b;
        }
    }
}

impl Default for RamBus {
    fn default() -> Self {
        RamBus::new()
    }
}

impl Bus for RamBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }

    fn write(&mut self, addr: u16, value: u8) {
        self.mem[addr as usize] = value;
    }

    fn pending(&mut self) -> u8 {
        self.mem[0xFFFF] & self.mem[0xFF0F] & 0x1F
    }

    fn clear_if(&mut self, bit: u8) {
        self.mem[0xFF0F] &= !(1 << bit);
    }
}
