use pocketcore_core::{Bus, Cartridge, SysBus};
use proptest::prelude::*;

fn bus(flag: u8) -> SysBus {
    let mut rom = vec![0u8; 0x8000];
    rom[0x143] = flag;
    let sum = rom[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
    rom[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
    SysBus::with_cartridge(Cartridge::parse(&rom).unwrap())
}

fn fill(b: &mut SysBus, at: usize, n: usize) {
    for i in 0..n {
        b.mem[at + i] = (i % 251) as u8 + 1;
    }
}

fn regs(b: &mut SysBus, src: u16, dst: u16) {
    b.write(0xFF51, (src >> 8) as u8);
    b.write(0xFF52, src as u8);
    b.write(0xFF53, (dst >> 8) as u8);
    b.write(0xFF54, dst as u8);
}

#[test]
fn general_copy_is_immediate_and_reads_ff_after() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF55, 0x01);
    assert_eq!(b.mem[0x8000], 1);
    assert_eq!(b.mem[0x801F], 32);
    assert_eq!(b.mem[0x8020], 0);
    assert_eq!(b.read(0xFF55), 0xFF);
}

#[test]
fn general_copy_stalls_8_cycles_per_block_and_16_at_double_speed() {
    let mut b = bus(0x80);
    b.write(0xFF40, 0x91);
    regs(&mut b, 0xC000, 0x8000);
    let before = b.ppu.dot();
    b.write(0xFF55, 0x01);
    assert_eq!(b.ppu.dot() - before, (2 * 8 + 1) * 4);
    b.write(0xFF4D, 1);
    b.cgb.switch_speed();
    let before = b.ppu.dot();
    b.write(0xFF55, 0x00);
    assert_eq!(b.ppu.dot() - before, 8 * 4);
}

#[test]
fn copy_goes_to_the_vram_bank_selected_by_vbk() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 16);
    b.write(0xFF4F, 1);
    regs(&mut b, 0xC000, 0x9800);
    b.write(0xFF55, 0x00);
    assert_eq!(b.read(0x9800), 1);
    assert_eq!(b.cgb.vram1()[0x1800], 1);
    assert_eq!(b.mem[0x9800], 0);
    b.write(0xFF4F, 0);
    assert_eq!(b.read(0x9800), 0);
}

#[test]
fn source_in_wram_bank_and_cartridge_rom_are_read() {
    let mut b = bus(0x80);
    b.write(0xFF70, 3);
    b.write(0xD000, 0x66);
    regs(&mut b, 0xD000, 0x8000);
    b.write(0xFF55, 0x00);
    assert_eq!(b.mem[0x8000], 0x66);
    regs(&mut b, 0x0140, 0x8100);
    b.write(0xFF55, 0x00);
    assert_eq!(b.mem[0x8103], 0x80);
}

#[test]
fn masked_registers_pick_the_expected_addresses() {
    let mut b = bus(0x80);
    b.mem[0xC120] = 0x5A;
    regs(&mut b, 0xC12F, 0xFF3F);
    b.write(0xFF55, 0x00);
    assert_eq!(b.mem[0x9F30], 0x5A);
}

fn lcd_at_dot(b: &mut SysBus, dot: u32) {
    b.write(0xFF40, 0x91);
    while b.ppu.dot() < dot {
        b.idle();
    }
}

#[test]
fn hblank_copies_one_block_when_mode_3_ends() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF40, 0x91);
    b.write(0xFF55, 0x81);
    assert_eq!(b.read(0xFF55), 0x01);
    while b.ppu.dot() < 248 {
        b.idle();
    }
    assert_eq!(b.mem[0x8000], 0);
    while b.ppu.dot() < 252 {
        b.idle();
    }
    assert_eq!(b.mem[0x8000], 1);
    assert_eq!(b.mem[0x800F], 16);
    assert_eq!(b.mem[0x8010], 0);
    assert_eq!(b.read(0xFF55), 0x00);
    for _ in 0..114 {
        b.idle();
    }
    assert_eq!(b.mem[0x8010], 17);
    assert_eq!(b.mem[0x801F], 32);
    assert_eq!(b.read(0xFF55), 0xFF);
    for _ in 0..114 {
        b.idle();
    }
    assert_eq!(b.mem[0x8020], 0);
}

#[test]
fn hblank_copy_never_runs_in_vblank_or_with_the_lcd_off() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 16);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF55, 0x80);
    for _ in 0..300 {
        b.idle();
    }
    assert_eq!(b.mem[0x8000], 0);
    lcd_at_dot(&mut b, 0);
    while b.ppu.mode() != 1 {
        b.idle();
    }
    b.write(0xFF55, 0x80);
    b.mem[0x8000] = 0;
    for _ in 0..10 * 114 - 1 {
        b.idle();
    }
    assert_eq!(b.mem[0x8000], 0);
}

