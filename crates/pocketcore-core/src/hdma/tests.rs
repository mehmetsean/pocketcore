use super::*;
use proptest::prelude::*;

fn set(h: &mut Hdma, src: u16, dst: u16) {
    h.write(0xFF51, (src >> 8) as u8);
    h.write(0xFF52, src as u8);
    h.write(0xFF53, (dst >> 8) as u8);
    h.write(0xFF54, dst as u8);
}

#[test]
fn address_registers_mask_the_low_nibble_and_the_top_dst_bits() {
    let mut h = Hdma::new();
    set(&mut h, 0xC12F, 0xFF3F);
    assert!(h.write(0xFF55, 0x00));
    assert_eq!(h.take_block(), Some((0xC120, 0x9F30)));
}

#[test]
fn idle_reads_ff_and_address_registers_read_ff() {
    let mut h = Hdma::new();
    assert_eq!(h.read(0xFF55), 0xFF);
    set(&mut h, 0xC000, 0x8000);
    assert_eq!(h.read(0xFF51), 0xFF);
    assert_eq!(h.read(0xFF54), 0xFF);
}

#[test]
fn general_transfer_gives_length_plus_one_blocks_then_reads_ff() {
    let mut h = Hdma::new();
    set(&mut h, 0xC000, 0x8000);
    assert!(h.write(0xFF55, 0x02));
    assert_eq!(h.take_block(), Some((0xC000, 0x8000)));
    assert_eq!(h.take_block(), Some((0xC010, 0x8010)));
    assert_eq!(h.take_block(), Some((0xC020, 0x8020)));
    assert_eq!(h.take_block(), None);
    assert_eq!(h.read(0xFF55), 0xFF);
}

#[test]
fn hblank_transfer_reads_the_blocks_left_minus_one() {
    let mut h = Hdma::new();
    set(&mut h, 0xC000, 0x8000);
    assert!(!h.write(0xFF55, 0x83));
    assert!(h.waiting());
    assert_eq!(h.read(0xFF55), 0x03);
    h.take_block();
    assert_eq!(h.read(0xFF55), 0x02);
    h.take_block();
    h.take_block();
    h.take_block();
    assert!(!h.waiting());
    assert_eq!(h.read(0xFF55), 0xFF);
    assert_eq!(h.take_block(), None);
}

#[test]
fn cancel_keeps_the_count_and_sets_bit_7() {
    let mut h = Hdma::new();
    set(&mut h, 0xC000, 0x8000);
    h.write(0xFF55, 0x83);
    h.take_block();
    assert!(!h.write(0xFF55, 0x03));
    assert!(!h.waiting());
    assert_eq!(h.read(0xFF55), 0x82);
    assert_eq!(h.take_block(), None);
}

#[test]
fn destination_wraps_inside_vram() {
    let mut h = Hdma::new();
    set(&mut h, 0xC000, 0x9FF0);
    h.write(0xFF55, 0x01);
    assert_eq!(h.take_block(), Some((0xC000, 0x9FF0)));
    assert_eq!(h.take_block(), Some((0xC010, 0x8000)));
}

#[test]
fn source_wraps_at_the_end_of_the_address_space() {
    let mut h = Hdma::new();
    set(&mut h, 0xFFF0, 0x8000);
    h.write(0xFF55, 0x01);
    assert_eq!(h.take_block(), Some((0xFFF0, 0x8000)));
    assert_eq!(h.take_block(), Some((0x0000, 0x8010)));
}

#[test]
fn longest_transfer_is_128_blocks() {
    let mut h = Hdma::new();
    set(&mut h, 0x0000, 0x8000);
    h.write(0xFF55, 0x7F);
    let mut n = 0;
    while h.take_block().is_some() {
        n += 1;
    }
    assert_eq!(n, 128);
}

proptest! {
    #[test]
    fn blocks_follow_length_and_addresses(src in any::<u16>(), dst in any::<u16>(), len in 0u8..0x80) {
        let mut h = Hdma::new();
        set(&mut h, src, dst);
        prop_assert!(h.write(0xFF55, len));
        let s0 = src & 0xFFF0;
        let d0 = dst & 0x1FF0;
        let mut n: u32 = 0;
        while let Some((s, d)) = h.take_block() {
            prop_assert_eq!(s, s0.wrapping_add((n * 16) as u16));
            prop_assert_eq!(d, 0x8000 | ((d0 as u32 + n * 16) & 0x1FF0) as u16);
            n += 1;
        }
        prop_assert_eq!(n, len as u32 + 1);
        prop_assert_eq!(h.read(0xFF55), 0xFF);
    }
}
