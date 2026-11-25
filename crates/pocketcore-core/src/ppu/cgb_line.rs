use super::{Ppu, HEIGHT, WIDTH};
use crate::cgb::{rgb888, ColorRam};

impl Ppu {
    /// CGB line.
    pub fn render_line_cgb(
        &mut self,
        vram0: &[u8],
        vram1: &[u8],
        oam: &[u8],
        bg: &ColorRam,
        obj: &ColorRam,
    ) {
        assert!(vram0.len() >= 0x2000 && vram1.len() >= 0x2000 && oam.len() >= 160);
        let ly = self.ly as usize;
        if ly >= HEIGHT {
            return;
        }
        if self.rgb.is_empty() {
            self.rgb = vec![0; WIDTH * HEIGHT * 3];
        }
        if ly == 0 {
            self.win_line = 0;
        }
        let mut ids = [0u8; WIDTH];
        let mut prio = [false; WIDTH];
        self.cgb_bg(vram0, vram1, bg, &mut ids, &mut prio);
        if self.lcdc & 0x02 != 0 {
            self.cgb_sprites(vram0, vram1, oam, obj, &ids, &prio);
        }
    }

    fn put(&mut self, x: usize, c: u16) {
        let at = (self.ly as usize * WIDTH + x) * 3;
        self.rgb[at..at + 3].copy_from_slice(&rgb888(c));
    }

    fn cgb_bg(
        &mut self,
        vram0: &[u8],
        vram1: &[u8],
        bg: &ColorRam,
        ids: &mut [u8; WIDTH],
        prio: &mut [bool; WIDTH],
    ) {
        let ly = self.ly as usize;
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
        let signed = self.lcdc & 0x10 == 0;
        let win_on = self.lcdc & 0x20 != 0 && self.ly >= self.wy && self.wx <= 166;
        let mut win_used = false;
        for x in 0..WIDTH {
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
            let at = map + (py / 8) * 32 + px / 8;
            let id = vram0[at] as usize;
            let attr = vram1[at];
            let tile = if signed {
                (0x1000 + (id as u8 as i8 as isize) * 16) as usize
            } else {
                id * 16
            };
            let row = if attr & 0x40 != 0 { 7 - py % 8 } else { py % 8 };
            let bit = if attr & 0x20 != 0 { px % 8 } else { 7 - px % 8 };
            let data = if attr & 0x08 != 0 { vram1 } else { vram0 };
            let lo = (data[tile + row * 2] >> bit) & 1;
            let hi = (data[tile + row * 2 + 1] >> bit) & 1;
            ids[x] = hi << 1 | lo;
            prio[x] = attr & 0x80 != 0;
            self.put(x, bg.color(attr & 7, ids[x]));
        }
        if win_used {
            self.win_line = self.win_line.saturating_add(1);
        }
    }

    fn cgb_sprites(
        &mut self,
        vram0: &[u8],
        vram1: &[u8],
        oam: &[u8],
        obj: &ColorRam,
        ids: &[u8; WIDTH],
        prio: &[bool; WIDTH],
    ) {
        let ly = self.ly as i32;
        let tall = self.lcdc & 0x04 != 0;
        let h: i32 = if tall { 16 } else { 8 };
        let mut found: Vec<usize> = Vec::new();
        for i in 0..40 {
            let top = oam[i * 4] as i32 - 16;
            if ly >= top && ly < top + h {
                found.push(i);
                if found.len() == 10 {
                    break;
                }
            }
        }
        let master = self.lcdc & 0x01 != 0;
        let mut taken = [false; WIDTH];
        for i in found {
            let top = oam[i * 4] as i32 - 16;
            let sx = oam[i * 4 + 1] as i32;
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
            let data = if flags & 0x08 != 0 { vram1 } else { vram0 };
            for col in 0..8usize {
                let x = sx - 8 + col as i32;
                if !(0..WIDTH as i32).contains(&x) {
                    continue;
                }
                let x = x as usize;
                let bit = if flags & 0x20 != 0 { col } else { 7 - col };
                let c = ((data[at + 1] >> bit) & 1) << 1 | ((data[at] >> bit) & 1);
                if c == 0 || taken[x] {
                    continue;
                }
                taken[x] = true;
                let behind = flags & 0x80 != 0 || prio[x];
                if master && behind && ids[x] != 0 {
                    continue;
                }
                self.put(x, obj.color(flags & 7, c));
            }
        }
    }
}
