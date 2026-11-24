mod common;
use common::*;
use pocketcore_cli::*;

const BATTERY_CODE: [u8; 21] = [
    0x3E, 0x0A, 0xEA, 0x00, 0x00, 0xFA, 0x00, 0xA0, 0xE0, 0x01, 0x3E, 0x81, 0xE0, 0x02, 0x3E, 0x5A,
    0xEA, 0x00, 0xA0, 0x18, 0xFE,
];

#[test]
fn serial_text_is_collected_in_order() {
    let r = run_rom(&plain(&serial_code("Hi!")), 2, None).unwrap();
    assert_eq!(r.serial, b"Hi!");
}

#[test]
fn run_covers_the_requested_cycles() {
    let r = run_rom(&plain(&SPIN), 3, None).unwrap();
    assert!(r.cycles >= 3 * 17_556);
    assert!(r.cycles < 3 * 17_556 + 7);
}

#[test]
fn halted_cpu_still_reaches_the_frame_count() {
    let r = run_rom(&plain(&[0x76]), 2, None).unwrap();
    assert!(r.cycles >= 2 * 17_556);
}

#[test]
fn blank_screen_hash_is_the_independent_literal() {
    let r = run_rom(&plain(&SPIN), 3, None).unwrap();
    assert_eq!(r.hash, blank_hash());
}

#[test]
fn tile_row_hash_matches_the_hand_drawn_picture() {
    let code = [0x21, 0x00, 0x80, 0x3E, 0xFF, 0x22, 0x22, 0x18, 0xFE];
    let r = run_rom(&plain(&code), 3, None).unwrap();
    assert_eq!(r.hash, 0xc4e2_c171_9d0c_3465);
    assert_ne!(r.hash, blank_hash());
}

#[test]
fn fnv_of_a_small_buffer_is_the_hand_computed_literal() {
    assert_eq!(fnv1a(&[1, 2, 3]), 0xd0aa_6218_672c_f5ab);
    assert_eq!(fnv1a(&[0]), 0xaf63_bd4c_8601_b7df);
}

#[test]
fn serial_buffer_is_capped() {
    let code = [0x3E, 0x41, 0xE0, 0x01, 0x3E, 0x81, 0xE0, 0x02, 0x18, 0xF6];
    let r = run_rom(&plain(&code), 100, None).unwrap();
    assert_eq!(r.serial.len(), MAX_SERIAL_BYTES);
    assert_eq!(MAX_SERIAL_BYTES, 65_536);
    assert!(r.serial.iter().all(|b| *b == 0x41));
}

#[test]
fn same_rom_gives_the_same_hash_twice() {
    let rom = plain(&serial_code("ab"));
    assert_eq!(
        run_rom(&rom, 2, None).unwrap().hash,
        run_rom(&rom, 2, None).unwrap().hash
    );
}

#[test]
fn title_is_read_from_the_header() {
    let mut r = plain(&SPIN);
    r[0x134..0x137].copy_from_slice(b"ABC");
    r[0x14D] = r[0x14D].wrapping_sub(0x41 + 0x42 + 0x43);
    assert_eq!(run_rom(&r, 1, None).unwrap().title, "ABC");
}

#[test]
fn battery_ram_comes_back_as_plain_bytes() {
    let r = run_rom(&rom(0x03, 2, &BATTERY_CODE), 2, None).unwrap();
    assert_eq!(r.serial, [0u8]);
    let save = r.save.unwrap();
    assert_eq!(save.len(), 0x2000);
    assert_eq!(save[0], 0x5A);
    assert_eq!(save[1], 0);
}

#[test]
fn saved_bytes_are_loaded_on_the_next_run() {
    let image = rom(0x03, 2, &BATTERY_CODE);
    let mut save = vec![0u8; 0x2000];
    save[0] = 0x31;
    let r = run_rom(&image, 2, Some(&save)).unwrap();
    assert_eq!(r.serial, [0x31]);
}

