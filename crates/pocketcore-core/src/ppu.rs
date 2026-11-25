use crate::snapshot::{Loaded, Reader, SnapshotError, Writer};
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

mod cgb_line;

/// PPU drawing.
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
    rgb: Vec<u8>,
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
            rgb: Vec::new(),
        }
    }

    /// Framebuffer, 160x144 shade indices 0 to 3, row by row.
    pub fn framebuffer(&self) -> &[u8] {
        &self.fb
    }

    /// RGB buffer.
    pub fn framebuffer_rgb(&self) -> &[u8] {
        &self.rgb
    }

    /// True once when a visible line is ready to draw.
    pub fn take_line_due(&mut self) -> bool {
        let d = self.due;
        self.due = false;
        d
    }

    /// Draw the current line from VRAM (8 KB, address 0x8000 first).
    pub fn render_line(&mut self, vram: &[u8], oam: &[u8]) {
        assert!(vram.len() >= 0x2000 && oam.len() >= 160);
        let ly = self.ly as usize;
        if ly >= HEIGHT {
            return;
        }
        if ly == 0 {
            self.win_line = 0;
        }
        let mut ids = [0u8; WIDTH];
        if self.lcdc & 0x01 == 0 {
            self.fb[ly * WIDTH..(ly + 1) * WIDTH].fill(0);
        } else {
            self.draw_bg(vram, &mut ids);
        }
        if self.lcdc & 0x02 != 0 {
            self.draw_sprites(vram, oam, &ids);
        }
    }

    fn draw_bg(&mut self, vram: &[u8], ids: &mut [u8; WIDTH]) {
        let ly = self.ly as usize;
        let row = &mut self.fb[ly * WIDTH..(ly + 1) * WIDTH];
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
            ids[x] = hi << 1 | lo;
            *out = (self.bgp >> (ids[x] * 2)) & 3;
        }
        if win_used {
            self.win_line = self.win_line.saturating_add(1);
        }
    }

    fn draw_sprites(&mut self, vram: &[u8], oam: &[u8], ids: &[u8; WIDTH]) {
        let ly = self.ly as i32;
        let tall = self.lcdc & 0x04 != 0;
        let h: i32 = if tall { 16 } else { 8 };
        let mut found: Vec<(u8, usize)> = Vec::new();
        for i in 0..40 {
            let top = oam[i * 4] as i32 - 16;
            if ly >= top && ly < top + h {
                found.push((oam[i * 4 + 1], i));
                if found.len() == 10 {
                    break;
                }
            }
        }
        found.sort();
        let row = &mut self.fb[ly as usize * WIDTH..(ly as usize + 1) * WIDTH];
        let mut taken = [false; WIDTH];
        for (sx, i) in found {
            let top = oam[i * 4] as i32 - 16;
            let mut tile = oam[i * 4 + 2] as usize;
            let flags = oam[i * 4 + 3];
            if tall {
                tile &= 0xFE;
            }
            let mut r = (ly - top) as usize;
            if flags & 0x40 != 0 {
                r = h as usize - 1 - r;
            }
            let at = tile * 16 + r * 2;
            let pal = if flags & 0x10 != 0 {
                self.obp1
            } else {
                self.obp0
            };
            for col in 0..8usize {
                let x = sx as i32 - 8 + col as i32;
                if !(0..WIDTH as i32).contains(&x) {
                    continue;
                }
                let x = x as usize;
                let bit = if flags & 0x20 != 0 { col } else { 7 - col };
                let c = ((vram[at + 1] >> bit) & 1) << 1 | ((vram[at] >> bit) & 1);
                if c == 0 || taken[x] {
                    continue;
                }
                taken[x] = true;
                if flags & 0x80 != 0 && ids[x] != 0 {
                    continue;
                }
                row[x] = (pal >> (c * 2)) & 3;
            }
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

impl Ppu {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.bytes(&[self.lcdc, self.stat, self.scy, self.scx, self.ly, self.lyc]);
        w.bytes(&[
            self.bgp,
            self.obp0,
            self.obp1,
            self.wy,
            self.wx,
            self.win_line,
        ]);
        w.u32(self.dot);
        w.bool(self.line);
        w.u64(self.frames);
        w.bool(self.due);
        w.bytes(&self.fb);
        w.u32(self.rgb.len() as u32);
        w.bytes(&self.rgb);
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        let mut b = [0u8; 12];
        r.fill(&mut b)?;
        if b[4] >= LINES {
            return Err(SnapshotError::Invalid("ppu line"));
        }
        if b[11] as usize > HEIGHT {
            return Err(SnapshotError::Invalid("window line"));
        }
        [self.lcdc, self.stat, self.scy, self.scx, self.ly, self.lyc] = b[..6].try_into().unwrap();
        [
            self.bgp,
            self.obp0,
            self.obp1,
            self.wy,
            self.wx,
            self.win_line,
        ] = b[6..].try_into().unwrap();
        self.dot = r.u32()?;
        if self.dot >= DOTS_PER_LINE {
            return Err(SnapshotError::Invalid("ppu dot"));
        }
        self.line = r.bool()?;
        self.frames = r.count("frame count")?;
        self.due = r.bool()?;
        r.fill(&mut self.fb)?;
        let n = r.u32()? as usize;
        if n != 0 && n != WIDTH * HEIGHT * 3 {
            return Err(SnapshotError::Invalid("rgb length"));
        }
        self.rgb.resize(n, 0);
        r.fill(&mut self.rgb)
    }
}

#[cfg(test)]
mod cgb_tests;
#[cfg(test)]
mod sprite_tests;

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

    fn oam() -> Vec<u8> {
        vec![0; 160]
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
            p.render_line(&v, &oam());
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
        p.render_line(&v, &oam());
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
        p.render_line(&v, &oam());
        assert_eq!(p.framebuffer()[0], 3);
        assert_eq!(p.framebuffer()[8], 1);
    }

    #[test]
    fn bg_off_gives_white() {
        let mut v = vram();
        set_tile(&mut v, 0, &[(0xFF, 0xFF)]);
        let mut p = bg_on();
        p.write(0xFF40, 0x90);
        p.render_line(&v, &oam());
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
        p.render_line(&v, &oam());
        assert_eq!(p.framebuffer()[0], 1);
        assert_eq!(p.framebuffer()[7], 1);
        assert_eq!(p.framebuffer()[8], 0);
        p.write(0xFF43, 0);
        p.write(0xFF42, 248);
        p.render_line(&v, &oam());
        assert_eq!(p.framebuffer()[0], 1);
        p.ly = 8;
        p.render_line(&v, &oam());
        assert_eq!(p.framebuffer()[8 * WIDTH], 0);
    }

    #[test]
    fn window_enable_position_and_line_counter() {
        let mut v = vram();
        set_tile(
            &mut v,
            0x10,
            &[(0xFF, 0x00), (0x00, 0xFF), (0xFF, 0xFF), (0xFF, 0x00)],
        );
        v[0x1C00] = 1;
        let mut p = bg_on();
        p.write(0xFF4A, 2);
        p.write(0xFF4B, 7 + 16);
        p.write(0xFF40, 0xF1);
        for y in 0..4 {
            p.ly = y;
            p.render_line(&v, &oam());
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
        p.render_line(&v, &oam());
        assert_eq!(px(&p, 16, 4), 0);
    }

    fn row(p: &Ppu, y: usize) -> &[u8] {
        &p.framebuffer()[y * WIDTH..(y + 1) * WIDTH]
    }

    #[test]
    fn window_counter_differs_from_ly_after_skipped_lines() {
        let mut v = vram();
        set_tile(
            &mut v,
            0x10,
            &[(0xFF, 0x00), (0x00, 0xFF), (0xFF, 0xFF), (0xFF, 0x00)],
        );
        v[0x1C00] = 1;
        let mut p = bg_on();
        p.write(0xFF4A, 0);
        p.write(0xFF4B, 7);
        let steps: [(u8, u8); 7] = [
            (0xF1, 7),
            (0xF1, 7),
            (0xD1, 7),
            (0xF1, 7),
            (0xF1, 167),
            (0xF1, 7),
            (0xF1, 7),
        ];
        for (y, (lcdc, wx)) in steps.iter().enumerate() {
            p.write(0xFF40, *lcdc);
            p.write(0xFF4B, *wx);
            p.ly = y as u8;
            p.render_line(&v, &oam());
        }
        assert_eq!(row(&p, 0)[0], 1);
        assert_eq!(row(&p, 1)[0], 2);
        assert_eq!(row(&p, 2)[0], 0);
        assert_eq!(row(&p, 3)[0], 3);
        assert_eq!(row(&p, 4)[0], 0);
        assert_eq!(row(&p, 5)[0], 1);
        assert_eq!(row(&p, 6)[0], 0);
    }

    fn wx_line(wx: u8, lo: u8) -> Ppu {
        let mut v = vram();
        set_tile(&mut v, 0x10, &[(lo, 0x00)]);
        set_tile(&mut v, 0x20, &[(0x00, 0xFF)]);
        for i in 0..32 {
            v[0x1800 + i] = 2;
        }
        v[0x1C00] = 1;
        let mut p = bg_on();
        p.write(0xFF40, 0xF1);
        p.write(0xFF4B, wx);
        p.render_line(&v, &oam());
        p
    }

    #[test]
    fn wx_0_to_6_shifts_the_window_off_the_left_edge() {
        for wx in 0..7u8 {
            let p = wx_line(wx, 0x01);
            for x in 0..WIDTH {
                let want = if x == wx as usize { 1 } else { 0 };
                assert_eq!(row(&p, 0)[x], want, "wx {wx} x {x}");
            }
        }
    }

    #[test]
    fn wx_166_shows_one_column_and_wx_167_hides_the_window() {
        let p = wx_line(166, 0xFF);
        assert!(row(&p, 0)[..159].iter().all(|c| *c == 2));
        assert_eq!(row(&p, 0)[159], 1);
        let p = wx_line(167, 0xFF);
        assert!(row(&p, 0).iter().all(|c| *c == 2));
        assert_eq!(p.win_line, 0);
    }

    #[test]
    fn bg_map_select_uses_9c00_when_bit_3_is_set() {
        let mut v = vram();
        set_tile(&mut v, 0x10, &[(0xFF, 0x00)]);
        v[0x1C00] = 1;
        let mut p = bg_on();
        p.write(0xFF40, 0x91);
        p.render_line(&v, &oam());
        assert_eq!(row(&p, 0)[0], 0);
        p.write(0xFF40, 0x99);
        p.render_line(&v, &oam());
        assert_eq!(row(&p, 0)[0], 1);
    }

    mod props {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            #[test]
            fn render_line_never_panics_and_stays_in_its_row(
                lcdc in any::<u8>(),
                scx in any::<u8>(),
                scy in any::<u8>(),
                wx in any::<u8>(),
                wy in any::<u8>(),
                bgp in any::<u8>(),
                ly in any::<u8>(),
                ids in proptest::collection::vec(any::<u8>(), 64),
                vram_bytes in proptest::collection::vec(any::<u8>(), 0x2000),
                oam_bytes in proptest::collection::vec(any::<u8>(), 160),
                obp0 in any::<u8>(),
                obp1 in any::<u8>(),
            ) {
                let mut v = vram_bytes;
                for (i, id) in ids.iter().enumerate() {
                    v[0x1800 + i * 16] = *id;
                    v[0x1C00 + i * 16] = *id;
                }
                let mut p = Ppu::new();
                p.write(0xFF40, lcdc);
                p.write(0xFF42, scy);
                p.write(0xFF43, scx);
                p.write(0xFF47, bgp);
                p.write(0xFF48, obp0);
                p.write(0xFF49, obp1);
                p.write(0xFF4A, wy);
                p.write(0xFF4B, wx);
                p.ly = ly;
                let before = p.framebuffer().to_vec();
                p.render_line(&v, &oam_bytes);
                let after = p.framebuffer();
                prop_assert_eq!(after.len(), WIDTH * HEIGHT);
                prop_assert!(after.iter().all(|c| *c <= 3));
                for y in 0..HEIGHT {
                    if y != ly as usize {
                        prop_assert_eq!(
                            &after[y * WIDTH..(y + 1) * WIDTH],
                            &before[y * WIDTH..(y + 1) * WIDTH]
                        );
                    }
                }
            }
        }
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
        p.render_line(&v, &oam());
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

    fn round(p: &Ppu) -> Result<Ppu, SnapshotError> {
        let mut w = Writer(Vec::new());
        p.save(&mut w);
        let mut out = Ppu::new();
        out.load(&mut Reader::new(&w.0))?;
        Ok(out)
    }

    fn mid_window() -> Ppu {
        Ppu {
            lcdc: 0xB1,
            ly: 100,
            win_line: 77,
            due: true,
            ..Ppu::new()
        }
    }

    #[test]
    fn every_register_and_both_buffers_survive_a_round_trip() {
        let mut a = Ppu {
            lcdc: 0xB1,
            stat: 0x48,
            scy: 0x13,
            scx: 0x07,
            ly: 100,
            lyc: 0x30,
            bgp: 0x1B,
            obp0: 0xE1,
            obp1: 0x4E,
            wy: 16,
            wx: 32,
            dot: 300,
            line: true,
            frames: 12_345,
            ..Ppu::new()
        };
        a.fb[7] = 3;
        a.fb[WIDTH * HEIGHT - 1] = 2;
        a.rgb = vec![9; WIDTH * HEIGHT * 3];
        a.rgb[5] = 77;
        let b = round(&a).unwrap();
        let regs = [b.lcdc, b.stat, b.scy, b.scx, b.ly, b.lyc, b.bgp, b.obp0];
        assert_eq!(regs, [0xB1, 0x48, 0x13, 0x07, 100, 0x30, 0x1B, 0xE1]);
        assert_eq!((b.obp1, b.wy, b.wx, b.dot), (0x4E, 16, 32, 300));
        assert!(b.line);
        assert_eq!(b.frames, 12_345);
        assert_eq!((b.fb[7], b.fb[WIDTH * HEIGHT - 1], b.fb[8]), (3, 2, 0));
        assert_eq!((b.rgb.len(), b.rgb[5], b.rgb[6]), (69_120, 77, 9));
        assert!(!Ppu::new().line);
    }

    #[test]
    fn window_line_and_due_survive_a_round_trip() {
        let mut b = round(&mid_window()).unwrap();
        assert_eq!(b.win_line, 77);
        assert!(b.take_line_due());
        let fresh = Ppu::new();
        assert_eq!(fresh.win_line, 0);
        assert!(!fresh.due);
    }

    #[test]
    fn a_restored_window_line_picks_the_window_row() {
        let mut v = vram();
        let mut rows = [(0u8, 0u8); 6];
        rows[5] = (0xFF, 0xFF);
        set_tile(&mut v, 0x10, &rows);
        v[0x1800 + (77 / 8) * 32] = 1;
        let mut p = round(&mid_window()).unwrap();
        p.write(0xFF47, 0xE4);
        p.write(0xFF4B, 7);
        p.render_line(&v, &oam());
        assert_eq!(p.framebuffer()[100 * WIDTH], 3);
        assert_eq!(p.win_line, 78);
        let mut fresh = Ppu {
            win_line: 0,
            ..mid_window()
        };
        fresh.write(0xFF47, 0xE4);
        fresh.write(0xFF4B, 7);
        fresh.render_line(&v, &oam());
        assert_eq!(fresh.framebuffer()[100 * WIDTH], 0);
    }

    #[test]
    fn a_window_line_above_the_screen_height_is_rejected() {
        for bad in [145u8, 255] {
            let p = Ppu {
                win_line: bad,
                ..mid_window()
            };
            let e = round(&p).err();
            assert_eq!(e, Some(SnapshotError::Invalid("window line")), "{bad}");
        }
        for ly in [0u8, 5, 143, 153] {
            let p = Ppu {
                ly,
                win_line: 144,
                ..mid_window()
            };
            assert_eq!(round(&p).unwrap().win_line, 144, "{ly}");
        }
    }

    #[test]
    fn the_window_line_stops_at_255() {
        let mut p = Ppu {
            ly: 143,
            win_line: 144,
            ..mid_window()
        };
        p.render_line(&vram(), &oam());
        assert_eq!(p.win_line, 145);
        p.win_line = 255;
        p.render_line(&vram(), &oam());
        assert_eq!(p.win_line, 255);
    }
}
