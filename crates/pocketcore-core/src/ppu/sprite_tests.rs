use super::*;

fn vram() -> Vec<u8> {
    vec![0; 0x2000]
}

fn blank_oam() -> Vec<u8> {
    vec![0; 160]
}

// screen x, screen y to OAM values
fn put(oam: &mut [u8], i: usize, x: u8, y: u8, tile: u8, flags: u8) {
    oam[i * 4] = y + 16;
    oam[i * 4 + 1] = x + 8;
    oam[i * 4 + 2] = tile;
    oam[i * 4 + 3] = flags;
}

fn tile(v: &mut [u8], n: usize, rows: &[(u8, u8)]) {
    for (i, (lo, hi)) in rows.iter().enumerate() {
        v[n * 16 + i * 2] = *lo;
        v[n * 16 + i * 2 + 1] = *hi;
    }
}

fn ppu(lcdc: u8) -> Ppu {
    let mut p = Ppu::new();
    p.write(0xFF40, lcdc);
    p.write(0xFF47, 0xE4);
    p.write(0xFF48, 0xE4);
    p.write(0xFF49, 0x1B);
    p
}

fn draw(p: &mut Ppu, v: &[u8], oam: &[u8], y: u8) -> Vec<u8> {
    p.ly = y;
    p.render_line(v, oam);
    p.framebuffer()[y as usize * WIDTH..(y as usize + 1) * WIDTH].to_vec()
}

#[test]
fn solid_sprite_is_drawn_at_its_position() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 10, 5, 1, 0);
    let mut p = ppu(0x83);
    let r = draw(&mut p, &v, &o, 5);
    assert_eq!(&r[9..19], &[0, 1, 1, 1, 1, 1, 1, 1, 1, 0]);
    let r = draw(&mut p, &v, &o, 13);
    assert!(r.iter().all(|c| *c == 0));
}

#[test]
fn obj_enable_bit_off_hides_sprites() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 10, 0, 1, 0);
    let mut p = ppu(0x81);
    assert_eq!(draw(&mut p, &v, &o, 0)[10], 0);
    p.write(0xFF40, 0x83);
    assert_eq!(draw(&mut p, &v, &o, 0)[10], 1);
}

#[test]
fn color_zero_is_transparent() {
    let mut v = vram();
    tile(&mut v, 0, &[(0xFF, 0x00)]);
    tile(&mut v, 1, &[(0x0F, 0x00); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 1, 0);
    let mut p = ppu(0x93);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(&r[0..8], &[1, 1, 1, 1, 1, 1, 1, 1]);
    p.write(0xFF47, 0x1B);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(&r[0..8], &[2, 2, 2, 2, 1, 1, 1, 1]);
}

#[test]
fn palette_select_uses_obp0_or_obp1() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 1, 0x00);
    put(&mut o, 1, 20, 0, 1, 0x10);
    let mut p = ppu(0x83);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(r[0], 1);
    assert_eq!(r[20], 2);
}

