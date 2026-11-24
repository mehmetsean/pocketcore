use super::*;
use proptest::prelude::*;

#[test]
fn rgb_conversion_matches_hand_values() {
    assert_eq!(rgb888(0x0000), [0, 0, 0]);
    assert_eq!(rgb888(0x7FFF), [255, 255, 255]);
    assert_eq!(rgb888(0x001F), [255, 0, 0]);
    assert_eq!(rgb888(0x03E0), [0, 255, 0]);
    assert_eq!(rgb888(0x7C00), [0, 0, 255]);
    assert_eq!(rgb888(0x0010), [132, 0, 0]);
    assert_eq!(rgb888(0x0421), [8, 8, 8]);
    assert_eq!(rgb888(0x4A52), [148, 148, 148]);
}

#[test]
fn spec_reads_bit_6_as_one_and_keeps_bit_7_and_index() {
    let mut c = ColorRam::new();
    assert_eq!(c.read_spec(), 0x40);
    c.write_spec(0xFF);
    assert_eq!(c.read_spec(), 0xFF);
    c.write_spec(0x05);
    assert_eq!(c.read_spec(), 0x45);
}

#[test]
fn auto_increment_moves_the_index_after_each_write() {
    let mut c = ColorRam::new();
    c.write_spec(0x80);
    c.write_data(0x1F);
    assert_eq!(c.read_spec(), 0xC1);
    c.write_data(0x00);
    assert_eq!(c.read_spec(), 0xC2);
    assert_eq!(c.color(0, 0), 0x001F);
}

#[test]
fn auto_increment_wraps_from_63_to_0() {
    let mut c = ColorRam::new();
    c.write_spec(0xBF);
    c.write_data(0x12);
    assert_eq!(c.read_spec(), 0xC0);
    c.write_spec(0x3F);
    assert_eq!(c.read_data(), 0x12);
}

#[test]
fn no_auto_increment_keeps_the_index_and_reads_never_move_it() {
    let mut c = ColorRam::new();
    c.write_spec(0x05);
    c.write_data(0xAB);
    c.write_data(0xCD);
    assert_eq!(c.read_spec(), 0x45);
    assert_eq!(c.read_data(), 0xCD);
    c.write_spec(0x85);
    assert_eq!(c.read_data(), 0xCD);
    assert_eq!(c.read_spec(), 0xC5);
}

#[test]
fn color_uses_palette_and_id_offsets_and_masks_bit_15() {
    let mut c = ColorRam::new();
    c.write_spec(0x80 | 12);
    c.write_data(0xFF);
    c.write_data(0xFF);
    assert_eq!(c.color(1, 2), 0x7FFF);
    assert_eq!(c.color(1, 1), 0);
    assert_eq!(c.color(2, 2), 0);
}

#[test]
fn speed_switch_needs_cgb_mode_and_the_armed_bit() {
    let mut g = Cgb::new(true);
    assert!(!g.switch_speed());
    g.write_io(0xFF4D, 1);
    assert_eq!(g.read_io(0xFF4D), Some(0x7F));
    assert!(g.switch_speed());
    assert_eq!(g.read_io(0xFF4D), Some(0xFE));
    g.write_io(0xFF4D, 1);
    assert!(g.switch_speed());
    assert_eq!(g.read_io(0xFF4D), Some(0x7E));
    let mut d = Cgb::new(false);
    d.write_io(0xFF4D, 1);
    assert!(!d.switch_speed());
}

#[test]
fn bank_registers_read_back_with_unused_bits_set() {
    let mut g = Cgb::new(true);
    g.write_io(0xFF4F, 0xFF);
    assert_eq!(g.read_io(0xFF4F), Some(0xFF));
    g.write_io(0xFF4F, 0x02);
    assert_eq!(g.read_io(0xFF4F), Some(0xFE));
    g.write_io(0xFF70, 0xFF);
    assert_eq!(g.read_io(0xFF70), Some(0xFF));
    assert_eq!(g.wram_bank(), 7);
    g.write_io(0xFF70, 0);
    assert_eq!(g.wram_bank(), 1);
    assert_eq!(g.read_io(0xFF00), None);
}

#[test]
fn vram_banks_hold_separate_bytes() {
    let mut g = Cgb::new(true);
    assert!(!g.write_mem(0x8000, 1));
    g.write_io(0xFF4F, 1);
    assert!(g.write_mem(0x8000, 0x77));
    assert_eq!(g.read_mem(0x8000), Some(0x77));
    assert_eq!(g.vram1()[0], 0x77);
    g.write_io(0xFF4F, 0);
    assert_eq!(g.read_mem(0x8000), None);
}

#[test]
fn banked_memory_is_off_when_cgb_mode_is_off() {
    let mut g = Cgb::new(false);
    g.write_io(0xFF4F, 1);
    g.write_io(0xFF70, 3);
    assert!(!g.write_mem(0x8000, 1));
    assert!(!g.write_mem(0xD000, 1));
    assert_eq!(g.read_mem(0xD000), None);
}

#[test]
fn wram_bank_0_and_1_use_flat_memory_and_others_do_not() {
    let mut g = Cgb::new(true);
    g.write_io(0xFF70, 0);
    assert!(!g.write_mem(0xD000, 1));
    g.write_io(0xFF70, 1);
    assert!(!g.write_mem(0xD000, 1));
    g.write_io(0xFF70, 2);
    assert!(g.write_mem(0xD000, 2));
    assert!(!g.write_mem(0xC000, 3));
    assert!(!g.write_mem(0xCFFF, 3));
    assert!(g.write_mem(0xDFFF, 9));
    assert_eq!(g.read_mem(0xDFFF), Some(9));
}

proptest! {
    #[test]
    fn auto_increment_writes_land_in_order(
        start in 0u8..64,
        bytes in proptest::collection::vec(any::<u8>(), 1..=64),
    ) {
        let mut c = ColorRam::new();
        c.write_spec(0x80 | start);
        for b in &bytes {
            c.write_data(*b);
        }
        prop_assert_eq!(c.read_spec(), 0xC0 | ((start as usize + bytes.len()) % 64) as u8);
        for (k, b) in bytes.iter().enumerate() {
            c.write_spec(((start as usize + k) % 64) as u8);
            prop_assert_eq!(c.read_data(), *b);
        }
    }

    #[test]
    fn wram_banks_match_a_model(
        ops in proptest::collection::vec((any::<u8>(), 0u16..0x1000, any::<u8>()), 1..60),
    ) {
        let mut g = Cgb::new(true);
        let mut flat = vec![0u8; 0x1000];
        let mut model = vec![vec![0u8; 0x1000]; 8];
        for (sv, off, val) in ops {
            g.write_io(0xFF70, sv);
            let bank = (sv as usize & 7).max(1);
            if !g.write_mem(0xD000 + off, val) {
                flat[off as usize] = val;
            }
            model[bank][off as usize] = val;
        }
        for (bank, expect) in model.iter().enumerate().skip(1) {
            g.write_io(0xFF70, bank as u8);
            for off in 0..0x1000u16 {
                let got = g.read_mem(0xD000 + off).unwrap_or(flat[off as usize]);
                prop_assert_eq!(got, expect[off as usize]);
            }
        }
    }
}
