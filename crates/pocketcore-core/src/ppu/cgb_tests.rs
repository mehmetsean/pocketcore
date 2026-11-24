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
fn signed_tile_ids_read_from_0x8800_to_0x97ff() {
    let mut v0 = mem();
    v0[0x800] = 0xFF;
    v0[0x1000] = 0x80;
    v0[0x0FF0] = 0x0F;
    v0[0x1800] = 0x80;
    v0[0x1801] = 0x00;
    v0[0x1802] = 0xFF;
    let mut bg = ColorRam::new();
    pal(&mut bg, 0, 1, 0x001F);
    let mut p = ppu(0x81);
    draw(&mut p, &v0, &mem(), &no_oam(), &bg, &ColorRam::new());
    for x in 0..8 {
        assert_eq!(px(&p, x, 0), RED, "id 0x80 column {x}");
    }
    assert_eq!(px(&p, 8, 0), RED);
    assert_eq!(px(&p, 9, 0), BLACK);
    assert_eq!(px(&p, 16, 0), BLACK);
    assert_eq!(px(&p, 19, 0), BLACK);
    assert_eq!(px(&p, 20, 0), RED);
    assert_eq!(px(&p, 23, 0), RED);
}

fn flip_row(flags: u8) -> Vec<[u8; 3]> {
    let mut v0 = mem();
    v0[0x20] = 0x80;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    let mut oam = no_oam();
    oam[..4].copy_from_slice(&[16, 8, 2, flags]);
    let mut p = ppu(0x93);
    draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
    (0..8).map(|x| px(&p, x, 0)).collect()
}

#[test]
fn sprite_x_flip_mirrors_the_columns() {
    let plain = flip_row(0);
    assert_eq!(plain[0], GREEN);
    assert!(plain[1..].iter().all(|c| *c == BLACK));
    let flipped = flip_row(0x20);
    assert_eq!(flipped[7], GREEN);
    assert!(flipped[..7].iter().all(|c| *c == BLACK));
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

#[test]
fn a_hidden_lower_index_sprite_still_blocks_a_higher_index_one() {
    let mut v0 = mem();
    v0[0x10] = 0xFF;
    v0[0x20] = 0xFF;
    v0[0x1800] = 1;
    let mut bg = ColorRam::new();
    pal(&mut bg, 0, 1, 0x001F);
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    let mut oam = no_oam();
    oam[0..4].copy_from_slice(&[16, 8, 2, 0x80]);
    oam[4..8].copy_from_slice(&[16, 8, 2, 0x00]);
    let mut p = ppu(0x93);
    draw(&mut p, &v0, &mem(), &oam, &bg, &obj);
    assert_eq!(px(&p, 0, 0), RED);
}

#[test]
fn tall_sprite_bank_bit_applies_to_both_halves() {
    let mut v1 = mem();
    v1[0x20] = 0xFF;
    v1[0x30] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x7C00);
    let mut oam = no_oam();
    oam[0..4].copy_from_slice(&[16, 8, 3, 0x08]);
    let mut p = ppu(0x96);
    draw(&mut p, &mem(), &v1, &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 0), BLUE);
    p.ly = 8;
    draw(&mut p, &mem(), &v1, &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 8), BLUE);
}

fn sprite_row(x: u8) -> [u8; 3] {
    let mut v0 = mem();
    v0[0x20] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    let mut oam = no_oam();
    oam[..4].copy_from_slice(&[16, x, 2, 0]);
    let mut p = ppu(0x92);
    draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
    let mut seen = [0u8; 3];
    for x in 0..WIDTH {
        let c = px(&p, x, 0);
        if c != BLACK {
            seen = c;
        }
    }
    seen
}

#[test]
fn sprite_at_x_0_is_fully_clipped_and_x_1_shows_one_column() {
    assert_eq!(sprite_row(0), BLACK);
    assert_eq!(sprite_row(1), GREEN);
}

#[test]
fn sprite_at_x_168_is_fully_clipped_and_x_167_shows_one_column() {
    assert_eq!(sprite_row(168), BLACK);
    assert_eq!(sprite_row(255), BLACK);
    assert_eq!(sprite_row(167), GREEN);
}

#[test]
fn clipped_sprite_edges_land_on_the_exact_columns() {
    let mut v0 = mem();
    v0[0x20] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    for (x, first, last) in [(1u8, 0usize, 0usize), (167, 159, 159)] {
        let mut oam = no_oam();
        oam[..4].copy_from_slice(&[16, x, 2, 0]);
        let mut p = ppu(0x92);
        draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
        let lit: Vec<usize> = (0..WIDTH).filter(|i| px(&p, *i, 0) == GREEN).collect();
        assert_eq!(lit, (first..=last).collect::<Vec<usize>>());
    }
}

#[test]
fn tall_sprite_y_flip_reads_the_rows_from_the_bottom() {
    let mut v0 = mem();
    v0[0x3E] = 0xFF;
    v0[0x2F] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    pal(&mut obj, 0, 2, 0x7C00);
    let mut oam = no_oam();
    oam[..4].copy_from_slice(&[16, 8, 3, 0x40]);
    let mut p = ppu(0x96);
    draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 0), GREEN);
    p.ly = 8;
    draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 8), BLUE);
    oam[3] = 0;
    p.ly = 0;
    draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 0), BLACK);
}

