use crate::bus::Bus;
use crate::ppu::Ppu;
use crate::timer::Timer;

/// System bus.
pub struct SysBus {
    /// Bytes.
    pub mem: Vec<u8>,
    /// Timer.
    pub timer: Timer,
    /// PPU.
    pub ppu: Ppu,
    /// Interrupt flags.
    pub iflag: u8,
    /// Interrupt enable.
    pub ie: u8,
}

impl SysBus {
    /// Empty.
    pub fn new() -> SysBus {
        SysBus {
            mem: vec![0; 0x10000],
            timer: Timer::new(),
            ppu: Ppu::new(),
            iflag: 0,
            ie: 0,
        }
    }

    fn tick(&mut self) {
        if self.timer.tick() {
            self.iflag |= 0x04;
        }
        self.iflag |= self.ppu.tick();
        if self.ppu.take_line_due() {
            self.ppu.render_line(&self.mem[0x8000..0xA000]);
        }
    }
}

impl Default for SysBus {
    fn default() -> Self {
        SysBus::new()
    }
}

impl Bus for SysBus {
    fn read(&mut self, addr: u16) -> u8 {
        let v = match addr {
            0xFF04..=0xFF07 => self.timer.read(addr),
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => self.ppu.read(addr),
            0xFF0F => self.iflag | 0xE0,
            0xFFFF => self.ie,
            _ => self.mem[addr as usize],
        };
        self.tick();
        v
    }

    fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0xFF04..=0xFF07 => self.timer.write(addr, value),
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => {
                self.iflag |= self.ppu.write(addr, value);
            }
            0xFF0F => self.iflag = value & 0x1F,
            0xFFFF => self.ie = value,
            _ => self.mem[addr as usize] = value,
        }
        self.tick();
    }

    fn idle(&mut self) {
        self.tick();
    }

    fn pending(&mut self) -> u8 {
        self.ie & self.iflag & 0x1F
    }

    fn clear_if(&mut self, bit: u8) {
        self.iflag &= !(1 << bit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_is_drawn_from_vram_through_the_bus() {
        let mut b = SysBus::new();
        b.mem[0x8010] = 0xFF;
        b.mem[0x8011] = 0xFF;
        b.mem[0x9800] = 1;
        b.write(0xFF47, 0xE4);
        b.write(0xFF40, 0x91);
        for _ in 0..crate::ppu::DOTS_PER_FRAME / 4 {
            b.idle();
        }
        let fb = b.ppu.framebuffer();
        assert_eq!(fb[0], 3);
        assert_eq!(fb[7], 3);
        assert_eq!(fb[8], 0);
        assert_eq!(fb[8 * 160], 0);
        assert_eq!(fb[160 * 144 - 1], 0);
    }
}
