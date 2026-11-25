use pocketcore_core::{Cartridge, MAX_SPEED};
use pocketcore_web::demo::{build, DemoError, ROM_LEN, SOURCE};
use pocketcore_web::web::{joypad, Status, Web, FB_LEN, REGS_LEN, ROM_CAP, TILES_LEN};

const DARK: [u8; 4] = [32, 56, 32, 255];
const LIGHT: [u8; 4] = [232, 240, 216, 255];

const N: u32 = 40;

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn demo_after(frames: u32) -> Web {
    let mut w = Web::new();
    assert_eq!(w.load_demo(), Status::Ok);
    for _ in 0..frames {
        assert_eq!(w.frames(1), Status::Ok);
    }
    w
}

#[test]
fn demo_source_builds_and_loads() {
    let rom = build(SOURCE).unwrap();
    assert_eq!(rom.len(), ROM_LEN);
    assert_eq!(&rom[0x134..0x13E], b"POCKETDEMO");
    assert_eq!(&rom[0x100..0x104], &[0x00, 0xC3, 0x50, 0x01]);
    let cart = Cartridge::parse(&rom).unwrap();
    assert_eq!(cart.header().title, "POCKETDEMO");
    let used = rom.iter().rposition(|b| *b != 0).unwrap() + 1;
    assert!(used < 0x300, "used {used}");
}

#[test]
fn builder_rejects_bad_text() {
    assert_eq!(build("zz"), Err(DemoError::BadToken(1)));
    assert_eq!(build("00\n123"), Err(DemoError::BadToken(2)));
    assert_eq!(build("+1"), Err(DemoError::BadToken(1)));
    assert_eq!(build("@"), Err(DemoError::BadToken(1)));
    assert_eq!(build("@+1"), Err(DemoError::BadToken(1)));
    assert_eq!(build("@xyz"), Err(DemoError::BadToken(1)));
    assert_eq!(build("@7FFF\n00 01"), Err(DemoError::OutOfRange(2)));
    assert!(build("@7FFF\n00 ; end").is_ok());
    assert_eq!(build("; only a note").unwrap()[0x14D], 0xE7);
}

#[test]
fn demo_state_after_forty_frames() {
    let w = demo_after(N);
    assert_eq!(w.peek(0xFF80), Some(40));
    assert_eq!(w.peek(0xFF43), Some(40));
    assert_eq!(w.peek(0xFE01), Some(8 + 40));
    assert_eq!(w.peek(0xFF47), Some(0x93));
    assert_eq!(w.peek(0xFF48), Some(0xE4));
    assert_eq!(w.peek(0xFF49), Some(0x1B));
    assert_eq!(w.peek(0xFF40), Some(0x93));
    assert_eq!(w.peek(0x9800), Some(0));
    assert_eq!(w.peek(0x9803), Some(3));
    assert_eq!(w.peek(0x9824), Some(0));
    assert_eq!(w.frame_count(), 40);
}

#[test]
fn demo_pixels_after_forty_frames() {
    let w = demo_after(N);
    let px = |x: usize, y: usize| w.fb()[(y * 160 + x) * 4..(y * 160 + x) * 4 + 4].to_vec();
    assert_eq!(px(0, 0), vec![32, 56, 32, 255]);
    assert_eq!(px(1, 0), vec![232, 240, 216, 255]);
    assert_eq!(px(4, 0), vec![232, 240, 216, 255]);
    assert_eq!(px(5, 0), vec![32, 56, 32, 255]);
    assert_eq!(px(42, 40), vec![32, 56, 32, 255]);
    assert_eq!(px(40, 40), px(40, 0));
    assert_eq!(w.fb().len(), FB_LEN);
}

#[test]
fn demo_framebuffer_golden_hash() {
    let a = demo_after(N);
    let b = demo_after(N);
    assert_eq!(fnv(a.fb()), fnv(b.fb()));
    assert_eq!(fnv(a.fb()), 10259977207627481789);
    assert_ne!(fnv(a.fb()), fnv(demo_after(N + 1).fb()));
}

#[test]
fn tile_sheet_shows_demo_tiles() {
    let w = demo_after(N);
    assert_eq!(w.tiles().len(), TILES_LEN);
    let px = |x: usize, y: usize| w.tiles()[(y * 128 + x) * 4];
    assert_eq!(px(0, 0), 32);
    assert_eq!(px(8, 0), 232);
    assert_eq!(px(12, 0), 32);
    assert_eq!(px(16, 0), 168);
    assert_eq!(px(16, 4), 32);
    assert_eq!(px(24, 0), 88);
    assert_eq!(px(25, 0), 32);
    assert_eq!(px(32, 0), 32);
    assert_eq!(px(34, 0), 88);
}

#[test]
fn joypad_rows_from_select_bits() {
    assert_eq!(joypad(0x20, 0x01), 0xEE);
    assert_eq!(joypad(0x10, 0x10), 0xDE);
    assert_eq!(joypad(0x30, 0xFF), 0xFF);
    assert_eq!(joypad(0x00, 0x11), 0xCE);
    assert_eq!(joypad(0x20, 0xF0), 0xEF);
    assert_eq!(joypad(0x10, 0x0F), 0xDF);
}

