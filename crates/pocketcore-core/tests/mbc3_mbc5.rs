use pocketcore_core::{CartError, Cartridge, Mapper};
use proptest::prelude::*;

const BANK: usize = 0x4000;

fn build(kind: u8, rom_code: u8, ram_code: u8) -> Vec<u8> {
    let mut rom = vec![0u8; 0x8000 << rom_code];
    rom[0x147] = kind;
    rom[0x148] = rom_code;
    rom[0x149] = ram_code;
    let sum = rom[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
    rom[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
    for bank in 0..rom.len() / BANK {
        rom[bank * BANK + 0x100] = (bank & 0xFF) as u8;
        rom[bank * BANK + 0x101] = (bank >> 8) as u8;
    }
    rom
}

fn fix_sum(rom: &mut [u8]) {
    let sum = rom[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
    rom[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
}

fn bank_at(c: &Cartridge, base: u16) -> usize {
    c.read(base + 0x100) as usize | (c.read(base + 0x101) as usize) << 8
}

fn cart(kind: u8, rom_code: u8, ram_code: u8) -> Cartridge {
    Cartridge::parse(&build(kind, rom_code, ram_code)).unwrap()
}

#[test]
fn header_type_bytes() {
    let table = [
        (0x0F, Mapper::Mbc3, true, true, 0),
        (0x10, Mapper::Mbc3, true, true, 0x8000),
        (0x11, Mapper::Mbc3, false, false, 0),
        (0x12, Mapper::Mbc3, false, false, 0x8000),
        (0x13, Mapper::Mbc3, true, false, 0x8000),
        (0x19, Mapper::Mbc5, false, false, 0),
        (0x1A, Mapper::Mbc5, false, false, 0x8000),
        (0x1B, Mapper::Mbc5, true, false, 0x8000),
    ];
    for (kind, mapper, battery, clock, ram) in table {
        let c = cart(kind, 1, 3);
        assert_eq!(c.mapper(), mapper, "type {kind:#04x}");
        assert_eq!(c.has_battery(), battery, "type {kind:#04x}");
        assert_eq!(c.has_rtc(), clock, "type {kind:#04x}");
        assert_eq!(c.header().ram_size, ram, "type {kind:#04x}");
    }
}

#[test]
fn other_mapper_types_are_unsupported() {
    for kind in [0x04, 0x05, 0x06, 0x08, 0x1C, 0x1D, 0x1E, 0x20, 0xFC, 0xFF] {
        assert_eq!(
            Cartridge::parse(&build(kind, 0, 0)).unwrap_err(),
            CartError::Unsupported(kind)
        );
    }
}

#[test]
fn mbc5_nine_bit_rom_bank() {
    let mut c = cart(0x19, 8, 0);
    assert_eq!(bank_at(&c, 0x4000), 1);
    c.write(0x2000, 0x34);
    c.write(0x3000, 1);
    assert_eq!(bank_at(&c, 0x4000), 0x134);
    c.write(0x2000, 0xFF);
    assert_eq!(bank_at(&c, 0x4000), 0x1FF);
    c.write(0x3000, 0);
    assert_eq!(bank_at(&c, 0x4000), 0xFF);
    c.write(0x3000, 0xFE);
    assert_eq!(bank_at(&c, 0x4000), 0xFF);
}

#[test]
fn mbc5_bank_zero_is_selectable_and_low_window_stays() {
    let mut c = cart(0x19, 3, 0);
    c.write(0x2000, 0);
    assert_eq!(bank_at(&c, 0x4000), 0);
    assert_eq!(bank_at(&c, 0x0000), 0);
}

#[test]
fn mbc5_bank_wraps_on_small_rom() {
    let mut c = cart(0x19, 1, 0);
    c.write(0x2000, 0x05);
    c.write(0x3000, 1);
    assert_eq!(bank_at(&c, 0x4000), 0x105 % 4);
}

#[test]
fn mbc5_sixteen_ram_banks() {
    let mut c = cart(0x1B, 0, 4);
    assert_eq!(c.header().ram_size, 0x20000);
    c.write(0x0000, 0x0A);
    for bank in 0..16u8 {
        c.write(0x4000, bank);
        c.write(0xA000, 0x40 + bank);
    }
    for bank in 0..16u8 {
        c.write(0x4000, bank);
        assert_eq!(c.read(0xA000), 0x40 + bank);
    }
    c.write(0x4000, 0x1F);
    assert_eq!(c.read(0xA000), 0x40 + 15);
    assert_eq!(c.save_ram()[3 * 0x2000], 0x43);
}

#[test]
fn mbc3_rom_bank_zero_reads_one() {
    let mut c = cart(0x11, 5, 0);
    c.write(0x2000, 0);
    assert_eq!(bank_at(&c, 0x4000), 1);
    c.write(0x2000, 0x80);
    assert_eq!(bank_at(&c, 0x4000), 1);
    c.write(0x2000, 0x7F);
    assert_eq!(bank_at(&c, 0x4000), 0x7F % 64);
    c.write(0x2000, 0x21);
    assert_eq!(bank_at(&c, 0x4000), 0x21);
}

#[test]
fn mbc3_ram_banks_and_empty_selects() {
    let mut c = cart(0x13, 0, 3);
    c.write(0x0000, 0x0A);
    for bank in 0..4u8 {
        c.write(0x4000, bank);
        c.write(0xA000, 0x10 + bank);
    }
    c.write(0x4000, 2);
    assert_eq!(c.read(0xA000), 0x12);
    c.write(0x4000, 5);
    assert_eq!(c.read(0xA000), 0xFF);
    c.write(0x4000, 0x0D);
    assert_eq!(c.read(0xA000), 0xFF);
    assert_eq!(c.save_ram().len(), 0x8000);
}

fn latch(c: &mut Cartridge) {
    c.write(0x6000, 0);
    c.write(0x6000, 1);
}

fn read_reg(c: &mut Cartridge, reg: u8) -> u8 {
    c.write(0x4000, reg);
    c.read(0xA000)
}

#[test]
fn mbc3_rtc_latch_through_the_bus() {
    let mut c = cart(0x10, 0, 2);
    c.write(0x0000, 0x0A);
    c.set_time(0);
    c.set_time(3725);
    assert_eq!(read_reg(&mut c, 0x08), 0);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x08), 5);
    assert_eq!(read_reg(&mut c, 0x09), 2);
    assert_eq!(read_reg(&mut c, 0x0A), 1);
    assert_eq!(read_reg(&mut c, 0x0B), 0);
    assert_eq!(read_reg(&mut c, 0x0C), 0);
    c.set_time(3726);
    assert_eq!(read_reg(&mut c, 0x08), 5);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x08), 6);
}