#[test]
fn writing_bit_7_clear_cancels_and_reads_back_the_left_count() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF40, 0x91);
    b.write(0xFF55, 0x83);
    while b.ppu.dot() < 252 {
        b.idle();
    }
    assert_eq!(b.mem[0x8000], 1);
    b.write(0xFF55, 0x03);
    assert_eq!(b.read(0xFF55), 0x82);
    for _ in 0..300 {
        b.idle();
    }
    assert_eq!(b.mem[0x8010], 0);
    assert_eq!(b.read(0xFF55), 0x82);
}

#[test]
fn registers_are_plain_memory_in_dmg_mode() {
    let mut b = bus(0x00);
    fill(&mut b, 0xC000, 16);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF55, 0x00);
    assert_eq!(b.mem[0x8000], 0);
    assert_eq!(b.read(0xFF55), 0x00);
    assert_eq!(b.read(0xFF51), 0xC0);
}

#[test]
fn oam_dma_blocks_hdma_register_writes() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF46, 0xC0);
    b.idle();
    b.write(0xFF55, 0x00);
    for _ in 0..170 {
        b.idle();
    }
    assert_eq!(b.read(0xFF55), 0xFF);
    assert_eq!(b.mem[0x8000], 0);
    assert_eq!(b.cgb.vram1()[0], 0);
    b.write(0xFF55, 0x00);
    assert_eq!(b.mem[0x8000], 1);
}

fn at(b: &mut SysBus, ly: u8, dot: u32) {
    while !(b.ppu.read(0xFF44) == ly && b.ppu.dot() >= dot) {
        b.idle();
    }
}

#[test]
fn hblank_block_lands_at_dot_252_of_line_143() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF40, 0x91);
    at(&mut b, 143, 0);
    b.write(0xFF55, 0x80);
    at(&mut b, 143, 248);
    assert_eq!(b.mem[0x8000], 0);
    at(&mut b, 143, 252);
    assert_eq!(b.mem[0x8000], 1);
    assert_eq!(b.mem[0x800F], 16);
    assert_eq!(b.read(0xFF55), 0xFF);
}

#[test]
fn hblank_transfer_waits_through_vblank_after_line_143() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF40, 0x91);
    at(&mut b, 143, 0);
    b.write(0xFF55, 0x81);
    at(&mut b, 143, 252);
    assert_eq!(b.mem[0x8000], 1);
    assert_eq!(b.mem[0x8010], 0);
    assert_eq!(b.read(0xFF55), 0x00);
    at(&mut b, 0, 248);
    assert_eq!(b.mem[0x8010], 0);
    assert_eq!(b.read(0xFF55), 0x00);
    at(&mut b, 0, 252);
    assert_eq!(b.mem[0x8010], 17);
    assert_eq!(b.mem[0x801F], 32);
    assert_eq!(b.read(0xFF55), 0xFF);
}

#[test]
fn hblank_blocks_land_at_dot_252_at_double_speed() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    b.write(0xFF4D, 1);
    b.cgb.switch_speed();
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF40, 0x91);
    b.write(0xFF55, 0x81);
    at(&mut b, 0, 248);
    assert_eq!(b.mem[0x8000], 0);
    at(&mut b, 0, 252);
    assert_eq!(b.mem[0x8000], 1);
    assert_eq!(b.mem[0x8010], 0);
    for _ in 0..227 {
        b.idle();
    }
    assert_eq!(b.mem[0x8010], 0);
    b.idle();
    assert_eq!(b.mem[0x8010], 17);
    assert_eq!(b.read(0xFF55), 0xFF);
}

#[test]
fn lcd_off_mid_transfer_copies_nothing_until_it_is_on_again() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF40, 0x91);
    b.write(0xFF55, 0x82);
    at(&mut b, 0, 252);
    assert_eq!(b.mem[0x8000], 1);
    assert_eq!(b.mem[0x8010], 0);
    b.write(0xFF40, 0x11);
    for _ in 0..1000 {
        b.idle();
    }
    assert_eq!(b.mem[0x8010], 0);
    assert_eq!(b.read(0xFF55), 0x01);
    b.write(0xFF40, 0x91);
    at(&mut b, 0, 248);
    assert_eq!(b.mem[0x8010], 0);
    at(&mut b, 0, 252);
    assert_eq!(b.mem[0x8010], 17);
    assert_eq!(b.mem[0x8020], 0);
    assert_eq!(b.read(0xFF55), 0x00);
}

#[test]
fn hblank_write_with_bit_7_set_restarts_with_the_new_count() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 128);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF40, 0x91);
    b.write(0xFF55, 0x83);
    at(&mut b, 0, 252);
    assert_eq!(b.mem[0x8000], 1);
    assert_eq!(b.read(0xFF55), 0x02);
    b.write(0xFF55, 0x81);
    assert_eq!(b.read(0xFF55), 0x01);
    at(&mut b, 1, 252);
    assert_eq!(b.mem[0x8010], 17);
    assert_eq!(b.read(0xFF55), 0x00);
    at(&mut b, 2, 252);
    assert_eq!(b.mem[0x8020], 33);
    assert_eq!(b.read(0xFF55), 0xFF);
    at(&mut b, 3, 252);
    assert_eq!(b.mem[0x8030], 0);
}

