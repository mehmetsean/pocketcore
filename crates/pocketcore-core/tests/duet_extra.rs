use pocketcore_core::{Bus, CartError, RamBus, Regs, FLAG_C, FLAG_H, FLAG_N, FLAG_Z};

#[test]
fn register_pairs_are_high_byte_first() {
    let mut r = Regs::default();
    r.set_bc(0x1234);
    r.set_de(0xABCD);
    r.set_hl(0x00FF);
    assert_eq!((r.b, r.c), (0x12, 0x34));
    assert_eq!((r.d, r.e), (0xAB, 0xCD));
    assert_eq!((r.h, r.l), (0x00, 0xFF));
    assert_eq!(r.bc(), 0x1234);
    assert_eq!(r.de(), 0xABCD);
    assert_eq!(r.hl(), 0x00FF);
}

#[test]
fn set_af_drops_the_low_flag_bits() {
    let mut r = Regs::default();
    r.set_af(0x12FF);
    assert_eq!(r.a, 0x12);
    assert_eq!(r.f, 0xF0);
    assert_eq!(r.af(), 0x12F0);
    r.set_af(0x340F);
    assert_eq!(r.af(), 0x3400);
}

#[test]
fn flags_set_and_clear_one_bit_only() {
    let mut r = Regs::default();
    r.set_flag(FLAG_Z, true);
    r.set_flag(FLAG_C, true);
    assert_eq!(r.f, 0x90);
    assert!(r.flag(FLAG_Z));
    assert!(!r.flag(FLAG_N));
    assert!(!r.flag(FLAG_H));
    r.set_flag(FLAG_Z, false);
    assert_eq!(r.f, FLAG_C);
    r.set_flag(FLAG_C, false);
    assert_eq!(r.f, 0);
}

#[test]
fn flag_with_two_bits_needs_both() {
    let mut r = Regs::default();
    r.set_flag(FLAG_Z, true);
    assert!(!r.flag(FLAG_Z | FLAG_C));
    r.set_flag(FLAG_C, true);
    assert!(r.flag(FLAG_Z | FLAG_C));
}

#[test]
fn ram_bus_load_wraps_at_the_top() {
    let mut bus = RamBus::new();
    bus.load(0xFFFE, &[1, 2, 3, 4]);
    assert_eq!(bus.read(0xFFFE), 1);
    assert_eq!(bus.read(0xFFFF), 2);
    assert_eq!(bus.read(0x0000), 3);
    assert_eq!(bus.read(0x0001), 4);
    assert_eq!(bus.mem.len(), 0x10000);
}

#[test]
fn ram_bus_pending_is_ie_and_if_low_five_bits() {
    let mut bus = RamBus::default();
    bus.write(0xFFFF, 0xFF);
    bus.write(0xFF0F, 0xE5);
    assert_eq!(bus.pending(), 0x05);
    bus.write(0xFFFF, 0x04);
    assert_eq!(bus.pending(), 0x04);
    bus.write(0xFFFF, 0x00);
    assert_eq!(bus.pending(), 0);
}

#[test]
fn ram_bus_clear_if_clears_one_bit() {
    let mut bus = RamBus::new();
    bus.write(0xFF0F, 0x1F);
    bus.clear_if(2);
    assert_eq!(bus.read(0xFF0F), 0x1B);
    bus.clear_if(0);
    assert_eq!(bus.read(0xFF0F), 0x1A);
}

#[test]
fn ram_bus_idle_and_speed_switch_do_nothing() {
    let mut bus = RamBus::new();
    bus.load(0, &[7; 16]);
    bus.idle();
    assert!(!bus.speed_switch());
    assert_eq!(&bus.mem[..16], &[7; 16]);
}

#[test]
fn cart_errors_read_as_plain_text() {
    let cases = [
        (
            CartError::TooShort(9),
            "image has 9 bytes, header needs 336",
        ),
        (
            CartError::BadChecksum {
                stored: 0x0A,
                computed: 0xF1,
            },
            "header checksum 0x0a, computed 0xf1",
        ),
        (CartError::BadRomSize(0x09), "unknown ROM size code 0x09"),
        (CartError::BadRamSize(0x01), "unknown RAM size code 0x01"),
        (
            CartError::RomLength {
                expected: 65536,
                found: 32768,
            },
            "header declares 65536 bytes, image has 32768",
        ),
        (
            CartError::Unsupported(0x1C),
            "cartridge type 0x1c is not supported",
        ),
        (
            CartError::SaveLength {
                expected: 8192,
                found: 3,
            },
            "save has 3 bytes, cartridge RAM has 8192",
        ),
    ];
    for (e, text) in cases {
        assert_eq!(e.to_string(), text);
    }
}