#[test]
fn x_flip_mirrors_columns() {
    let mut v = vram();
    tile(&mut v, 1, &[(0b1000_0000, 0x00); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 1, 0x00);
    put(&mut o, 1, 20, 0, 1, 0x20);
    let mut p = ppu(0x83);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(&r[0..8], &[1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(&r[20..28], &[0, 0, 0, 0, 0, 0, 0, 1]);
}

#[test]
fn y_flip_mirrors_rows() {
    let mut v = vram();
    let mut rows = [(0u8, 0u8); 8];
    rows[0] = (0xFF, 0x00);
    rows[7] = (0x00, 0xFF);
    tile(&mut v, 1, &rows);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 1, 0x40);
    let mut p = ppu(0x83);
    assert_eq!(draw(&mut p, &v, &o, 0)[0], 2);
    assert_eq!(draw(&mut p, &v, &o, 7)[0], 1);
}

#[test]
fn tall_sprite_uses_two_tiles_and_ignores_index_bit_0() {
    let mut v = vram();
    tile(&mut v, 2, &[(0xFF, 0x00); 8]);
    tile(&mut v, 3, &[(0x00, 0xFF); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 3, 0);
    let mut p = ppu(0x87);
    assert_eq!(draw(&mut p, &v, &o, 0)[0], 1);
    assert_eq!(draw(&mut p, &v, &o, 7)[0], 1);
    assert_eq!(draw(&mut p, &v, &o, 8)[0], 2);
    assert_eq!(draw(&mut p, &v, &o, 15)[0], 2);
    assert_eq!(draw(&mut p, &v, &o, 16)[0], 0);
}

#[test]
fn tall_sprite_y_flip_swaps_the_two_tiles() {
    let mut v = vram();
    tile(&mut v, 2, &[(0xFF, 0x00); 8]);
    tile(&mut v, 3, &[(0x00, 0xFF); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 2, 0x40);
    let mut p = ppu(0x87);
    assert_eq!(draw(&mut p, &v, &o, 0)[0], 2);
    assert_eq!(draw(&mut p, &v, &o, 15)[0], 1);
}

#[test]
fn eight_by_eight_mode_shows_only_eight_rows() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 1, 0);
    let mut p = ppu(0x83);
    assert_eq!(draw(&mut p, &v, &o, 7)[0], 1);
    assert_eq!(draw(&mut p, &v, &o, 8)[0], 0);
}

#[test]
fn bg_priority_hides_sprite_behind_colors_1_to_3_only() {
    let mut v = vram();
    tile(&mut v, 0, &[(0xFF, 0x00)]);
    tile(&mut v, 1, &[(0xFF, 0xFF); 8]);
    tile(&mut v, 2, &[(0x00, 0xFF); 8]);
    v[0x1800] = 0;
    v[0x1801] = 1;
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 2, 0x80);
    put(&mut o, 1, 8, 0, 2, 0x80);
    let mut p = ppu(0x93);
    p.write(0xFF47, 0xE4);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(r[0], 1);
    assert_eq!(r[8], 3);
    assert_eq!(r[15], 3);
}

#[test]
fn bg_priority_sprite_still_beats_lower_priority_sprite() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0xFF); 8]);
    tile(&mut v, 2, &[(0x00, 0xFF); 8]);
    v[0x1800] = 1;
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 2, 0x80);
    put(&mut o, 1, 0, 0, 2, 0x00);
    let mut p = ppu(0x93);
    assert_eq!(draw(&mut p, &v, &o, 0)[0], 3);
}

#[test]
fn bg_off_means_bg_priority_never_hides() {
    let mut v = vram();
    tile(&mut v, 0, &[(0xFF, 0xFF)]);
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 1, 0x80);
    let mut p = ppu(0x92);
    assert_eq!(draw(&mut p, &v, &o, 0)[0], 1);
}

#[test]
fn lower_x_wins_and_tie_goes_to_lower_oam_index() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    tile(&mut v, 2, &[(0x00, 0xFF); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 4, 0, 1, 0);
    put(&mut o, 1, 0, 0, 2, 0);
    let mut p = ppu(0x83);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(&r[0..12], &[2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 1, 0);
    put(&mut o, 1, 0, 0, 2, 0);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(r[0], 1);
    let mut o = blank_oam();
    put(&mut o, 5, 0, 0, 1, 0);
    put(&mut o, 2, 0, 0, 2, 0);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(r[0], 2);
}

#[test]
fn transparent_pixel_of_winner_shows_loser() {
    let mut v = vram();
    tile(&mut v, 1, &[(0x0F, 0x00); 8]);
    tile(&mut v, 2, &[(0x00, 0xFF); 8]);
    let mut o = blank_oam();
    put(&mut o, 0, 0, 0, 1, 0);
    put(&mut o, 1, 0, 0, 2, 0);
    let mut p = ppu(0x83);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(&r[0..8], &[2, 2, 2, 2, 1, 1, 1, 1]);
}

#[test]
fn only_ten_sprites_per_line_by_oam_order() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    for i in 0..11 {
        put(&mut o, i, (i * 10) as u8, 0, 1, 0);
    }
    let mut p = ppu(0x83);
    let r = draw(&mut p, &v, &o, 0);
    for i in 0..10 {
        assert_eq!(r[i * 10], 1, "sprite {i}");
    }
    assert_eq!(r[100], 0);
    let r = draw(&mut p, &v, &o, 8);
    assert!(r.iter().all(|c| *c == 0));
}

