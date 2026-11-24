/// Dots per line.
pub const DOTS_PER_LINE: u32 = 456;
/// Lines per frame.
pub const LINES: u8 = 154;
/// First VBlank line.
pub const VBLANK_LINE: u8 = 144;
/// Dots per frame.
pub const DOTS_PER_FRAME: u32 = DOTS_PER_LINE * LINES as u32;

const MODE2_END: u32 = 80;
const MODE3_END: u32 = 252;

/// IF bit mask for VBlank.
pub const IRQ_VBLANK: u8 = 0x01;
/// IF bit mask for STAT.
pub const IRQ_STAT: u8 = 0x02;

/// PPU timing unit, no pixels yet.
#[derive(Clone, Debug, Default)]
pub struct Ppu {
    lcdc: u8,
    stat: u8,
    scy: u8,
    scx: u8,
    ly: u8,
    lyc: u8,
    bgp: u8,
    obp0: u8,
    obp1: u8,
    wy: u8,
    wx: u8,
    dot: u32,
    line: bool,
    frames: u64,
}

impl Ppu {
    /// New PPU, LCD off.
    pub fn new() -> Ppu {
        Ppu::default()
    }

    fn on(&self) -> bool {
        self.lcdc & 0x80 != 0
    }

    /// Current mode 0 to 3.
    pub fn mode(&self) -> u8 {
        if !self.on() {
            0
        } else if self.ly >= VBLANK_LINE {
            1
        } else if self.dot < MODE2_END {
            2
        } else if self.dot < MODE3_END {
            3
        } else {
            0
        }
    }

    /// Dot inside the line.
    pub fn dot(&self) -> u32 {
        self.dot
    }

    /// Finished frames.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    fn lyc_flag(&self) -> bool {
        self.on() && self.ly == self.lyc
    }

    fn update_line(&mut self) -> u8 {
        let m = self.mode();
        let new = self.on()
            && ((self.stat & 0x08 != 0 && m == 0)
                || (self.stat & 0x10 != 0 && m == 1)
                || (self.stat & 0x20 != 0 && m == 2)
                || (self.stat & 0x40 != 0 && self.lyc_flag()));
        let rise = new && !self.line;
        self.line = new;
        if rise {
            IRQ_STAT
        } else {
            0
        }
    }

    /// One dot. Returns IF bits.
    pub fn tick_dot(&mut self) -> u8 {
        if !self.on() {
            return 0;
        }
        let mut irq = 0;
        self.dot += 1;
        if self.dot == DOTS_PER_LINE {
            self.dot = 0;
            self.ly += 1;
            if self.ly == VBLANK_LINE {
                irq |= IRQ_VBLANK;
                self.frames += 1;
            }
            if self.ly == LINES {
                self.ly = 0;
            }
        }
        irq | self.update_line()
    }

    /// One M-cycle, 4 dots. Returns IF bits.
    pub fn tick(&mut self) -> u8 {
        let mut irq = 0;
        for _ in 0..4 {
            irq |= self.tick_dot();
        }
        irq
    }

    /// Read a register.
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF40 => self.lcdc,
            0xFF41 => 0x80 | (self.stat & 0x78) | ((self.lyc_flag() as u8) << 2) | self.mode(),
            0xFF42 => self.scy,
            0xFF43 => self.scx,
            0xFF44 => self.ly,
            0xFF45 => self.lyc,
            0xFF47 => self.bgp,
            0xFF48 => self.obp0,
            0xFF49 => self.obp1,
            0xFF4A => self.wy,
            _ => self.wx,
        }
    }

    /// Write a register. Returns IF bits.
    pub fn write(&mut self, addr: u16, v: u8) -> u8 {
        match addr {
            0xFF40 => {
                let was_on = self.on();
                self.lcdc = v;
                if was_on && !self.on() {
                    self.ly = 0;
                    self.dot = 0;
                }
            }
            0xFF41 => self.stat = v & 0x78,
            0xFF42 => self.scy = v,
            0xFF43 => self.scx = v,
            0xFF44 => return 0,
            0xFF45 => self.lyc = v,
            0xFF47 => self.bgp = v,
            0xFF48 => self.obp0 = v,
            0xFF49 => self.obp1 = v,
            0xFF4A => self.wy = v,
            _ => self.wx = v,
        }
        self.update_line()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> Ppu {
        let mut p = Ppu::new();
        p.write(0xFF40, 0x80);
        p
    }

    #[test]
    fn starts_off() {
        let p = Ppu::new();
        assert_eq!(p.mode(), 0);
        assert_eq!(p.read(0xFF44), 0);
    }

    #[test]
    fn stat_unused_bit_reads_one() {
        let p = Ppu::new();
        assert_eq!(p.read(0xFF41) & 0x80, 0x80);
    }

    #[test]
    fn stat_mode_bits_read_only() {
        let mut p = on();
        p.write(0xFF41, 0xFF);
        assert_eq!(p.read(0xFF41), 0x80 | 0x78 | 0x04 | 2);
    }

    #[test]
    fn ly_write_ignored() {
        let mut p = on();
        p.write(0xFF44, 77);
        assert_eq!(p.read(0xFF44), 0);
    }

    #[test]
    fn frame_counts_once_per_frame() {
        let mut p = on();
        for _ in 0..DOTS_PER_FRAME {
            p.tick_dot();
        }
        assert_eq!(p.frames(), 1);
    }
}