#[test]
fn mbc3_rtc_needs_ram_enable() {
    let mut c = cart(0x0F, 0, 0);
    c.set_time(0);
    c.set_time(9);
    latch(&mut c);
    c.write(0x4000, 0x08);
    assert_eq!(c.read(0xA000), 0xFF);
    c.write(0x0000, 0x0A);
    assert_eq!(c.read(0xA000), 9);
    c.write(0x0000, 0x00);
    assert_eq!(c.read(0xA000), 0xFF);
}

#[test]
fn mbc3_rtc_write_halt_and_day_carry() {
    let mut c = cart(0x0F, 0, 0);
    c.write(0x0000, 0x0A);
    c.write(0x4000, 0x0C);
    c.write(0xA000, 0x40);
    c.set_time(1000);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x0C), 0x40);
    assert_eq!(read_reg(&mut c, 0x08), 0);
    c.write(0x4000, 0x0B);
    c.write(0xA000, 0xFF);
    c.write(0x4000, 0x0C);
    c.write(0xA000, 0x01);
    c.set_time(1000 + 86_400);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x0C), 0x80);
    assert_eq!(read_reg(&mut c, 0x0B), 0);
    c.write(0x4000, 0x0C);
    c.write(0xA000, 0x00);
    c.set_time(1000 + 2 * 86_400);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x0C), 0x00);
    assert_eq!(read_reg(&mut c, 0x0B), 1);
}

#[test]
fn mbc3_rtc_carry_bit_sets_and_clears() {
    let mut c = cart(0x0F, 0, 0);
    c.write(0x0000, 0x0A);
    c.set_time(0);
    c.set_time(512 * 86_400 + 3);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x0C), 0x80);
    assert_eq!(read_reg(&mut c, 0x08), 3);
    c.write(0x4000, 0x0C);
    c.write(0xA000, 0x00);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x0C), 0x00);
}

