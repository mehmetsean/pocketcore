use super::*;
use crate::cgb::ColorRam;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const BLACK: [u8; 3] = [0, 0, 0];

fn mem() -> Vec<u8> {
    vec![0; 0x2000]
}

fn pal(ram: &mut ColorRam, p: u8, id: u8, c: u16) {
    ram.write_spec(0x80 | (p * 8 + id * 2));
    ram.write_data(c as u8);
    ram.write_data((c >> 8) as u8);
}

fn ppu(lcdc: u8) -> Ppu {
    let mut p = Ppu::new();
    p.write(0xFF40, lcdc);
    p
}

fn px(p: &Ppu, x: usize, y: usize) -> [u8; 3] {
    let at = (y * WIDTH + x) * 3;
    [p.rgb[at], p.rgb[at + 1], p.rgb[at + 2]]
}

fn draw(p: &mut Ppu, v0: &[u8], v1: &[u8], oam: &[u8], bg: &ColorRam, obj: &ColorRam) {
    p.render_line_cgb(v0, v1, oam, bg, obj);
}

fn no_oam() -> Vec<u8> {
    vec![0; 160]
}

#[test]
fn attribute_palette_picks_the_background_palette() {
    let mut v0 = mem();
    let mut v1 = mem();
    v0[0x10] = 0xFF;
    v0[0x1800] = 1;
    v0[0x1801] = 1;
    v1[0x1800] = 3;
    v1[0x1801] = 5;
    let mut bg = ColorRam::new();
    pal(&mut bg, 3, 1, 0x001F);
    pal(&mut bg, 5, 1, 0x03E0);
    let mut p = ppu(0x91);
    draw(&mut p, &v0, &v1, &no_oam(), &bg, &ColorRam::new());
    assert_eq!(px(&p, 0, 0), RED);
    assert_eq!(px(&p, 7, 0), RED);
    assert_eq!(px(&p, 8, 0), GREEN);
    assert_eq!(px(&p, 16, 0), BLACK);
}

#[test]
fn x_flip_mirrors_the_tile_columns() {
    let mut v0 = mem();
    let mut v1 = mem();
    v0[0x10] = 0x80;
    v0[0x1800] = 1;
    v1[0x1800] = 0x20;
    let mut bg = ColorRam::new();
    pal(&mut bg, 0, 1, 0x001F);
    let mut p = ppu(0x91);
    draw(&mut p, &v0, &v1, &no_oam(), &bg, &ColorRam::new());
    assert_eq!(px(&p, 0, 0), BLACK);
    assert_eq!(px(&p, 7, 0), RED);
    v1[0x1800] = 0;
    draw(&mut p, &v0, &v1, &no_oam(), &bg, &ColorRam::new());
    assert_eq!(px(&p, 0, 0), RED);
    assert_eq!(px(&p, 7, 0), BLACK);
}

#[test]
fn y_flip_reads_the_tile_rows_from_the_bottom() {
    let mut v0 = mem();
    let mut v1 = mem();
    v0[0x10 + 14] = 0xFF;
    v0[0x1800] = 1;
    let mut bg = ColorRam::new();
    pal(&mut bg, 0, 1, 0x001F);
    let mut p = ppu(0x91);
    draw(&mut p, &v0, &v1, &no_oam(), &bg, &ColorRam::new());
    assert_eq!(px(&p, 0, 0), BLACK);
    v1[0x1800] = 0x40;
    draw(&mut p, &v0, &v1, &no_oam(), &bg, &ColorRam::new());
    assert_eq!(px(&p, 0, 0), RED);
    p.ly = 7;
    draw(&mut p, &v0, &v1, &no_oam(), &bg, &ColorRam::new());
    assert_eq!(px(&p, 0, 7), BLACK);
}

#[test]
fn bank_bit_takes_tile_data_from_bank_1() {
    let v0 = mem();
    let mut v1 = mem();
    v1[0x10] = 0xFF;
    v1[0x10 + 1] = 0xFF;
    v1[0x1800] = 0x08;
    let mut v0 = v0;
    v0[0x1800] = 1;
    v0[0x1801] = 1;
    let mut bg = ColorRam::new();
    pal(&mut bg, 0, 3, 0x7C00);
    let mut p = ppu(0x91);
    draw(&mut p, &v0, &v1, &no_oam(), &bg, &ColorRam::new());
    assert_eq!(px(&p, 0, 0), BLUE);
    assert_eq!(px(&p, 8, 0), BLACK);
}

#[test]
fn attributes_apply_to_the_window_map() {
    let mut v0 = mem();
    let mut v1 = mem();
    v0[0x10] = 0xFF;
    v0[0x1C00] = 1;
    v1[0x1C00] = 2;
    let mut bg = ColorRam::new();
    pal(&mut bg, 2, 1, 0x03E0);
    let mut p = ppu(0xF1);
    p.write(0xFF4B, 7);
    draw(&mut p, &v0, &v1, &no_oam(), &bg, &ColorRam::new());
    assert_eq!(px(&p, 0, 0), GREEN);
}

