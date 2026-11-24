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

/// Screen width.
pub const WIDTH: usize = 160;
/// Screen height.
pub const HEIGHT: usize = 144;

/// PPU timing and background and window drawing, no sprites yet.
#[derive(Clone, Debug)]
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
    win_line: u8,
    due: bool,
    fb: Vec<u8>,
}

impl Default for Ppu {
    fn default() -> Self {
        Ppu::new()
    }
}

impl Ppu {
    /// New PPU, LCD off.
    pub fn new() -> Ppu {
        Ppu {
            lcdc: 0,
            stat: 0,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            bgp: 0,
            obp0: 0,
            obp1: 0,
            wy: 0,
            wx: 0,
            dot: 0,
            line: false,
            frames: 0,
            win_line: 0,
            due: false,
            fb: vec![0; WIDTH * HEIGHT],
        }
    }

    /// Framebuffer, 160x144 shade indices 0 to 3, row by row.
    pub fn framebuffer(&self) -> &[u8] {
        &self.fb
    }

    /// True once when a visible line is ready to draw.
    pub fn take_line_due(&mut self) -> bool {
        let d = self.due;
        self.due = false;
        d
    }

    /// Draw the current line from VRAM (8 KB, address 0x8000 first).
    pub fn render_line(&mut self, vram: &[u8]) {
        let ly = self.ly as usize;
        if ly >= HEIGHT {
            return;
        }
        if ly == 0 {
            self.win_line = 0;
        }
        let row = &mut self.fb[ly * WIDTH..(ly + 1) * WIDTH];
        if self.lcdc & 0x01 == 0 {
            row.fill(0);
            return;
        }
        let signed = self.lcdc & 0x10 == 0;
        let bg_map = if self.lcdc & 0x08 != 0 {
            0x1C00
        } else {
            0x1800
        };
        let win_map = if self.lcdc & 0x40 != 0 {
            0x1C00
        } else {
            0x1800
        };
        let win_on = self.lcdc & 0x20 != 0 && self.ly >= self.wy && self.wx <= 166;
        let mut win_used = false;
        for (x, out) in row.iter_mut().enumerate() {
            let (map, px, py) = if win_on && x + 7 >= self.wx as usize {
                win_used = true;
                (win_map, x + 7 - self.wx as usize, self.win_line as usize)
            } else {
                (
                    bg_map,
                    (x + self.scx as usize) & 0xFF,
                    (ly + self.scy as usize) & 0xFF,
                )
            };
            let id = vram[map + (py / 8) * 32 + px / 8] as usize;
            let tile = if signed {
                (0x1000 + (id as u8 as i8 as isize) * 16) as usize
            } else {
                id * 16
            };
            let at = tile + (py % 8) * 2;
            let bit = 7 - (px % 8);
            let lo = (vram[at] >> bit) & 1;
            let hi = (vram[at + 1] >> bit) & 1;
            *out = (self.bgp >> ((hi << 1 | lo) * 2)) & 3;
        }
        if win_used {
            self.win_line += 1;
        }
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
        if self.dot == MODE3_END && self.ly < VBLANK_LINE {
            self.due = true;
        }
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
                    self.win_line = 0;
                    self.due = false;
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

    fn vram() -> Vec<u8> {
        vec![0; 0x2000]
    }

    fn set_tile(v: &mut [u8], addr: usize, rows: &[(u8, u8)]) {
        for (i, (lo, hi)) in rows.iter().enumerate() {
            v[addr + i * 2] = *lo;
            v[addr + i * 2 + 1] = *hi;
        }
    }

    fn bg_on() -> Ppu {
        let mut p = on();
        p.write(0xFF40, 0x91);
        p.write(0xFF47, 0xE4);
        p
    }

    #[test]
    fn tile_pixels_match_hand_made_data() {
        let mut v = vram();
        set_tile(
            &mut v,
            0x10,
            &[(0xFF, 0x00), (0x00, 0xFF), (0xFF, 0xFF), (0xF0, 0x3C)],
        );
        v[0x1800] = 1;
        let mut p = bg_on();
        let want = [
            [1, 1, 1, 1, 1, 1, 1, 1],
            [2, 2, 2, 2, 2, 2, 2, 2],
            [3, 3, 3, 3, 3, 3, 3, 3],
            [1, 1, 3, 3, 2, 2, 0, 0],
        ];
        for (y, w) in want.iter().enumerate() {
            p.ly = y as u8;
            p.render_line(&v);
            assert_eq!(&p.framebuffer()[y * WIDTH..y * WIDTH + 8], w);
        }
        assert_eq!(p.framebuffer()[8], 0);
    }

    #[test]
    fn bgp_remaps_shades() {
        let mut v = vram();
        set_tile(&mut v, 0, &[(0xFF, 0x00)]);
        let mut p = bg_on();
        p.write(0xFF47, 0x1B);
        p.render_line(&v);
        assert_eq!(p.framebuffer()[0], 2);
    }

    #[test]
    fn signed_tile_addressing() {
        let mut v = vram();
        set_tile(&mut v, 0x1000, &[(0xFF, 0xFF)]);
        set_tile(&mut v, 0x0800, &[(0xFF, 0x00)]);
        v[0x1800] = 0;
        v[0x1801] = 0x80;
        let mut p = bg_on();
        p.write(0xFF40, 0x81);
        p.render_line(&v);
        assert_eq!(p.framebuffer()[0], 3);
        assert_eq!(p.framebuffer()[8], 1);
    }

    #[test]
    fn bg_off_gives_white() {
        let mut v = vram();
        set_tile(&mut v, 0, &[(0xFF, 0xFF)]);
        let mut p = bg_on();
        p.write(0xFF40, 0x90);
        p.render_line(&v);
        assert_eq!(p.framebuffer()[0], 0);
    }

    #[test]
    fn scroll_wraps_both_ways() {
        let mut v = vram();
        set_tile(&mut v, 0x10, &[(0xFF, 0x00); 8]);
        v[0x1800 + 31] = 1;
        v[0x1800 + 31 * 32] = 1;
        let mut p = bg_on();
        p.write(0xFF43, 248);
        p.render_line(&v);
        assert_eq!(p.framebuffer()[0], 1);
        assert_eq!(p.framebuffer()[7], 1);
        assert_eq!(p.framebuffer()[8], 0);
        p.write(0xFF43, 0);
        p.write(0xFF42, 248);
        p.render_line(&v);
        assert_eq!(p.framebuffer()[0], 1);
        p.ly = 8;
        p.render_line(&v);
        assert_eq!(p.framebuffer()[8 * WIDTH], 0);
    }

    #[test]
    fn window_enable_position_and_line_counter() {
        let mut v = vram();
        set_tile(&mut v, 0x10, &[(0xFF, 0x00), (0x00, 0xFF)]);
        v[0x1C00] = 1;
        let mut p = bg_on();
        p.write(0xFF4A, 2);
        p.write(0xFF4B, 7 + 16);
        p.write(0xFF40, 0xF1);
        for y in 0..4 {
            p.ly = y;
            p.render_line(&v);
        }
        let px = |p: &Ppu, x: usize, y: usize| p.framebuffer()[y * WIDTH + x];
        assert_eq!(px(&p, 16, 1), 0);
        assert_eq!(px(&p, 15, 2), 0);
        assert_eq!(px(&p, 16, 2), 1);
        assert_eq!(px(&p, 23, 2), 1);
        assert_eq!(px(&p, 16, 3), 2);
        assert_eq!(px(&p, 24, 3), 0);
        p.write(0xFF40, 0xD1);
        p.ly = 4;
        p.render_line(&v);
        assert_eq!(px(&p, 16, 4), 0);
    }

    #[test]
    fn window_ignores_background_scroll() {
        let mut v = vram();
        set_tile(&mut v, 0x10, &[(0xFF, 0x00)]);
        v[0x1C00] = 1;
        let mut p = bg_on();
        p.write(0xFF40, 0xF1);
        p.write(0xFF4B, 7);
        p.write(0xFF43, 5);
        p.write(0xFF42, 9);
        p.render_line(&v);
        assert_eq!(p.framebuffer()[0], 1);
        assert_eq!(p.framebuffer()[7], 1);
        assert_eq!(p.framebuffer()[8], 0);
    }

    #[test]
    fn line_due_once_at_end_of_mode_3() {
        let mut p = on();
        for _ in 0..MODE3_END - 1 {
            p.tick_dot();
        }
        assert!(!p.take_line_due());
        p.tick_dot();
        assert_eq!(p.mode(), 0);
        assert!(p.take_line_due());
        assert!(!p.take_line_due());
    }

    #[test]
    fn no_line_due_in_vblank() {
        let mut p = on();
        let mut due = 0;
        for _ in 0..DOTS_PER_FRAME {
            p.tick_dot();
            if p.take_line_due() {
                due += 1;
            }
        }
        assert_eq!(due, HEIGHT);
    }
}
