use pocketcore_core::{Bus, Ppu, SysBus, DOTS_PER_FRAME, DOTS_PER_LINE};

const LCDC: u16 = 0xFF40;
const STAT: u16 = 0xFF41;
const LY: u16 = 0xFF44;
const LYC: u16 = 0xFF45;

fn lcd_on() -> Ppu {
    let mut p = Ppu::new();
    p.write(LCDC, 0x80);
    p
}

fn dots(p: &mut Ppu, n: u32) -> u8 {
    let mut irq = 0;
    for _ in 0..n {
        irq |= p.tick_dot();
    }
    irq
}

#[test]
fn mode_boundaries_on_a_line() {
    let mut p = lcd_on();
    assert_eq!(p.mode(), 2);
    for (at, mode) in [(79, 2), (80, 3), (251, 3), (252, 0), (455, 0)] {
        let mut q = lcd_on();
        dots(&mut q, at);
        assert_eq!(q.mode(), mode, "dot {at}");
    }
    dots(&mut p, DOTS_PER_LINE);
    assert_eq!(p.mode(), 2);
    assert_eq!(p.read(LY), 1);
}

#[test]
fn lines_144_to_153_are_mode_1() {
    for line in 144..154u32 {
        for d in [0, 100, 300, 455] {
            let mut q = lcd_on();
            dots(&mut q, line * DOTS_PER_LINE + d);
            assert_eq!(q.mode(), 1);
            assert_eq!(q.read(LY) as u32, line);
        }
    }
    let mut p = lcd_on();
    dots(&mut p, 144 * DOTS_PER_LINE - 1);
    assert_eq!(p.mode(), 0);
    dots(&mut p, 1);
    assert_eq!(p.mode(), 1);
}

#[test]
fn frame_is_70224_dots_and_wraps() {
    assert_eq!(DOTS_PER_FRAME, 70224);
    let mut p = lcd_on();
    dots(&mut p, DOTS_PER_FRAME - 1);
    assert_eq!(p.read(LY), 153);
    dots(&mut p, 1);
    assert_eq!(p.read(LY), 0);
    assert_eq!(p.dot(), 0);
    assert_eq!(p.mode(), 2);
}

#[test]
fn ly_increments_each_line() {
    let mut p = lcd_on();
    for line in 1..154u32 {
        dots(&mut p, DOTS_PER_LINE);
        assert_eq!(p.read(LY) as u32, line);
    }
}

#[test]
fn vblank_once_per_frame_at_line_144() {
    let mut p = lcd_on();
    assert_eq!(dots(&mut p, 144 * DOTS_PER_LINE - 1), 0);
    assert_eq!(p.tick_dot(), 1);
    assert_eq!(dots(&mut p, DOTS_PER_FRAME - 144 * DOTS_PER_LINE), 0);
    assert_eq!(p.frames(), 1);
    assert_eq!(dots(&mut p, 144 * DOTS_PER_LINE), 1);
    assert_eq!(p.frames(), 2);
}

#[test]
fn lyc_flag_and_stat_interrupt() {
    let mut p = lcd_on();
    p.write(LYC, 3);
    assert_eq!(p.read(STAT) & 4, 0);
    p.write(STAT, 0x40);
    assert_eq!(dots(&mut p, 3 * DOTS_PER_LINE - 1), 0);
    assert_eq!(p.tick_dot(), 2);
    assert_eq!(p.read(STAT) & 4, 4);
    assert_eq!(dots(&mut p, DOTS_PER_LINE), 0);
    assert_eq!(p.read(STAT) & 4, 0);
}

#[test]
fn lyc_flag_without_enable_does_not_fire() {
    let mut p = lcd_on();
    p.write(LYC, 1);
    assert_eq!(dots(&mut p, 2 * DOTS_PER_LINE), 0);
}

