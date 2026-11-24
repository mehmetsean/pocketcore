/// Memory bus.
pub trait Bus {
    /// Read byte.
    fn read(&mut self, addr: u16) -> u8;
    /// Write byte.
    fn write(&mut self, addr: u16, value: u8);
    /// Idle cycle.
    fn idle(&mut self) {}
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
}