#[test]
fn general_write_while_an_hblank_transfer_waits_cancels_it_without_copying() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 64);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF40, 0x91);
    b.write(0xFF55, 0x83);
    let before = b.ppu.dot();
    b.write(0xFF55, 0x01);
    assert_eq!(b.ppu.dot() - before, 4);
    assert_eq!(b.mem[0x8000], 0);
    assert_eq!(b.read(0xFF55), 0x83);
    at(&mut b, 1, 252);
    assert_eq!(b.mem[0x8000], 0);
}

#[test]
fn source_in_vram_bank_1_is_read_when_vbk_selects_it() {
    let mut b = bus(0x80);
    b.write(0xFF4F, 1);
    b.write(0x8000, 0x77);
    assert_eq!(b.mem[0x8000], 0);
    regs(&mut b, 0x8000, 0x8100);
    b.write(0xFF55, 0x00);
    assert_eq!(b.cgb.vram1()[0x100], 0x77);
    assert_eq!(b.mem[0x8100], 0);
}

#[test]
fn source_wraps_from_ffff_to_0000() {
    let mut rom = vec![0u8; 0x8000];
    rom[0x143] = 0x80;
    for (i, v) in rom.iter_mut().enumerate().take(16) {
        *v = 0x40 + i as u8;
    }
    let sum = rom[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
    rom[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
    let mut b = SysBus::with_cartridge(Cartridge::parse(&rom).unwrap());
    for i in 0..16 {
        b.mem[0xFFF0 + i] = 0x90 + i as u8;
    }
    regs(&mut b, 0xFFFF, 0x8000);
    b.write(0xFF55, 0x01);
    for i in 0..16 {
        assert_eq!(b.mem[0x8000 + i], 0x90 + i as u8);
        assert_eq!(b.mem[0x8010 + i], 0x40 + i as u8);
    }
    assert_eq!(b.read(0xFF55), 0xFF);
}

#[test]
fn longest_transfer_copies_128_blocks() {
    let mut b = bus(0x80);
    fill(&mut b, 0xC000, 2048);
    regs(&mut b, 0xC000, 0x8000);
    b.write(0xFF55, 0x7F);
    for i in 0..2048 {
        assert_eq!(b.mem[0x8000 + i], (i % 251) as u8 + 1);
    }
    assert_eq!(b.mem[0x8800], 0);
    assert_eq!(b.read(0xFF55), 0xFF);
}

#[test]
fn bank_registers_are_read_again_for_every_hblank_block() {
    let mut b = bus(0x80);
    for i in 0..16u16 {
        b.write(0xFF70, 2);
        b.write(0xD000 + i, 0xA0 + i as u8);
        b.write(0xD010 + i, 0xC0 + i as u8);
        b.write(0xD020 + i, 0xE0 + i as u8);
        b.write(0xFF70, 3);
        b.write(0xD000 + i, 0xB0 + i as u8);
        b.write(0xD010 + i, 0xD0 + i as u8);
        b.write(0xD020 + i, 0xF0 + i as u8);
    }
    regs(&mut b, 0xD000, 0x8000);
    b.write(0xFF70, 2);
    b.write(0xFF4F, 0);
    b.write(0xFF40, 0x91);
    b.write(0xFF55, 0x82);
    at(&mut b, 0, 252);
    b.write(0xFF70, 3);
    b.write(0xFF4F, 1);
    at(&mut b, 1, 252);
    b.write(0xFF70, 2);
    b.write(0xFF4F, 0);
    at(&mut b, 2, 252);
    assert_eq!(b.read(0xFF55), 0xFF);
    for i in 0..16 {
        assert_eq!(b.mem[0x8000 + i], 0xA0 + i as u8);
        assert_eq!(b.cgb.vram1()[0x10 + i], 0xD0 + i as u8);
        assert_eq!(b.mem[0x8020 + i], 0xE0 + i as u8);
        assert_eq!(b.cgb.vram1()[i], 0);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn general_copy_matches_a_plain_model(
        src_block in 0u16..0x100,
        dst_block in 0u16..0x200,
        len in 0u8..0x40,
    ) {
        let mut b = bus(0x80);
        fill(&mut b, 0xC000, 0x1000);
        let src = 0xC000 + src_block * 16;
        let dst = 0x8000 + dst_block * 16;
        regs(&mut b, src, dst);
        b.write(0xFF55, len);
        let n = (len as usize + 1) * 16;
        for i in 0..0x2000usize {
            let off = i as isize - (dst as isize - 0x8000);
            let off = off.rem_euclid(0x2000) as usize;
            let want = if off < n {
                b.mem[src as usize + off]
            } else {
                0
            };
            prop_assert_eq!(b.mem[0x8000 + i], want);
        }
    }
}