#[test]
fn dpad_moves_second_sprite() {
    let mut w = Web::new();
    w.load_demo();
    w.set_buttons(0x01);
    for _ in 0..10 {
        w.frames(1);
    }
    assert_eq!(w.peek(0xFE05), Some(0x58 + 10));
    assert_eq!(w.peek(0xFE04), Some(0x74));
    w.set_buttons(0x08);
    for _ in 0..4 {
        w.frames(1);
    }
    assert_eq!(w.peek(0xFE04), Some(0x74 + 4));
    w.set_buttons(0x06);
    for _ in 0..3 {
        w.frames(1);
    }
    assert_eq!(w.peek(0xFE05), Some(0x58 + 10 - 3));
    assert_eq!(w.peek(0xFE04), Some(0x74 + 4 - 3));
    w.set_buttons(0xF0);
    w.frames(1);
    assert_eq!(w.peek(0xFE05), Some(0x58 + 10 - 3));
}

#[test]
fn fast_forward_runs_many_frames() {
    let mut w = Web::new();
    w.load_demo();
    w.frames(4);
    assert_eq!(w.peek(0xFF80), Some(4));
    w.frames(1000);
    assert_eq!(w.peek(0xFF80), Some(4 + MAX_SPEED as u8));
    w.frames(MAX_SPEED);
    assert_eq!(w.peek(0xFF80), Some(4 + 2 * MAX_SPEED as u8));
    w.frames(0);
    assert_eq!(w.peek(0xFF80), Some(4 + 2 * MAX_SPEED as u8 + 1));
}

#[test]
fn rewind_goes_back_in_steps_of_six_frames() {
    let mut w = demo_after(30);
    assert_eq!(w.rewind_len(), 5);
    assert_eq!(w.rewind(2), Status::Ok);
    assert_eq!(w.peek(0xFF80), Some(24));
    assert_eq!(w.rewind_len(), 3);
    assert_eq!(w.regs()[13], 24);
    w.frames(1);
    assert_eq!(w.peek(0xFF80), Some(25));
    assert_eq!(w.rewind(99), Status::NoRewind);
    assert_eq!(w.rewind(0), Status::NoRewind);
    assert_eq!(w.peek(0xFF80), Some(25));
}

#[test]
fn rewind_slots_are_capped() {
    let mut w = Web::new();
    w.load_demo();
    for _ in 0..(6 * 70) {
        w.frames(1);
    }
    assert_eq!(w.rewind_len(), 60);
}

#[test]
fn statuses_for_bad_input() {
    let mut w = Web::new();
    assert_eq!(w.frames(1), Status::NoMachine);
    assert_eq!(w.rewind(1), Status::NoMachine);
    assert_eq!(w.peek(0), None);
    assert_eq!(w.frame_count(), 0);
    assert_eq!(w.load(0), Status::TooShort);
    assert_eq!(w.load(ROM_CAP + 1), Status::TooLarge);
    let good = build(SOURCE).unwrap();
    w.rom_mut()[..ROM_LEN].copy_from_slice(&good);
    w.rom_mut()[0x14D] ^= 1;
    assert_eq!(w.load(ROM_LEN), Status::BadChecksum);
    w.rom_mut()[0x14D] ^= 1;
    assert_eq!(w.load(ROM_LEN - 1), Status::RomLength);
    let fix = |w: &mut Web| {
        let sum = w.rom()[0x134..=0x14C]
            .iter()
            .fold(0u8, |a, b| a.wrapping_sub(*b).wrapping_sub(1));
        w.rom_mut()[0x14D] = sum;
    };
    w.rom_mut()[0x148] = 0x77;
    fix(&mut w);
    assert_eq!(w.load(ROM_LEN), Status::BadRomSize);
    w.rom_mut()[0x148] = 0;
    w.rom_mut()[0x149] = 0x77;
    fix(&mut w);
    assert_eq!(w.load(ROM_LEN), Status::BadRamSize);
    w.rom_mut()[0x149] = 0;
    w.rom_mut()[0x148] = 1;
    fix(&mut w);
    assert_eq!(w.load(ROM_LEN), Status::RomLength);
    w.rom_mut()[0x148] = 0;
    w.rom_mut()[0x147] = 0xFC;
    fix(&mut w);
    assert_eq!(w.load(ROM_LEN), Status::Unsupported);
    assert_eq!(w.frame_count(), 0);
    w.rom_mut()[0x147] = 0;
    fix(&mut w);
    assert_eq!(w.load(ROM_LEN), Status::Ok);
    assert_eq!(w.regs().len(), REGS_LEN);
}

#[test]
fn failed_load_keeps_the_running_machine() {
    let mut w = demo_after(5);
    assert_eq!(w.load(10), Status::TooShort);
    w.frames(1);
    assert_eq!(w.peek(0xFF80), Some(6));
}