#[test]
fn no_battery_means_no_save() {
    assert_eq!(run_rom(&plain(&SPIN), 1, None).unwrap().save, None);
    let ram_only = rom(0x02, 2, &SPIN);
    assert_eq!(run_rom(&ram_only, 1, None).unwrap().save, None);
}

#[test]
fn save_of_the_wrong_length_is_rejected() {
    let image = rom(0x03, 2, &BATTERY_CODE);
    let e = run_rom(&image, 1, Some(&[0u8; 5])).unwrap_err();
    assert_eq!(
        e.to_string(),
        "bad save: save has 5 bytes, cartridge RAM has 8192"
    );
    assert_eq!(e.exit_code(), 5);
}

#[test]
fn save_is_ignored_without_a_battery() {
    let r = run_rom(&plain(&SPIN), 1, Some(&[1, 2, 3]));
    assert!(r.is_ok());
}

#[test]
fn bad_rom_errors_are_typed() {
    let e = run_rom(&[], 1, None).unwrap_err();
    assert_eq!(e, CliError::Cart(pocketcore_core::CartError::TooShort(0)));
    assert_eq!(
        e.to_string(),
        "bad ROM: image has 0 bytes, header needs 336"
    );
    assert_eq!(e.exit_code(), 4);

    let mut sum = plain(&SPIN);
    sum[0x14D] ^= 0xFF;
    assert_eq!(
        run_rom(&sum, 1, None).unwrap_err().to_string(),
        "bad ROM: header checksum 0x18, computed 0xe7"
    );

    let mapper = rom(0x20, 0, &SPIN);
    assert_eq!(
        run_rom(&mapper, 1, None).unwrap_err().to_string(),
        "bad ROM: cartridge type 0x20 is not supported"
    );

    let mut short = plain(&SPIN);
    short.truncate(0x4000);
    assert_eq!(
        run_rom(&short, 1, None).unwrap_err().to_string(),
        "bad ROM: header declares 32768 bytes, image has 16384"
    );
}

#[test]
fn verdict_texts_and_pass_flags() {
    assert!(Verdict::SerialPass.passed());
    assert!(Verdict::SignaturePass.passed());
    assert!(!Verdict::SerialFail.passed());
    assert!(!Verdict::SignatureFail.passed());
    assert_eq!(Verdict::SerialPass.detail(), "serial Passed");
    assert_eq!(Verdict::SerialFail.detail(), "serial Failed");
    assert_eq!(
        Verdict::SignaturePass.detail(),
        "register signature 3 5 8 13 21 34"
    );
    assert_eq!(Verdict::SignatureFail.detail(), "register signature 0x42");
}

#[test]
fn serial_verdicts() {
    let cases = [
        ("cpu_instrs\n\nPassed", Some(Verdict::SerialPass)),
        ("01:Failed", Some(Verdict::SerialFail)),
        ("Pass", None),
        ("passed", None),
    ];
    for (text, want) in cases {
        let mut m = Machine::new(&plain(&serial_code(text)), None).unwrap();
        m.run(3, false);
        assert_eq!(m.verdict(), want, "{text}");
        assert_eq!(m.serial(), text.as_bytes());
    }
}

#[test]
fn first_verdict_is_kept() {
    let mut m = Machine::new(&plain(&serial_code("FailedPassed")), None).unwrap();
    m.run(3, false);
    assert_eq!(m.verdict(), Some(Verdict::SerialFail));
}

#[test]
fn signature_verdicts() {
    let pass = plain(&signature_code(3, 5, 8, 13, 21, 34));
    let fail = plain(&signature_code(0x42, 0x42, 0x42, 0x42, 0x42, 0x42));
    let mixed = plain(&signature_code(3, 5, 8, 13, 21, 35));
    for (image, want) in [
        (pass, Some(Verdict::SignaturePass)),
        (fail, Some(Verdict::SignatureFail)),
        (mixed, None),
    ] {
        let mut m = Machine::new(&image, None).unwrap();
        m.run(1, false);
        assert_eq!(m.verdict(), want);
    }
}