#[test]
fn mode_sources_fire_stat() {
    for (bit, at) in [
        (0x08u8, 252u32),
        (0x10, 144 * DOTS_PER_LINE),
        (0x20, DOTS_PER_LINE),
    ] {
        let mut p = lcd_on();
        p.write(STAT, bit);
        let irq = dots(&mut p, at - 1);
        assert_eq!(irq & 2, 0, "bit {bit:#x} early");
        assert_eq!(p.tick_dot() & 2, 2, "bit {bit:#x}");
    }
}

#[test]
fn rising_edge_blocks_double_fire() {
    let mut p = lcd_on();
    p.write(LYC, 0);
    let mut count = 0;
    if p.write(STAT, 0x40) & 2 != 0 {
        count += 1;
    }
    if p.write(STAT, 0x48) & 2 != 0 {
        count += 1;
    }
    for _ in 0..DOTS_PER_LINE {
        if p.tick_dot() & 2 != 0 {
            count += 1;
        }
    }
    assert_eq!(count, 1);
}

#[test]
fn overlap_then_release_fires_again() {
    let mut p = lcd_on();
    p.write(LYC, 0);
    let mut count = 0;
    if p.write(STAT, 0x60) & 2 != 0 {
        count += 1;
    }
    for _ in 0..2 * DOTS_PER_LINE - 1 {
        if p.tick_dot() & 2 != 0 {
            count += 1;
        }
    }
    assert_eq!(count, 1);
    assert_eq!(p.tick_dot() & 2, 2);
}

#[test]
fn lcd_off_resets() {
    let mut p = lcd_on();
    p.write(LYC, 0);
    p.write(STAT, 0x40);
    dots(&mut p, 5 * DOTS_PER_LINE + 77);
    p.write(LCDC, 0);
    assert_eq!(p.read(LY), 0);
    assert_eq!(p.dot(), 0);
    assert_eq!(p.mode(), 0);
    assert_eq!(p.read(STAT) & 7, 0);
    assert_eq!(dots(&mut p, DOTS_PER_FRAME * 2), 0);
    assert_eq!(p.read(LY), 0);
    assert_eq!(p.frames(), 0);
}

#[test]
fn lcd_on_starts_at_line_0() {
    let mut p = lcd_on();
    dots(&mut p, 10 * DOTS_PER_LINE);
    p.write(LCDC, 0);
    p.write(LCDC, 0x80);
    assert_eq!(p.read(LY), 0);
    assert_eq!(p.dot(), 0);
    assert_eq!(p.mode(), 2);
}

#[test]
fn stat_write_masks() {
    let mut p = Ppu::new();
    p.write(STAT, 0x00);
    assert_eq!(p.read(STAT), 0x80);
    p.write(STAT, 0xFF);
    assert_eq!(p.read(STAT), 0xF8);
    p.write(LCDC, 0x80);
    p.write(STAT, 0x87);
    assert_eq!(p.read(STAT), 0x80 | 0x04 | 2);
}

#[test]
fn plain_registers_round_trip() {
    let mut p = Ppu::new();
    for (i, a) in [
        0xFF42u16, 0xFF43, 0xFF45, 0xFF47, 0xFF48, 0xFF49, 0xFF4A, 0xFF4B,
    ]
    .iter()
    .enumerate()
    {
        p.write(*a, 0x11 * (i as u8 + 1));
        assert_eq!(p.read(*a), 0x11 * (i as u8 + 1));
    }
}

fn naive(total: u32) -> (u8, u8) {
    let t = total % DOTS_PER_FRAME;
    let ly = t / DOTS_PER_LINE;
    let d = t % DOTS_PER_LINE;
    let mode = if ly >= 144 {
        1
    } else if d < 80 {
        2
    } else if d < 252 {
        3
    } else {
        0
    };
    (ly as u8, mode)
}

#[test]
fn matches_naive_model_over_3_frames() {
    let mut p = lcd_on();
    for total in 0..3 * DOTS_PER_FRAME {
        assert_eq!((p.read(LY), p.mode()), naive(total), "dot {total}");
        p.tick_dot();
    }
    assert_eq!(p.frames(), 3);
}