#[test]
fn rtc_bytes_are_saved_with_battery_ram() {
    let mut c = cart(0x10, 0, 2);
    c.write(0x0000, 0x0A);
    c.write(0x4000, 0);
    c.write(0xA000, 0x77);
    c.set_time(0);
    c.set_time(100);
    latch(&mut c);
    let save = c.save_ram();
    assert_eq!(save.len(), 0x2000 + 18);
    assert_eq!(save[0], 0x77);
    assert_eq!(save[0x2000], 40);
    assert_eq!(save[0x2001], 1);
    assert_eq!(save[0x2005], 40);
    assert_eq!(save[0x2000 + 10], 100);
    let mut d = cart(0x10, 0, 2);
    d.load_ram(&save).unwrap();
    d.set_time(130);
    d.write(0x0000, 0x0A);
    assert_eq!(read_reg(&mut d, 0x08), 40);
    latch(&mut d);
    assert_eq!(read_reg(&mut d, 0x08), 10);
    assert_eq!(read_reg(&mut d, 0x09), 2);
    d.write(0x4000, 0);
    assert_eq!(d.read(0xA000), 0x77);
}

#[test]
fn clock_only_save_is_just_the_rtc_bytes() {
    let c = cart(0x0F, 0, 0);
    assert_eq!(c.save_ram().len(), 18);
}

#[test]
fn save_length_errors_count_the_rtc_bytes() {
    let mut c = cart(0x10, 0, 2);
    assert_eq!(
        c.load_ram(&[0; 0x2000]).unwrap_err(),
        CartError::SaveLength {
            expected: 0x2000 + 18,
            found: 0x2000
        }
    );
    let mut plain = cart(0x13, 0, 2);
    assert_eq!(
        plain.load_ram(&[0; 0x2000 + 18]).unwrap_err(),
        CartError::SaveLength {
            expected: 0x2000,
            found: 0x2000 + 18
        }
    );
    assert!(plain.load_ram(&[0; 0x2000]).is_ok());
}

#[test]
fn garbage_rtc_bytes_do_not_panic() {
    let mut c = cart(0x0F, 0, 0);
    c.load_ram(&[0xFF; 18]).unwrap();
    c.set_time(u64::MAX);
    latch(&mut c);
    c.write(0x0000, 0x0A);
    let _ = read_reg(&mut c, 0x0C);
}

#[test]
fn mbc5_save_round_trip() {
    let mut c = cart(0x1B, 0, 3);
    c.write(0x0000, 0x0A);
    c.write(0x4000, 3);
    c.write(0xBFFF, 0x99);
    let save = c.save_ram();
    let mut d = cart(0x1B, 0, 3);
    d.load_ram(&save).unwrap();
    d.write(0x0000, 0x0A);
    d.write(0x4000, 3);
    assert_eq!(d.read(0xBFFF), 0x99);
    assert_eq!(d.save_ram(), save);
}

#[test]
fn mbc3_unmapped_ram_banks_read_ff() {
    for kind in [0x13, 0x10] {
        let mut c = cart(kind, 0, 3);
        c.write(0x0000, 0x0A);
        c.write(0x4000, 0);
        c.write(0xA000, 0x55);
        let mut banks: Vec<u8> = (4..8).collect();
        banks.extend(0x0D..=0xFF);
        for bank in banks {
            c.write(0x4000, bank);
            assert_eq!(c.read(0xA000), 0xFF, "type {kind:#04x} bank {bank:#04x}");
        }
    }
}

#[test]
fn clock_registers_read_on_type_0x0f() {
    let mut c = cart(0x0F, 0, 0);
    c.write(0x0000, 0x0A);
    c.set_time(0);
    c.set_time(2 * 86_400 + 3 * 3600 + 4 * 60 + 5);
    latch(&mut c);
    let wanted = [5, 4, 3, 2, 0];
    for (i, w) in wanted.iter().enumerate() {
        assert_eq!(read_reg(&mut c, 8 + i as u8), *w);
    }
    assert_eq!(read_reg(&mut c, 0x07), 0xFF);
    assert_eq!(read_reg(&mut c, 0x0D), 0xFF);
    for bank in 0..4 {
        assert_eq!(read_reg(&mut c, bank), 0xFF);
    }
}

#[test]
fn clock_writes_reduce_with_modulo() {
    let mut c = cart(0x0F, 0, 0);
    c.write(0x0000, 0x0A);
    c.set_time(0);
    c.write(0x4000, 0x08);
    c.write(0xA000, 60);
    c.write(0x4000, 0x0A);
    c.write(0xA000, 24);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x08), 0);
    assert_eq!(read_reg(&mut c, 0x0A), 0);
    c.write(0x4000, 0x08);
    c.write(0xA000, 61);
    c.write(0x4000, 0x0A);
    c.write(0xA000, 25);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x08), 1);
    assert_eq!(read_reg(&mut c, 0x0A), 1);
}