fn sprite_scene(bg_attr: u8, oam_flags: u8, lcdc: u8) -> [u8; 3] {
    let mut v0 = mem();
    let mut v1 = mem();
    v0[0x10] = 0xFF;
    v0[0x20] = 0xFF;
    v0[0x1800] = 1;
    v1[0x1800] = bg_attr;
    let mut bg = ColorRam::new();
    pal(&mut bg, 0, 1, 0x001F);
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    let mut oam = no_oam();
    oam[0] = 16;
    oam[1] = 8;
    oam[2] = 2;
    oam[3] = oam_flags;
    let mut p = ppu(lcdc);
    draw(&mut p, &v0, &v1, &oam, &bg, &obj);
    px(&p, 0, 0)
}

#[test]
fn sprite_is_drawn_over_the_background_by_default() {
    assert_eq!(sprite_scene(0, 0, 0x93), GREEN);
}

#[test]
fn bg_attribute_priority_hides_the_sprite() {
    assert_eq!(sprite_scene(0x80, 0, 0x93), RED);
}

#[test]
fn oam_priority_flag_hides_the_sprite() {
    assert_eq!(sprite_scene(0, 0x80, 0x93), RED);
}

#[test]
fn lcdc_bit_0_clear_puts_sprites_on_top_of_every_priority_bit() {
    assert_eq!(sprite_scene(0x80, 0x80, 0x92), GREEN);
}

#[test]
fn bg_color_0_never_hides_a_sprite() {
    let mut v0 = mem();
    let v1 = mem();
    v0[0x20] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    let mut oam = no_oam();
    oam[0] = 16;
    oam[1] = 8;
    oam[2] = 2;
    oam[3] = 0x80;
    let mut p = ppu(0x93);
    draw(&mut p, &v0, &v1, &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 0), GREEN);
}

#[test]
fn sprite_flags_pick_the_palette_and_the_tile_bank() {
    let v0 = mem();
    let mut v1 = mem();
    v1[0x20] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 6, 1, 0x7C00);
    pal(&mut obj, 0, 1, 0x001F);
    let mut oam = no_oam();
    oam[0] = 16;
    oam[1] = 8;
    oam[2] = 2;
    oam[3] = 0x0E;
    let mut p = ppu(0x92);
    draw(&mut p, &v0, &v1, &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 0), BLUE);
    oam[3] = 0x00;
    draw(&mut p, &v0, &v1, &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 0), BLACK);
}

#[test]
fn lower_oam_index_wins_where_sprites_overlap() {
    let mut v0 = mem();
    v0[0x20] = 0xFF;
    v0[0x30] = 0xFF;
    v0[0x31] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x001F);
    pal(&mut obj, 0, 3, 0x03E0);
    let mut oam = no_oam();
    oam[0..4].copy_from_slice(&[16, 12, 2, 0]);
    oam[4..8].copy_from_slice(&[16, 8, 3, 0]);
    let mut p = ppu(0x92);
    draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 4, 0), RED);
    assert_eq!(px(&p, 3, 0), GREEN);
    assert_eq!(px(&p, 8, 0), RED);
}

mod props {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn cgb_line_stays_in_its_row_with_5_bit_channels(
            lcdc in any::<u8>(),
            scx in any::<u8>(),
            scy in any::<u8>(),
            wx in any::<u8>(),
            wy in any::<u8>(),
            ly in any::<u8>(),
            v0 in proptest::collection::vec(any::<u8>(), 0x2000),
            v1 in proptest::collection::vec(any::<u8>(), 0x2000),
            oam in proptest::collection::vec(any::<u8>(), 160),
            colors in proptest::collection::vec(any::<u8>(), 64),
        ) {
            let mut bg = ColorRam::new();
            let mut obj = ColorRam::new();
            bg.write_spec(0x80);
            obj.write_spec(0x80);
            for c in &colors {
                bg.write_data(*c);
                obj.write_data(c.wrapping_mul(7));
            }
            let mut p = ppu(lcdc);
            p.write(0xFF42, scy);
            p.write(0xFF43, scx);
            p.write(0xFF4A, wy);
            p.write(0xFF4B, wx);
            p.ly = ly;
            p.render_line_cgb(&v0, &v1, &oam, &bg, &obj);
            if (ly as usize) < HEIGHT {
                prop_assert_eq!(p.rgb.len(), WIDTH * HEIGHT * 3);
                for (i, v) in p.rgb.iter().enumerate() {
                    let y = i / 3 / WIDTH;
                    if y != ly as usize {
                        prop_assert_eq!(*v, 0);
                    } else {
                        prop_assert_eq!(*v, (*v >> 3) << 3 | (*v >> 3) >> 2);
                    }
                }
            } else {
                prop_assert!(p.rgb.is_empty());
            }
        }
    }
}