fn window_row(wx: u8) -> Vec<[u8; 3]> {
    let mut v0 = mem();
    v0[0x10] = 0xFF;
    for i in 0..32 {
        v0[0x1C00 + i] = 1;
    }
    let mut bg = ColorRam::new();
    pal(&mut bg, 0, 1, 0x001F);
    let mut p = ppu(0xF1);
    p.write(0xFF4B, wx);
    draw(&mut p, &v0, &mem(), &no_oam(), &bg, &ColorRam::new());
    (0..WIDTH).map(|x| px(&p, x, 0)).collect()
}

#[test]
fn window_starts_at_wx_minus_7() {
    let row = window_row(7);
    assert_eq!(row[0], RED);
    assert_eq!(row[159], RED);
    let row = window_row(15);
    assert_eq!(row[7], BLACK);
    assert_eq!(row[8], RED);
}

#[test]
fn window_at_wx_166_covers_one_column_and_wx_above_166_is_off() {
    let row = window_row(166);
    assert_eq!(row[158], BLACK);
    assert_eq!(row[159], RED);
    for wx in [167u8, 200, 255] {
        assert!(window_row(wx).iter().all(|c| *c == BLACK), "wx {wx}");
    }
}

#[test]
fn only_10_sprites_are_drawn_on_one_line() {
    let mut v0 = mem();
    v0[0x20] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    let mut oam = no_oam();
    for i in 0..11 {
        oam[i * 4..i * 4 + 4].copy_from_slice(&[16, 8 + 8 * i as u8, 2, 0]);
    }
    let mut p = ppu(0x92);
    draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
    for i in 0..10 {
        assert_eq!(px(&p, i * 8, 0), GREEN, "sprite {i}");
    }
    assert_eq!(px(&p, 80, 0), BLACK);
}

#[test]
fn sprites_beyond_the_tenth_in_oam_order_are_dropped_not_the_leftmost() {
    let mut v0 = mem();
    v0[0x20] = 0xFF;
    let mut obj = ColorRam::new();
    pal(&mut obj, 0, 1, 0x03E0);
    let mut oam = no_oam();
    for i in 0..10 {
        oam[i * 4..i * 4 + 4].copy_from_slice(&[16, 100 + 8 * i as u8, 2, 0]);
    }
    oam[40..44].copy_from_slice(&[16, 8, 2, 0]);
    let mut p = ppu(0x92);
    draw(&mut p, &v0, &mem(), &oam, &ColorRam::new(), &obj);
    assert_eq!(px(&p, 0, 0), BLACK);
    assert_eq!(px(&p, 92, 0), GREEN);
}

#[test]
fn every_5_bit_value_reaches_the_screen_as_v_times_8_plus_v_over_4() {
    let mut v0 = mem();
    v0[0x10] = 0xFF;
    v0[0x1800] = 1;
    for v in 0u16..32 {
        let g = 31 - v;
        let b = (v * 5) % 32;
        let word = v | g << 5 | b << 10;
        let mut bg = ColorRam::new();
        pal(&mut bg, 0, 1, word);
        let mut p = ppu(0x91);
        draw(&mut p, &v0, &mem(), &no_oam(), &bg, &ColorRam::new());
        let want = |c: u16| (c * 8 + c / 4) as u8;
        assert_eq!(px(&p, 0, 0), [want(v), want(g), want(b)], "v {v}");
    }
}

#[test]
fn short_input_slices_are_rejected() {
    let mut p = ppu(0x91);
    let short = vec![0u8; 0x1FFF];
    let r = std::panic::catch_unwind(move || {
        p.render_line_cgb(
            &short,
            &vec![0; 0x2000],
            &no_oam(),
            &ColorRam::new(),
            &ColorRam::new(),
        )
    });
    assert!(r.is_err());
}

mod props {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn cgb_line_stays_in_its_row_and_uses_palette_colors(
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
            let bg_raw = colors.clone();
            let obj_raw: Vec<u8> = colors.iter().map(|c| c.wrapping_mul(7)).collect();
            for (a, b) in bg_raw.iter().zip(&obj_raw) {
                bg.write_data(*a);
                obj.write_data(*b);
            }
            let mut p = ppu(lcdc);
            p.write(0xFF42, scy);
            p.write(0xFF43, scx);
            p.write(0xFF4A, wy);
            p.write(0xFF4B, wx);
            p.ly = ly;
            p.render_line_cgb(&v0, &v1, &oam, &bg, &obj);
            if (ly as usize) < HEIGHT {
                let mut allowed: Vec<[u8; 3]> = Vec::new();
                for raw in [&bg_raw, &obj_raw] {
                    for pair in raw.chunks(2) {
                        let word = pair[0] as u16 | (pair[1] as u16) << 8;
                        let ch = |v: u16| (v * 8 + v / 4) as u8;
                        allowed.push([ch(word & 31), ch((word >> 5) & 31), ch((word >> 10) & 31)]);
                    }
                }
                prop_assert_eq!(p.rgb.len(), WIDTH * HEIGHT * 3);
                for (i, v) in p.rgb.iter().enumerate() {
                    if i / 3 / WIDTH != ly as usize {
                        prop_assert_eq!(*v, 0);
                    }
                }
                for x in 0..WIDTH {
                    prop_assert!(allowed.contains(&px(&p, x, ly as usize)), "x {}", x);
                }
            } else {
                prop_assert!(p.rgb.is_empty());
            }
        }
    }
}