#[test]
fn first_time_value_is_a_baseline() {
    let mut c = cart(0x0F, 0, 0);
    c.write(0x0000, 0x0A);
    c.set_time(1_700_000_000);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x08), 0);
    assert_eq!(read_reg(&mut c, 0x0B), 0);
    c.set_time(1_700_000_000 + 61);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x08), 1);
    assert_eq!(read_reg(&mut c, 0x09), 1);
}

#[test]
fn huge_time_leaves_the_clock_running() {
    let mut c = cart(0x0F, 0, 0);
    c.write(0x0000, 0x0A);
    c.set_time(1_700_000_000);
    c.set_time(u64::MAX);
    c.set_time(1_700_000_005);
    latch(&mut c);
    assert_eq!(read_reg(&mut c, 0x08), 5);
    let mut save = c.save_ram();
    let n = save.len();
    save[n - 8..].copy_from_slice(&u64::MAX.to_le_bytes());
    let mut d = cart(0x0F, 0, 0);
    d.load_ram(&save).unwrap();
    d.write(0x0000, 0x0A);
    d.set_time(1_700_000_100);
    d.set_time(1_700_000_103);
    latch(&mut d);
    assert_eq!(read_reg(&mut d, 0x08), 8);
}

#[test]
fn clock_save_layout_is_pinned() {
    let mut c = cart(0x10, 0, 3);
    c.write(0x0000, 0x0A);
    c.set_time(1_700_000_000);
    for (reg, value) in [(8, 5), (9, 4), (10, 3), (11, 2), (12, 1)] {
        c.write(0x4000, reg);
        c.write(0xA000, value);
    }
    c.set_time(1_700_000_010);
    latch(&mut c);
    let save = c.save_ram();
    assert_eq!(save.len(), 0x8000 + 18);
    let wanted = [
        15, 4, 3, 2, 1, 15, 4, 3, 2, 1, 0x0A, 0xF1, 0x53, 0x65, 0, 0, 0, 0,
    ];
    assert_eq!(save[0x8000..], wanted);
}

const KINDS: [u8; 8] = [0x0F, 0x10, 0x11, 0x13, 0x19, 0x1A, 0x1B, 0x12];

proptest! {
    #[test]
    fn mbc5_bank_matches_hand_formula(
        code in 0u8..=8,
        low in any::<u8>(),
        high in any::<u8>(),
    ) {
        let mut c = cart(0x19, code, 0);
        c.write(0x2000, low);
        c.write(0x3000, high);
        let wanted = ((((high & 1) as usize) << 8) | low as usize) % (2usize << code);
        prop_assert_eq!(bank_at(&c, 0x4000), wanted);
    }

    #[test]
    fn mbc3_bank_matches_hand_formula(code in 0u8..=8, value in any::<u8>()) {
        let mut c = cart(0x11, code, 0);
        c.write(0x2000, value);
        let pick = if value & 0x7F == 0 { 1 } else { (value & 0x7F) as usize };
        prop_assert_eq!(bank_at(&c, 0x4000), pick % (2usize << code));
    }

    #[test]
    fn random_writes_never_read_out_of_bounds(
        kind in proptest::sample::select(&KINDS[..]),
        rom_code in 0u8..=8,
        ram_code in proptest::sample::select(&[0u8, 2, 3, 4, 5][..]),
        ops in proptest::collection::vec((any::<u16>(), any::<u8>()), 0..60),
        times in proptest::collection::vec(any::<u64>(), 0..4),
    ) {
        let mut c = cart(kind, rom_code, ram_code);
        let size = c.header().rom_size;
        let mut clock = times.iter();
        for (addr, value) in ops {
            c.write(addr, value);
            if let Some(t) = clock.next() {
                c.set_time(*t);
            }
            for probe in [0x0000u16, 0x3FFF, 0x4000, 0x7FFF, 0xA000, 0xBFFF, addr] {
                let _ = c.read(probe);
            }
            let bank = bank_at(&c, 0x4000);
            prop_assert!(bank < size / BANK);
        }
        prop_assert_eq!(c.save_ram().len(), c.header().ram_size + if c.has_rtc() { 18 } else { 0 });
    }

    #[test]
    fn parse_with_mapper_types_never_panics(
        kind in any::<u8>(),
        mut bytes in proptest::collection::vec(any::<u8>(), 0x150..0x400),
    ) {
        bytes[0x147] = kind;
        fix_sum(&mut bytes);
        let _ = Cartridge::parse(&bytes);
    }
}