#[test]
fn stop_on_verdict_ends_early() {
    let image = plain(&signature_code(3, 5, 8, 13, 21, 34));
    let mut early = Machine::new(&image, None).unwrap();
    early.run(100, true);
    assert!(early.cycles() < 17_556);
    let mut full = Machine::new(&image, None).unwrap();
    full.run(2, false);
    assert!(full.cycles() >= 2 * 17_556);
}

fn cgb(code: &[u8]) -> Vec<u8> {
    let mut r = plain(code);
    r[0x143] = 0x80;
    r[0x14D] = r[0x14D].wrapping_sub(0x80);
    r
}

fn paint(lo: u8, hi: u8) -> Vec<u8> {
    let code = [
        0x3E, 0x80, 0xE0, 0x68, 0x3E, lo, 0xE0, 0x69, 0x3E, hi, 0xE0, 0x69, 0x18, 0xFE,
    ];
    cgb(&code)
}

#[test]
fn dmg_hash_stays_the_shade_buffer_hash() {
    let r = run_rom(&plain(&SPIN), 3, None).unwrap();
    assert_eq!(r.hash, 0xeca4_7f65_4990_2b25);
    assert_eq!(r.hash, fnv1a(&vec![0u8; 160 * 144]));
}

#[test]
fn cgb_hash_covers_the_rgb_buffer() {
    let r = run_rom(&cgb(&SPIN), 3, None).unwrap();
    assert_eq!(r.hash, fnv1a(&vec![0u8; 160 * 144 * 3]));
    assert_ne!(r.hash, blank_hash());
}

#[test]
fn two_different_cgb_images_give_different_hashes() {
    let red = run_rom(&paint(0x1F, 0x00), 3, None).unwrap();
    let green = run_rom(&paint(0xE0, 0x03), 3, None).unwrap();
    let mut red_image = Vec::new();
    for _ in 0..160 * 144 {
        red_image.extend_from_slice(&[255, 0, 0]);
    }
    assert_eq!(red.hash, fnv1a(&red_image));
    assert_ne!(red.hash, green.hash);
}

fn store(code: &mut Vec<u8>, addr: u16, v: u8) {
    code.extend_from_slice(&[0x3E, v, 0xEA, addr as u8, (addr >> 8) as u8]);
}

fn cgb_sprite_rom() -> Vec<u8> {
    let mut c = Vec::new();
    store(&mut c, 0xFF6A, 0x8A);
    store(&mut c, 0xFF6B, 0x1F);
    store(&mut c, 0xFF6B, 0x00);
    store(&mut c, 0xFF6A, 0x94);
    store(&mut c, 0xFF6B, 0xE0);
    store(&mut c, 0xFF6B, 0x03);
    store(&mut c, 0x8010, 0xFF);
    store(&mut c, 0xFF4F, 1);
    store(&mut c, 0x8021, 0xFF);
    store(&mut c, 0xFF4F, 0);
    for (i, b) in [16, 12, 1, 0x01, 16, 8, 2, 0x0A].iter().enumerate() {
        store(&mut c, 0xFE00 + i as u16, *b);
    }
    store(&mut c, 0xFF40, 0x93);
    c.extend_from_slice(&SPIN);
    let mut r = plain(&c);
    r[0x143] = 0x80;
    r[0x14D] = r[0x14D].wrapping_sub(0x80);
    r
}

#[test]
fn cgb_sprite_scene_hash_matches_a_hand_built_picture() {
    let mut rgb = vec![0u8; 160 * 144 * 3];
    for x in 0..4 {
        rgb[x * 3 + 1] = 255;
    }
    for x in 4..12 {
        rgb[x * 3] = 255;
    }
    let r = run_rom(&cgb_sprite_rom(), 3, None).unwrap();
    assert_eq!(r.hash, fnv1a(&rgb));
    assert_eq!(r.hash, 0x8c27_979c_453f_e4a1);
    assert_ne!(r.hash, fnv1a(&vec![0u8; 160 * 144 * 3]));
}
