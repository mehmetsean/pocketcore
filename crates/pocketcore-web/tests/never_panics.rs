use pocketcore_web::web::{Status, Web};
use proptest::prelude::*;

fn fix(rom: &mut [u8]) {
    let sum = rom[0x134..=0x14C]
        .iter()
        .fold(0u8, |a, b| a.wrapping_sub(*b).wrapping_sub(1));
    rom[0x14D] = sum;
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_bytes_give_a_status(bytes in proptest::collection::vec(any::<u8>(), 0..2000)) {
        let mut w = Web::new();
        w.rom[..bytes.len()].copy_from_slice(&bytes);
        let s = w.load(bytes.len());
        prop_assert_ne!(s, Status::Ok);
        prop_assert_eq!(w.frames(1), Status::NoMachine);
    }

    #[test]
    fn valid_header_with_random_code_runs(
        body in proptest::collection::vec(any::<u8>(), 0x8000 - 0x150),
        cgb in any::<bool>(),
        buttons in any::<u8>(),
    ) {
        let mut w = Web::new();
        w.rom[0x150..0x8000].copy_from_slice(&body);
        w.rom[0x100..0x104].copy_from_slice(&[0, 0xC3, 0x50, 0x01]);
        w.rom[0x143] = if cgb { 0x80 } else { 0 };
        w.rom[0x147] = 0;
        w.rom[0x148] = 0;
        w.rom[0x149] = 0;
        fix(&mut w.rom);
        prop_assert_eq!(w.load(0x8000), Status::Ok);
        w.set_buttons(buttons);
        prop_assert_eq!(w.frames(2), Status::Ok);
        let _ = w.rewind(1);
        prop_assert_eq!(w.fb.len(), 160 * 144 * 4);
    }
}
