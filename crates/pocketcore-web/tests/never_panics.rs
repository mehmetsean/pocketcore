use pocketcore_web::web::{Status, Web, FB_LEN, ROM_CAP};
use proptest::prelude::*;

const CART_TYPES: [u8; 13] = [
    0x00, 0x01, 0x02, 0x03, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x19, 0x1A, 0x1B, 0xFC,
];

fn fix(rom: &mut [u8]) {
    let sum = rom[0x134..=0x14C]
        .iter()
        .fold(0u8, |a, b| a.wrapping_sub(*b).wrapping_sub(1));
    rom[0x14D] = sum;
}

fn ready(body: &[u8], kind: u8, ram: u8, cgb: u8) -> Web {
    let mut w = Web::new();
    w.rom_mut()[0x150..0x8000].copy_from_slice(body);
    w.rom_mut()[0x100..0x104].copy_from_slice(&[0, 0xC3, 0x50, 0x01]);
    w.rom_mut()[0x143] = cgb;
    w.rom_mut()[0x147] = kind;
    w.rom_mut()[0x148] = 0;
    w.rom_mut()[0x149] = ram;
    fix(w.rom_mut());
    w
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_bytes_give_a_status(bytes in proptest::collection::vec(any::<u8>(), 0..2000)) {
        let mut w = Web::new();
        w.rom_mut()[..bytes.len()].copy_from_slice(&bytes);
        let s = w.load(bytes.len());
        prop_assert_ne!(s, Status::Ok);
        prop_assert_eq!(w.frames(1), Status::NoMachine);
    }

    #[test]
    fn fuzzed_header_gives_a_status(
        body in proptest::collection::vec(any::<u8>(), 0x8000 - 0x150),
        kind in any::<u8>(),
        rom_code in any::<u8>(),
        ram_code in any::<u8>(),
        cgb in any::<u8>(),
        len in prop_oneof![Just(0x8000usize), 0usize..0x9000],
    ) {
        let mut w = ready(&body, kind, ram_code, cgb);
        w.rom_mut()[0x148] = rom_code;
        fix(w.rom_mut());
        let s = w.load(len);
        if s == Status::Ok {
            prop_assert_eq!(w.frames(2), Status::Ok);
        } else {
            prop_assert_eq!(w.frames(1), Status::NoMachine);
        }
        prop_assert_eq!(w.load(ROM_CAP + 1), Status::TooLarge);
    }

}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn every_supported_type_runs_random_code(
        body in proptest::collection::vec(any::<u8>(), 0x8000 - 0x150),
        kind_at in 0usize..CART_TYPES.len(),
        ram in prop::sample::select(vec![0u8, 2, 3, 4, 5]),
        cgb in prop::sample::select(vec![0u8, 0x80, 0xC0]),
        presses in proptest::collection::vec(any::<u8>(), 8..16),
    ) {
        let kind = CART_TYPES[kind_at];
        let mut w = ready(&body, kind, ram, cgb);
        let status = w.load(0x8000);
        if kind == 0xFC {
            prop_assert_eq!(status, Status::Unsupported);
            return Ok(());
        }
        prop_assert_eq!(status, Status::Ok);
        for b in &presses {
            w.set_buttons(*b);
            prop_assert_eq!(w.frames(1), Status::Ok);
            prop_assert_eq!(w.fb().len(), FB_LEN);
        }
        let ran = presses.len() as u64;
        prop_assert!(w.frame_count() <= ran);
    }

    #[test]
    fn rewind_and_frames_cycle(
        body in proptest::collection::vec(any::<u8>(), 0x8000 - 0x150),
        steps in proptest::collection::vec(0usize..4, 1..6),
    ) {
        let mut w = ready(&body, 0, 0, 0);
        prop_assert_eq!(w.load(0x8000), Status::Ok);
        prop_assert_eq!(w.frames(14), Status::Ok);
        prop_assert_eq!(w.rewind_len(), 2);
        prop_assert_eq!(w.rewind(1), Status::Ok);
        prop_assert!(w.frame_count() <= 12);
        for n in steps {
            let before = w.frame_count();
            let s = w.rewind(n);
            prop_assert!(s == Status::Ok || s == Status::NoRewind);
            if s == Status::Ok {
                prop_assert!(w.frame_count() <= before);
            }
            prop_assert_eq!(w.frames(7), Status::Ok);
        }
    }
}

#[test]
fn frame_count_stops_while_the_lcd_is_off() {
    let mut body = vec![0u8; 0x8000 - 0x150];
    body[..4].copy_from_slice(&[0xAF, 0xE0, 0x40, 0x18]);
    body[4] = 0xFE;
    let mut w = ready(&body, 0, 0, 0);
    assert_eq!(w.load(0x8000), Status::Ok);
    assert_eq!(w.frames(8), Status::Ok);
    assert!(w.frame_count() < 8);
    let held = w.frame_count();
    assert_eq!(w.frames(4), Status::Ok);
    assert_eq!(w.frame_count(), held);
}
