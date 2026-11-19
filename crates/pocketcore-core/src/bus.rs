/// Memory bus seen by the CPU.
pub trait Bus {
    /// Read one byte. Costs one M-cycle.
    fn read(&mut self, addr: u16) -> u8;
    /// Write one byte. Costs one M-cycle.
    fn write(&mut self, addr: u16, value: u8);
    /// One M-cycle with no access.
    fn idle(&mut self) {}
}

/// Flat 64 KB memory for tests and tools.
pub struct RamBus {
    /// All 65536 bytes.
    pub mem: Vec<u8>,
}

impl RamBus {
    /// Zeroed memory.
    pub fn new() -> RamBus {
        RamBus {
            mem: vec![0; 0x10000],
        }
    }

    /// Copy bytes to an address, wrapping at 64 KB.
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