#[test]
fn extern_layer_exposes_fixed_buffers() {
    use pocketcore_web::*;
    assert!(!pc_rom_ptr().is_null());
    assert_eq!(pc_rom_cap() as usize, ROM_CAP);
    assert_eq!(pc_frames(1), Status::NoMachine as i32);
    assert_eq!(pc_rewind(1), Status::NoMachine as i32);
    assert_eq!(pc_load(5), Status::TooShort as i32);
    let demo = build(SOURCE).unwrap();
    let input = unsafe { std::slice::from_raw_parts_mut(pc_rom_ptr() as *mut u8, ROM_LEN) };
    input.copy_from_slice(&demo);
    assert_eq!(pc_load(ROM_LEN as u32), 0);
    pc_buttons(0);
    assert_eq!(pc_frames(2), 0);
    assert_eq!(pc_rewind(1), Status::NoRewind as i32);
    let fb = unsafe { std::slice::from_raw_parts(pc_fb_ptr(), FB_LEN) };
    assert!(fb.chunks(4).all(|p| p[3] == 255));
    assert!(!pc_tiles_ptr().is_null());
    let regs = unsafe { std::slice::from_raw_parts(pc_regs_ptr(), REGS_LEN) };
    assert_eq!(regs[9] & 0xFFFF, regs[9]);
    assert_eq!(regs[13], 2);
    let tiles = unsafe { std::slice::from_raw_parts(pc_tiles_ptr(), TILES_LEN) };
    assert_eq!(tiles[8 * 4], 168);
    assert_eq!(fb[0..4], LIGHT);
}

#[test]
fn extern_buttons_reach_the_joypad_read() {
    use pocketcore_web::*;
    assert_eq!(pc_load_demo(), 0);
    let regs = unsafe { std::slice::from_raw_parts(pc_regs_ptr(), REGS_LEN) };
    pc_buttons(0);
    pc_frames(3);
    assert_eq!(regs[2], 0xEF);
    pc_buttons(0x01);
    pc_frames(3);
    assert_eq!(regs[2], 0xEE);
    pc_buttons(0x08);
    pc_frames(3);
    assert_eq!(regs[2], 0xE7);
    pc_buttons(0xF0);
    pc_frames(3);
    assert_eq!(regs[2], 0xEF);
}

#[test]
fn broken_source_gives_bad_demo() {
    let mut w = Web::new();
    assert_eq!(w.load_source("zz"), Status::BadDemo);
    assert_eq!(w.load_source("@7FFF\n00 01"), Status::BadDemo);
    assert_eq!(w.frames(1), Status::NoMachine);
    assert_eq!(w.load_source("; empty"), Status::Ok);
}

#[test]
fn sprite_bytes_and_scroll_after_forty_frames() {
    let w = demo_after(N);
    let oam: Vec<u8> = (0xFE00..0xFE08).map(|a| w.peek(a).unwrap()).collect();
    assert_eq!(oam, vec![0x38, 8 + 40, 4, 0, 0x74, 0x58, 4, 0x10]);
    assert_eq!(w.peek(0xFF42), Some(0));
    assert_eq!(w.peek(0xFF43), Some(40));
}

#[test]
fn sprite_pixels_after_forty_frames() {
    let w = demo_after(N);
    let px = |x: usize, y: usize| w.fb()[(y * 160 + x) * 4..(y * 160 + x) * 4 + 4].to_vec();
    assert_eq!(px(43, 43), DARK);
    assert_eq!(px(39, 43), DARK);
    assert_eq!(px(46, 43), DARK);
    assert_eq!(px(47, 43), [168, 192, 144, 255]);
    assert_eq!(px(40, 41), DARK);
    assert_eq!(px(45, 41), DARK);
    assert_eq!(px(83, 103), LIGHT);
    assert_eq!(px(80, 103), LIGHT);
    assert_eq!(px(87, 103), LIGHT);
    assert_eq!(px(88, 103), DARK);
    assert_eq!(px(83, 99), DARK);
}

#[test]
fn palette_rotates_every_thirty_two_frames() {
    let mut w = Web::new();
    w.load_demo();
    let expect = [
        (31, 0xE4),
        (32, 0x93),
        (63, 0x93),
        (64, 0x4E),
        (96, 0x39),
        (128, 0xE4),
    ];
    let mut done = 0;
    for (at, bgp) in expect {
        while done < at {
            w.frames(1);
            done += 1;
        }
        assert_eq!(w.peek(0xFF47), Some(bgp), "frame {at}");
        assert_eq!(w.peek(0xFF48), Some(0xE4));
    }
}

#[test]
fn counters_wrap_past_255() {
    let mut w = Web::new();
    w.load_demo();
    for _ in 0..15 {
        w.frames(MAX_SPEED);
    }
    w.frames(10);
    assert_eq!(w.peek(0xFF80), Some(250));
    assert_eq!(w.peek(0xFF43), Some(250));
    assert_eq!(w.peek(0xFE01), Some(2));
    assert_eq!(w.peek(0xFF47), Some(0x39));
    w.frames(10);
    assert_eq!(w.peek(0xFF80), Some(4));
    assert_eq!(w.peek(0xFF43), Some(4));
    assert_eq!(w.peek(0xFE01), Some(12));
    assert_eq!(w.peek(0xFF47), Some(0xE4));
    assert_eq!(w.frame_count(), 260);
}