#[test]
fn random_pauses_match_naive_model() {
    let mut seed = 12345u32;
    let mut p = lcd_on();
    let mut total = 0u32;
    for _ in 0..2000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = (seed >> 16) % 3000;
        dots(&mut p, n);
        total += n;
        assert_eq!((p.read(LY), p.mode()), naive(total));
    }
}

#[test]
fn bus_ticks_four_dots_per_cycle() {
    let mut bus = SysBus::new();
    bus.write(LCDC, 0x80);
    for _ in 0..20 {
        bus.idle();
    }
    assert_eq!(bus.ppu.dot(), 84);
    assert_eq!(bus.read(LCDC), 0x80);
    assert_eq!(bus.ppu.dot(), 88);
}

#[test]
fn bus_sets_vblank_and_stat_flags() {
    let mut bus = SysBus::new();
    bus.write(LCDC, 0x80);
    bus.write(STAT, 0x10);
    bus.write(0xFF0F, 0);
    for _ in 0..144 * 114 {
        bus.idle();
    }
    assert_eq!(bus.read(0xFF0F) & 3, 3);
    assert_eq!(bus.ppu.frames(), 1);
}

#[test]
fn bus_maps_registers_and_dma_register() {
    let mut bus = SysBus::new();
    bus.write(0xFF42, 9);
    assert_eq!(bus.read(0xFF42), 9);
    assert_eq!(bus.read(0xFF41) & 0x80, 0x80);
    bus.write(0xFF4D, 0x44);
    assert_eq!(bus.read(0xFF4D), 0x44);
    bus.write(0xFF46, 0x33);
    assert_eq!(bus.read(0xFF46), 0x33);
}

#[test]
fn hand_computed_ly_and_mode_table() {
    let table = [
        (0u32, 0u8, 2u8),
        (79, 0, 2),
        (80, 0, 3),
        (251, 0, 3),
        (252, 0, 0),
        (455, 0, 0),
        (456, 1, 2),
        (65664, 144, 1),
        (65665, 144, 1),
        (70223, 153, 1),
        (70224, 0, 2),
    ];
    for (at, ly, mode) in table {
        let mut p = lcd_on();
        dots(&mut p, at);
        assert_eq!((p.read(LY), p.mode()), (ly, mode), "dot {at}");
    }
}

#[test]
fn lyc_match_blocks_mode_0_source() {
    let mut p = lcd_on();
    p.write(LYC, 0);
    assert_eq!(p.write(STAT, 0x48), 2);
    assert_eq!(dots(&mut p, DOTS_PER_LINE), 0);
    assert_eq!(p.mode(), 2);
    assert_eq!(p.read(LY), 1);
}

#[test]
fn mode_1_into_line_0_overlap_fires_once() {
    let mut p = lcd_on();
    p.write(STAT, 0x30);
    let mut count = 0;
    for _ in 0..DOTS_PER_FRAME {
        if p.tick_dot() & 2 != 0 {
            count += 1;
        }
    }
    assert_eq!(p.read(LY), 0);
    assert_eq!(count, 143 + 1);
}

#[test]
fn stat_sources_set_before_lcd_on_fire_at_once() {
    for stat in [0x20u8, 0x40] {
        let mut p = Ppu::new();
        p.write(LYC, 0);
        assert_eq!(p.write(STAT, stat), 0);
        assert_eq!(p.write(LCDC, 0x80), 2, "stat {stat:#x}");
    }
}

#[test]
fn bus_register_writes_set_if() {
    let mut bus = SysBus::new();
    bus.write(STAT, 0x20);
    bus.write(0xFF0F, 0);
    bus.write(LCDC, 0x80);
    assert_eq!(bus.read(0xFF0F) & 2, 2);
    bus.write(STAT, 0);
    bus.write(0xFF0F, 0);
    bus.write(STAT, 0x40);
    assert_eq!(bus.read(0xFF0F) & 2, 2);
}