#[test]
fn sprites_on_other_lines_do_not_use_the_limit() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    for i in 0..10 {
        put(&mut o, i, 0, 50, 1, 0);
    }
    put(&mut o, 10, 100, 0, 1, 0);
    let mut p = ppu(0x83);
    assert_eq!(draw(&mut p, &v, &o, 0)[100], 1);
}

#[test]
fn offscreen_x_sprites_still_count_toward_the_limit() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    for i in 0..5 {
        o[i * 4] = 16;
        o[i * 4 + 1] = 0;
        o[i * 4 + 2] = 1;
    }
    for i in 5..10 {
        o[i * 4] = 16;
        o[i * 4 + 1] = 168;
        o[i * 4 + 2] = 1;
    }
    put(&mut o, 10, 50, 0, 1, 0);
    let mut p = ppu(0x83);
    let r = draw(&mut p, &v, &o, 0);
    assert!(r.iter().all(|c| *c == 0));
}

#[test]
fn partly_visible_sprites_are_clipped_at_both_edges() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    o[0] = 16;
    o[1] = 4;
    o[2] = 1;
    o[4] = 16;
    o[5] = 167;
    o[6] = 1;
    let mut p = ppu(0x83);
    let r = draw(&mut p, &v, &o, 0);
    assert_eq!(&r[0..5], &[1, 1, 1, 1, 0]);
    assert_eq!(&r[155..160], &[0, 0, 0, 0, 1]);
}

#[test]
fn y_range_covers_top_and_bottom_lines_only() {
    let mut v = vram();
    tile(&mut v, 1, &[(0xFF, 0x00); 8]);
    let mut o = blank_oam();
    o[0] = 9;
    o[1] = 8;
    o[2] = 1;
    let mut p = ppu(0x83);
    assert_eq!(draw(&mut p, &v, &o, 0)[0], 1);
    assert_eq!(draw(&mut p, &v, &o, 1)[0], 0);
}

// FNV-1a over the frame bytes, simple and fixed, so the golden value can be rechecked by hand.
fn fnv1a(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in data {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[test]
fn fnv1a_known_values() {
    assert_eq!(fnv1a(b""), 0xcbf29ce484222325);
    assert_eq!(fnv1a(b"a"), 0xaf63dc4c8601ec8c);
}

fn hand_built_frame() -> Vec<u8> {
    let mut v = vram();
    tile(&mut v, 0, &[(0x00, 0x00); 8]);
    tile(&mut v, 1, &[(0xAA, 0x55); 8]);
    tile(
        &mut v,
        2,
        &[(0xFF, 0x00), (0x81, 0x00), (0xFF, 0xFF), (0x3C, 0x42)],
    );
    for i in 0..32 {
        v[0x1800 + i] = (i % 2) as u8;
    }
    let mut o = blank_oam();
    put(&mut o, 0, 8, 8, 2, 0x00);
    put(&mut o, 1, 12, 8, 2, 0x30);
    put(&mut o, 2, 12, 12, 2, 0x80);
    put(&mut o, 3, 152, 140, 2, 0x40);
    put(&mut o, 4, 100, 70, 2, 0x20);
    let mut p = ppu(0x97);
    p.write(0xFF47, 0xE4);
    for y in 0..HEIGHT as u8 {
        p.ly = y;
        p.render_line(&v, &o);
    }
    p.framebuffer().to_vec()
}

#[test]
fn golden_hash_of_hand_built_frame() {
    let f = hand_built_frame();
    assert_eq!(f.len(), WIDTH * HEIGHT);
    assert_eq!(f[8 * WIDTH + 8], 1);
    assert_eq!(f[10 * WIDTH + 8], 3);
    assert_eq!(fnv1a(&f), GOLDEN);
}

// Recompute with fnv1a over the 23,040 shade bytes if the frame or the rules change on purpose.
const GOLDEN: u64 = 9916430769063717080;
