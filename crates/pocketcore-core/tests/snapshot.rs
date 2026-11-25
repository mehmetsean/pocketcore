use pocketcore_core::*;
use proptest::prelude::*;

const BASE: u64 = 1_700_000_000;
const DMG_LEN: usize = 121_713;
const LY_AT: usize = 15 + 25 + 65_536 + 7 + 4;
const WIN_LINE_AT: usize = LY_AT + 7;

fn rom(kind: u8, cgb: bool, ram_code: u8, code: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 0x8000];
    r[0x100..0x103].copy_from_slice(&[0xC3, 0x50, 0x01]);
    r[0x150..0x150 + code.len()].copy_from_slice(code);
    r[0x143] = if cgb { 0x80 } else { 0 };
    r[0x147] = kind;
    r[0x149] = ram_code;
    let sum = r[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
    r[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
    r
}

fn machine(rom: &[u8]) -> (Cpu, SysBus) {
    let mut bus = SysBus::with_cartridge(Cartridge::parse(rom).unwrap());
    bus.write(0xFF40, 0x91);
    let mut cpu = Cpu::new();
    cpu.regs.pc = 0x100;
    cpu.regs.sp = 0xFFFE;
    (cpu, bus)
}

fn view(m: &(Cpu, SysBus)) -> (u64, u64, u16, u8, u16, Vec<u8>) {
    let (cpu, bus) = m;
    let fb = bus
        .ppu
        .framebuffer()
        .iter()
        .chain(bus.ppu.framebuffer_rgb());
    let h = fb.fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x1b3)
    });
    let r = &cpu.regs;
    (h, cpu.m_cycles, r.pc, r.a, r.sp, snapshot(cpu, bus))
}

#[test]
fn header_bytes_and_length_are_hand_derived() {
    let s = snapshot(&Cpu::new(), &SysBus::new());
    assert_eq!(&s[..4], b"PCSN");
    assert_eq!(&s[4..6], &[1, 0]);
    assert_eq!(&s[6..15], &[0; 9]);
    assert_eq!(s.len(), DMG_LEN);
    assert_eq!(HEADER_LEN, 15);
}

#[test]
fn cpu_and_tail_bytes_are_hand_derived() {
    let mut cpu = Cpu::new();
    cpu.regs.a = 0x11;
    cpu.regs.f = 0xB0;
    (cpu.regs.b, cpu.regs.c, cpu.regs.d) = (0x22, 0x23, 0x24);
    (cpu.regs.e, cpu.regs.h, cpu.regs.l) = (0x25, 0x26, 0x27);
    cpu.regs.sp = 0x1234;
    cpu.regs.pc = 0x5678;
    cpu.ime = true;
    cpu.m_cycles = 0x0102_0304_0506_0708;
    let mut bus = SysBus::new();
    bus.iflag = 0x05;
    bus.ie = 0x1F;
    let s = snapshot(&cpu, &bus);
    let want = [
        0x11, 0xB0, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x34, 0x12, 0x78, 0x56, 1, 0, 0, 0, 0, 8,
        7, 6, 5, 4, 3, 2, 1,
    ];
    assert_eq!(&s[15..40], &want);
    let tail = &s[s.len() - 10..];
    assert_eq!(tail, &[0x05, 0x1F, 0xFF, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn cart_section_adds_the_hand_derived_bytes() {
    let (cpu, bus) = machine(&rom(0x10, false, 3, &[]));
    let s = snapshot(&cpu, &bus);
    let cart = 4 + 0x8000 + 1 + 3 + 1 + 2 + 1 + (8 * 3 + 5 + 5);
    assert_eq!(s.len(), DMG_LEN + cart);
    assert_eq!(&s[7..11], &[0, 0x80, 0, 0]);
}

#[test]
fn rejects_each_kind_of_bad_input() {
    let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
    let good = snapshot(&cpu, &bus);
    let mut bad = good.clone();
    bad[0] = b'X';
    assert_eq!(
        restore(&mut cpu, &mut bus, &bad),
        Err(SnapshotError::BadMagic)
    );
    bad = good.clone();
    bad[4] = 2;
    assert_eq!(
        restore(&mut cpu, &mut bus, &bad),
        Err(SnapshotError::BadVersion(2))
    );
    bad = good.clone();
    bad.push(0);
    let e = restore(&mut cpu, &mut bus, &bad).unwrap_err();
    assert_eq!(e, SnapshotError::Invalid("trailing bytes"));
    bad = good.clone();
    bad[LY_AT] = 154;
    let e = restore(&mut cpu, &mut bus, &bad).unwrap_err();
    assert_eq!(e, SnapshotError::Invalid("ppu line"));
    bad = good.clone();
    bad[27] = 2;
    let e = restore(&mut cpu, &mut bus, &bad).unwrap_err();
    assert_eq!(e, SnapshotError::Invalid("flag byte"));
    assert_eq!(restore(&mut cpu, &mut bus, &good), Ok(()));
}

#[test]
fn out_of_range_fields_are_rejected_by_name() {
    let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
    let good = snapshot(&cpu, &bus);
    let cases = [
        (30, 3, "ei delay"),
        (39, 0x40, "cycle count"),
        (65_580, 8, "timer control"),
        (65_596, 2, "ppu dot"),
        (88_649, 5, "rgb length"),
        (88_679, 4, "duty"),
        (88_796, 2, "vram bank"),
        (88_797, 8, "wram bank"),
        (121_699, 0x20, "hdma destination"),
        (121_706, 2, "dma delay"),
        (121_707, 1, "dma source"),
        (121_710, 1, "dma position"),
    ];
    for (at, v, name) in cases {
        let mut bad = good.clone();
        bad[at] = v;
        let e = restore(&mut cpu, &mut bus, &bad).unwrap_err();
        assert_eq!(e, SnapshotError::Invalid(name), "offset {at}");
    }
}

struct Layout {
    apu: usize,
    tail: usize,
    cart: usize,
    rtc: Option<usize>,
}

struct Case {
    at: usize,
    width: usize,
    max: u64,
    name: &'static str,
    fits: bool,
}

fn case(at: usize, width: usize, max: u64, name: &'static str) -> Case {
    Case {
        at,
        width,
        max,
        name,
        fits: true,
    }
}

fn put(s: &mut [u8], at: usize, width: usize, v: u64) {
    s[at..at + width].copy_from_slice(&v.to_le_bytes()[..width]);
}

fn base(kind: u8, cgb: bool) -> (Vec<u8>, (Cpu, SysBus), Vec<u8>, Layout) {
    let code = [
        0x3E, 0x0A, 0xEA, 0x00, 0x00, 0xFA, 0x00, 0x40, 0xFA, 0x00, 0xA0, 0xEA, 0x00, 0xA0, 0x18,
        0xF5,
    ];
    let (r, mut m) = build(kind, cgb, &code, &[]);
    run_frames(&mut m.0, &mut m.1, 1);
    m.1.apu.drain_samples();
    let s = snapshot(&m.0, &m.1);
    let rgb = u32::from_le_bytes(s[88_649..88_653].try_into().unwrap()) as usize;
    let apu = 88_653 + rgb;
    assert_eq!(&s[apu + 136..apu + 140], &[0; 4], "sample buffer is empty");
    let rtc_len = if kind == 0x10 { 34 } else { 0 };
    let cart = s.len() - (4 + 0x8000 + 8 + rtc_len);
    let rtc = (kind == 0x10).then_some(cart + 4 + 0x8000 + 8);
    let layout = Layout {
        apu,
        tail: cart,
        cart,
        rtc,
    };
    (r, m, s, layout)
}

fn bounded(l: &Layout) -> Vec<Case> {
    let (a, t) = (l.apu, l.tail);
    let mut v = vec![
        case(30, 1, 2, "ei delay"),
        case(32, 8, (1 << 62) - 1, "cycle count"),
        case(65_580, 1, 7, "timer control"),
        case(LY_AT, 1, 153, "ppu line"),
        case(WIN_LINE_AT, 1, 144, "window line"),
        case(65_595, 4, 455, "ppu dot"),
        case(65_600, 8, (1 << 62) - 1, "frame count"),
        case(a + 118, 1, 7, "sequencer step"),
        case(a + 120, 4, MAX_RATE as u64, "sample rate"),
        case(a + 124, 4, CPU_HZ as u64 - 1, "sample accumulator"),
        case(a + 128, 8, (1 << 62) - 1, "dropped count"),
        case(a + 143, 1, 1, "vram bank"),
        case(a + 144, 1, 7, "wram bank"),
        case(t - 15, 2, 0x1FF0, "hdma destination"),
        case(t - 13, 1, 0x7F, "hdma length"),
        case(t - 7, 1, 1, "dma delay"),
        case(t - 6, 2, 0xDF00, "dma source"),
        case(t - 4, 2, 160, "dma position"),
        case(a + 73, 1, 3, "wave code"),
        case(a + 74, 1, 31, "wave position"),
        case(a + 75, 2, 2047, "frequency"),
        case(a + 102, 1, 15, "noise shift"),
        case(a + 103, 1, 7, "noise divisor"),
    ];
    for ch in [0, 24] {
        v.push(case(a + 26 + ch, 1, 3, "duty"));
        v.push(case(a + 27 + ch, 1, 7, "sweep period"));
        v.push(case(a + 28 + ch, 1, 7, "sweep shift"));
        v.push(case(a + 29 + ch, 1, 7, "duty position"));
        v.push(case(a + 31 + ch, 2, 2047, "frequency"));
        v.push(case(a + 33 + ch, 2, 2047, "sweep shadow"));
        v.push(case(a + 42 + ch, 1, 15, "envelope initial"));
        v.push(case(a + 43 + ch, 1, 7, "envelope period"));
        v.push(case(a + 44 + ch, 1, 15, "envelope volume"));
    }
    v.push(case(a + 113, 1, 15, "envelope initial"));
    v.push(case(a + 114, 1, 7, "envelope period"));
    v.push(case(a + 115, 1, 15, "envelope volume"));
    v.push(Case {
        fits: false,
        ..case(a + 136, 4, 2 * MAX_FRAMES as u64, "sample count")
    });
    v.push(Case {
        fits: false,
        ..case(88_649, 4, 69_120, "rgb length")
    });
    if let Some(c) = l.rtc {
        v.push(case(c, 8, 512 * 86_400 - 1, "clock time"));
        v.push(case(c + 8, 8, 253_402_300_799, "clock time"));
        v.push(case(c + 16, 8, 253_402_300_799, "clock time"));
    }
    v
}

fn run_one_frame(r: &[u8], s: &[u8]) {
    let mut m = machine(r);
    assert_eq!(restore(&mut m.0, &mut m.1, s), Ok(()));
    run_frames(&mut m.0, &mut m.1, 1);
}

#[test]
fn every_bounded_field_accepts_its_maximum_and_rejects_one_more() {
    let mut checked = 0;
    for (kind, cgb) in [(0x03, false), (0x10, true), (0x10, false), (0x1B, true)] {
        let (r, mut m, s, l) = base(kind, cgb);
        assert_eq!(restore(&mut m.0, &mut m.1, &s), Ok(()));
        for c in bounded(&l) {
            let mut bad = s.clone();
            put(&mut bad, c.at, c.width, c.max + 1);
            let mut m = machine(&r);
            let e = restore(&mut m.0, &mut m.1, &bad).unwrap_err();
            assert_eq!(e, SnapshotError::Invalid(c.name), "{} at {}", c.name, c.at);
            if c.fits {
                let mut ok = s.clone();
                put(&mut ok, c.at, c.width, c.max);
                run_one_frame(&r, &ok);
            }
            checked += 1;
        }
    }
    assert!(checked > 100);
}

#[test]
fn unchecked_fields_at_their_largest_value_run_a_frame() {
    for (kind, cgb) in [(0x03, false), (0x10, true), (0x1B, true), (0x1B, false)] {
        let (r, _, s, l) = base(kind, cgb);
        let mut spots = vec![
            (65_583, 4, 0xFFFF_FFFF),
            (65_588, 1, 0xFF),
            (65_589, 5, 0xFF_FFFF_FFFF),
            (l.apu + 1, 8, u64::MAX),
            (l.apu + 9, 8, u64::MAX),
            (l.apu + 17, 5, 0xFF_FFFF_FFFF),
            (l.tail - 17, 2, 0xFFFF),
            (l.tail - 10, 3, 0xFF_FFFF),
            (l.cart + 4 + 0x8000, 1, 1),
            (l.cart + 4 + 0x8000 + 1, 3, 0xFF_FFFF),
            (l.cart + 4 + 0x8000 + 4, 1, 1),
            (l.cart + 4 + 0x8000 + 5, 2, 0xFFFF),
        ];
        spots.push((l.apu + 23, 1, 0));
        for (at, width, v) in spots {
            let mut big = s.clone();
            put(&mut big, at, width, v);
            run_one_frame(&r, &big);
        }
    }
}

#[test]
fn the_window_line_is_limited_to_the_screen_height() {
    for cgb in [false, true] {
        let (r, _, s, _) = base(0x00, cgb);
        assert_ne!(s[65_583] & 0x20, 0, "window enabled");
        let with = |ly: u8, win: u8| {
            let mut v = s.clone();
            v[LY_AT] = ly;
            v[WIN_LINE_AT] = win;
            v
        };
        for (ly, win) in [(5, 145), (5, 255), (143, 255), (153, 145), (0, 200)] {
            let mut m = machine(&r);
            let e = restore(&mut m.0, &mut m.1, &with(ly, win));
            assert_eq!(e, Err(SnapshotError::Invalid("window line")), "{ly} {win}");
        }
        for (ly, win) in [(5, 144), (143, 144), (153, 144), (0, 144), (0, 0)] {
            run_one_frame(&r, &with(ly, win));
        }
    }
}

#[test]
fn a_skipped_line_reset_cannot_overflow_the_window_line() {
    for cgb in [false, true] {
        let (r, _, s, _) = base(0x00, cgb);
        let mut edge = s.clone();
        edge[LY_AT] = 0;
        edge[WIN_LINE_AT] = 144;
        put(&mut edge, 65_595, 4, 455);
        let mut m = machine(&r);
        assert_eq!(restore(&mut m.0, &mut m.1, &edge), Ok(()));
        run_frames(&mut m.0, &mut m.1, 3);
    }
}

#[test]
fn the_second_dma_position_rule_and_the_cartridge_fields_are_rejected() {
    let (r, _, s, l) = base(0x10, false);
    let mut bad = s.clone();
    put(&mut bad, l.tail - 4, 2, 160);
    bad[l.tail - 2] = 1;
    let e = restore(&mut machine(&r).0, &mut machine(&r).1, &bad);
    assert_eq!(e, Err(SnapshotError::Invalid("dma position")));
    let mut bad = s.clone();
    put(&mut bad, l.cart, 4, 0x8001);
    let mut m = machine(&r);
    let e = restore(&mut m.0, &mut m.1, &bad);
    assert_eq!(e, Err(SnapshotError::Invalid("cartridge ram length")));
    let mut bad = s.clone();
    bad[l.cart + 4 + 0x8000 + 7] = 0;
    let mut m = machine(&r);
    let e = restore(&mut m.0, &mut m.1, &bad);
    assert_eq!(e, Err(SnapshotError::Invalid("cartridge clock")));
}

fn names_in_source(dir: &std::path::Path, out: &mut std::collections::BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            names_in_source(&path, out);
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines() {
            let marks = ["Invalid(\"", "_max(", ".count(\""];
            let from = marks.iter().filter_map(|m| line.find(m)).min();
            let Some(from) = from else { continue };
            let rest = &line[from..];
            if let Some(open) = rest.find('"') {
                if let Some(len) = rest[open + 1..].find('"') {
                    out.insert(rest[open + 1..open + 1 + len].to_string());
                }
            }
        }
    }
}

#[test]
fn every_invalid_name_in_the_source_has_a_test_case() {
    let mut found = std::collections::BTreeSet::new();
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    names_in_source(&src, &mut found);
    assert!(found.contains("window line") && found.contains("duty"));
    let (_, _, _, l) = base(0x10, true);
    let mut tested: std::collections::BTreeSet<String> =
        bounded(&l).iter().map(|c| c.name.to_string()).collect();
    for extra in [
        "flag byte",
        "trailing bytes",
        "cartridge ram length",
        "cartridge clock",
    ] {
        tested.insert(extra.to_string());
    }
    let missing: Vec<_> = found.difference(&tested).collect();
    assert!(missing.is_empty(), "no case for {missing:?}");
}

#[test]
fn truncated_input_fails_at_every_length() {
    let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
    let good = snapshot(&cpu, &bus);
    for n in 0..good.len() {
        let e = restore(&mut cpu, &mut bus, &good[..n]);
        assert_eq!(e, Err(SnapshotError::Truncated), "length {n}");
    }
}

fn big_rom() -> Vec<u8> {
    let mut big = rom(0x00, false, 0, &[]);
    big.extend_from_slice(&[0; 0x8000]);
    big[0x148] = 1;
    let sum = big[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
    big[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
    big
}

fn dirty(m: &mut (Cpu, SysBus)) {
    m.0.regs.a = 0x55;
    m.0.m_cycles = 777;
    m.1.iflag = 0x0F;
    m.1.mem[0xC000] = 0x99;
    m.1.write(0xFF47, 0x1B);
}

#[test]
fn wrong_rom_is_rejected_before_any_change() {
    let (cpu, bus) = machine(&rom(0x00, false, 0, &[0x3E, 7]));
    let s = snapshot(&cpu, &bus);
    let mut m = machine(&big_rom());
    dirty(&mut m);
    let before = snapshot(&m.0, &m.1);
    assert_ne!(before, s);
    assert_eq!(
        restore(&mut m.0, &mut m.1, &s),
        Err(SnapshotError::WrongRom)
    );
    assert_eq!(snapshot(&m.0, &m.1), before);
    let mut none = (Cpu::new(), SysBus::new());
    dirty(&mut none);
    let none_before = snapshot(&none.0, &none.1);
    assert_eq!(
        restore(&mut none.0, &mut none.1, &s),
        Err(SnapshotError::WrongRom)
    );
    assert_eq!(snapshot(&none.0, &none.1), none_before);
    assert_eq!(
        restore(&mut m.0, &mut m.1, &none_before),
        Err(SnapshotError::WrongRom)
    );
    assert_eq!(snapshot(&m.0, &m.1), before);
}

#[test]
fn roms_with_the_same_length_and_header_bytes_are_not_told_apart() {
    let (cpu, bus) = machine(&rom(0x00, false, 0, &[0x3E, 7]));
    let s = snapshot(&cpu, &bus);
    let mut other = machine(&rom(0x00, false, 0, &[0x3E, 8]));
    other.0.regs.a = 0x55;
    assert_eq!(restore(&mut other.0, &mut other.1, &s), Ok(()));
    assert_eq!(other.0.regs.a, cpu.regs.a);
}

#[test]
fn components_round_trip_through_bus_reads() {
    let code = [0x18, 0xFE];
    for cgb in [false, true] {
        let mut a = machine(&rom(0x03, cgb, 3, &code));
        let bus = &mut a.1;
        bus.write(0xFF06, 0xAB);
        bus.write(0xFF07, 0x05);
        bus.write(0xFF26, 0x80);
        bus.write(0xFF30, 0x5A);
        bus.write(0x0000, 0x0A);
        bus.write(0x4000, 0x02);
        bus.write(0x2000, 0x07);
        bus.write(0xA000, 0x66);
        bus.write(0xC123, 0x77);
        if cgb {
            bus.write(0xFF4F, 1);
            bus.write(0x8010, 0x99);
            bus.write(0xFF70, 3);
            bus.write(0xD005, 0x44);
            bus.write(0xFF68, 0x82);
            bus.write(0xFF69, 0x1F);
            bus.write(0xFF51, 0xC1);
            bus.write(0xFF55, 0x80);
        }
        a.1.write(0xFF46, 0xC0);
        run_frames(&mut a.0, &mut a.1, 2);
        let s = snapshot(&a.0, &a.1);
        let mut b = machine(&rom(0x03, cgb, 3, &code));
        assert_eq!(restore(&mut b.0, &mut b.1, &s), Ok(()));
        assert_eq!(view(&a), view(&b));
        let reads = [
            0xFF06u16, 0xFF07, 0xFF30, 0xFF44, 0xA000, 0xC123, 0xFE00, 0xFF26,
        ];
        for addr in reads {
            assert_eq!(a.1.read(addr), b.1.read(addr), "{addr:#06x}");
        }
        assert_eq!(b.1.read(0xFF06), 0xAB);
        assert_eq!(b.1.read(0xFF30), 0x5A);
        assert_eq!(b.1.read(0xA000), 0x66);
        assert_eq!(b.1.read(0x4000 + 0x100), a.1.read(0x4000 + 0x100));
        assert_eq!(b.1.cgb.enabled, cgb);
        if cgb {
            assert_eq!(b.1.read(0x8010), 0x99);
            assert_eq!(b.1.read(0xD005), 0x44);
            assert_eq!(b.1.cgb.bg.color(0, 1), 0x001F);
            assert_eq!(b.1.read(0xFF55), a.1.read(0xFF55));
        }
    }
}

#[test]
fn cgb_flags_survive_a_round_trip() {
    for cart_is_cgb in [false, true] {
        let r = rom(0x00, cart_is_cgb, 0, &[]);
        let mut a = machine(&r);
        a.1.cgb.enabled = !cart_is_cgb;
        a.1.cgb.armed = true;
        a.1.cgb.double = true;
        let s = snapshot(&a.0, &a.1);
        let mut b = machine(&r);
        assert_eq!(b.1.cgb.enabled, cart_is_cgb);
        assert!(!b.1.cgb.armed && !b.1.cgb.double);
        assert_eq!(restore(&mut b.0, &mut b.1, &s), Ok(()));
        assert_eq!(b.1.cgb.enabled, !cart_is_cgb);
        assert!(b.1.cgb.armed && b.1.cgb.double);
    }
}

#[test]
fn oam_dma_in_flight_survives() {
    let r = rom(0x00, false, 0, &[]);
    let mut a = machine(&r);
    for i in 0..160 {
        a.1.mem[0xC000 + i] = i as u8 ^ 0x5A;
    }
    a.1.write(0xFF46, 0xC0);
    for _ in 0..30 {
        a.0.step(&mut a.1);
    }
    assert!(a.1.dma_active());
    let s = snapshot(&a.0, &a.1);
    let mut b = machine(&r);
    assert_eq!(restore(&mut b.0, &mut b.1, &s), Ok(()));
    assert!(b.1.dma_active());
    for _ in 0..200 {
        a.0.step(&mut a.1);
        b.0.step(&mut b.1);
    }
    assert!(!b.1.dma_active());
    assert_eq!(b.1.mem[0xFE00 + 159], 159 ^ 0x5A);
    assert_eq!(a.1.mem[0xFE00..0xFEA0], b.1.mem[0xFE00..0xFEA0]);
}

#[test]
fn mbc3_clock_survives() {
    let r = rom(0x10, false, 3, &[]);
    let mut a = machine(&r);
    a.1.cart.as_mut().unwrap().set_time(BASE);
    a.1.write(0x0000, 0x0A);
    a.1.write(0x4000, 0x08);
    a.1.write(0xA000, 42);
    a.1.write(0x6000, 0);
    a.1.write(0x6000, 1);
    assert_eq!(a.1.read(0xA000), 42);
    let s = snapshot(&a.0, &a.1);
    let mut b = machine(&r);
    assert_eq!(restore(&mut b.0, &mut b.1, &s), Ok(()));
    assert_eq!(b.1.read(0xA000), 42);
    b.1.cart.as_mut().unwrap().set_time(BASE + 10);
    b.1.write(0x6000, 0);
    b.1.write(0x6000, 1);
    assert_eq!(b.1.read(0xA000), 52);
    let mut fresh = machine(&r);
    fresh.1.write(0x0000, 0x0A);
    fresh.1.write(0x4000, 0x08);
    assert_eq!(fresh.1.read(0xA000), 0);
}

#[test]
fn an_undrained_sample_buffer_adds_at_most_262144_bytes() {
    let mut m = machine(&rom(0x00, false, 0, &[0x18, 0xFE]));
    m.1.write(0xFF26, 0x80);
    m.1.apu.set_sample_rate(44_100).unwrap();
    let empty = snapshot(&m.0, &m.1).len();
    let mut sizes = vec![];
    for _ in 0..3 {
        run_frames(&mut m.0, &mut m.1, 60);
        sizes.push(snapshot(&m.0, &m.1).len());
    }
    assert!(sizes[0] > empty && sizes[0] < empty + 262_144);
    assert_eq!(sizes[1], empty + 262_144);
    assert_eq!(sizes[2], empty + 262_144);
    let want = m.1.apu.dropped_frames();
    assert!(want > 0);
    let mut b = machine(&rom(0x00, false, 0, &[0x18, 0xFE]));
    let s = snapshot(&m.0, &m.1);
    assert_eq!(restore(&mut b.0, &mut b.1, &s), Ok(()));
    assert_eq!(b.1.apu.dropped_frames(), want);
    assert_eq!(b.1.apu.drain_samples().len(), 2 * MAX_FRAMES);
}

#[test]
fn fast_forward_runs_the_clamped_frame_count() {
    let mut m = machine(&rom(0x00, false, 0, &[0x18, 0xFE]));
    let (frames, start) = (fast_forward(&mut m.0, &mut m.1, 3), m.0.m_cycles);
    assert_eq!((frames, start >= 3 * FRAME_CYCLES), (3, true));
    assert_eq!(fast_forward(&mut m.0, &mut m.1, 0), 1);
    assert_eq!(fast_forward(&mut m.0, &mut m.1, 1000), MAX_SPEED);
    assert!(m.0.m_cycles >= (4 + MAX_SPEED as u64) * FRAME_CYCLES);
    assert!(m.0.m_cycles < (5 + MAX_SPEED as u64) * FRAME_CYCLES);
}

#[test]
fn run_frames_and_fast_forward_count_ppu_frames_at_double_speed() {
    for double in [false, true] {
        let mut m = machine(&rom(0x00, true, 0, &[0x18, 0xFE]));
        m.1.cgb.double = double;
        let start = m.1.ppu.frames();
        run_frames(&mut m.0, &mut m.1, 10);
        assert_eq!(m.1.ppu.frames() - start, 10, "double {double}");
        let mid = m.1.ppu.frames();
        assert_eq!(fast_forward(&mut m.0, &mut m.1, 4), 4);
        assert_eq!(m.1.ppu.frames() - mid, 4, "double {double}");
    }
}

#[test]
fn halted_and_locked_cpu_state_survive_restore() {
    for (halted, locked) in [(true, false), (false, true), (true, true)] {
        let r = rom(0x00, false, 0, &[]);
        let mut a = machine(&r);
        a.0.halted = halted;
        a.0.locked = locked;
        let s = snapshot(&a.0, &a.1);
        let mut b = machine(&r);
        assert!(!b.0.halted && !b.0.locked);
        assert_eq!(restore(&mut b.0, &mut b.1, &s), Ok(()));
        assert_eq!((b.0.halted, b.0.locked), (halted, locked));
        let pc = b.0.regs.pc;
        b.0.step(&mut b.1);
        assert_eq!(b.0.regs.pc, pc);
    }
}

fn program() -> impl Strategy<Value = (u8, bool, Vec<u8>, Vec<u8>)> {
    (
        prop::sample::select(vec![0x00u8, 0x03, 0x10, 0x1B]),
        any::<bool>(),
        prop::collection::vec(any::<u8>(), 0..48),
        prop::collection::vec(any::<u8>(), 0..32),
    )
}

fn dirty_code(cgb: bool) -> Vec<u8> {
    let mut c = vec![0x3E, 0x80, 0xE0, 0x26, 0x3E, 0xFF, 0xE0, 0x25];
    let lcd = [
        (0x41, 0x48),
        (0x42, 0x13),
        (0x43, 0x07),
        (0x45, 0x30),
        (0x47, 0x1B),
        (0x48, 0xE1),
        (0x49, 0x4E),
        (0x68, 0x80),
        (0x69, 0x1F),
        (0x69, 0x7C),
        (0xFF, 0x08),
    ];
    for (reg, v) in lcd {
        c.extend_from_slice(&[0x3E, v, 0xE0, reg]);
    }
    c.push(0xFB);
    let sound = [
        (0x10, 0x79),
        (0x11, 0x90),
        (0x12, 0xF3),
        (0x13, 0x20),
        (0x14, 0xC7),
        (0x16, 0x45),
        (0x17, 0x2D),
        (0x18, 0x30),
        (0x19, 0xC6),
        (0x1A, 0x80),
        (0x1B, 0x40),
        (0x1C, 0x40),
        (0x1D, 0x50),
        (0x1E, 0xC5),
        (0x20, 0x2A),
        (0x21, 0xB2),
        (0x22, 0x3D),
        (0x23, 0xC0),
    ];
    for (reg, v) in sound {
        c.extend_from_slice(&[0x3E, v, 0xE0, reg]);
    }
    let mapper = [
        (0x0000u16, 0x0Au8),
        (0x2000, 0x05),
        (0x3000, 0x01),
        (0x4000, 0x0A),
        (0x6000, 0x00),
        (0x6000, 0x01),
    ];
    for (addr, v) in mapper {
        c.extend_from_slice(&[0x3E, v, 0xEA, addr as u8, (addr >> 8) as u8]);
    }
    c.extend_from_slice(&[
        0x3E, 0xF8, 0xE0, 0x06, 0x3E, 0x05, 0xE0, 0x07, 0x3E, 0xFC, 0xE0, 0x05,
    ]);
    c.extend_from_slice(&[
        0x3E, 0x10, 0xE0, 0x4A, 0x3E, 0x20, 0xE0, 0x4B, 0x3E, 0xF3, 0xE0, 0x40,
    ]);
    if cgb {
        c.extend_from_slice(&[0x3E, 0x01, 0xE0, 0x4D, 0x10, 0x00]);
    }
    c.extend_from_slice(&[0xF0, 0x44, 0xFE, 0x40, 0x20, 0xFA]);
    c.extend_from_slice(&[0x3E, 0xC0, 0xE0, 0x51, 0x3E, 0x00, 0xE0, 0x52]);
    c.extend_from_slice(&[0x3E, 0x80, 0xE0, 0x53, 0x3E, 0x00, 0xE0, 0x54]);
    c.extend_from_slice(&[0x3E, 0xFF, 0xE0, 0x55]);
    if cgb {
        c.extend_from_slice(&[0x3E, 0x01, 0xE0, 0x4D]);
    }
    c
}

fn build(kind: u8, cgb: bool, code: &[u8], wram: &[u8]) -> (Vec<u8>, (Cpu, SysBus)) {
    let mut prologue = dirty_code(cgb);
    prologue.extend_from_slice(code);
    let r = rom(kind, cgb, 3, &prologue);
    let mut m = machine(&r);
    m.1.mem[0xC000..0xC000 + wram.len()].copy_from_slice(wram);
    m.1.apu.set_sample_rate(44_100).unwrap();
    m.1.cart.as_mut().unwrap().set_time(BASE);
    (r, m)
}

fn steps(m: &mut (Cpu, SysBus), n: usize) {
    for _ in 0..n {
        m.0.step(&mut m.1);
    }
}

#[test]
fn the_start_program_leaves_the_machine_in_a_busy_state() {
    let (_, mut m) = build(0x10, true, &[0x18, 0xFE], &[]);
    run_frames(&mut m.0, &mut m.1, 1);
    let s = snapshot(&m.0, &m.1);
    assert!(m.1.cgb.double);
    assert_eq!(m.1.read(0xFF55) & 0x80, 0, "hdma running");
    assert_ne!(m.1.read(0xFF55), 0x7F);
    assert_eq!(m.1.read(0xFF07) & 7, 5);
    assert_eq!(m.1.read(0xFF06), 0xF8);
    assert_eq!(m.1.read(0xFF26) & 0x8F, 0x8F, "all four channels on");
    assert_ne!(s[WIN_LINE_AT], 0, "window line");
    let cart = m.1.cart.as_mut().unwrap();
    cart.set_time(BASE + 90_061);
    assert_ne!(snapshot(&m.0, &m.1), s);
}

#[test]
fn rewind_then_running_again_equals_a_straight_run() {
    for (kind, cgb) in [(0x10, true), (0x03, false)] {
        let (r, mut a) = build(kind, cgb, &[0x18, 0xFE], &[]);
        let mut ring = RewindBuffer::new(2, 8);
        let mut at_frame = vec![];
        for _ in 0..10 {
            run_frames(&mut a.0, &mut a.1, 1);
            ring.on_frame(&a.0, &a.1);
            at_frame.push(snapshot(&a.0, &a.1));
        }
        assert_eq!(ring.len(), 5);
        let want = view(&a);
        assert_eq!(ring.rewind(&mut a.0, &mut a.1, 2), Ok(true));
        assert_eq!(snapshot(&a.0, &a.1), at_frame[7]);
        assert_eq!(ring.len(), 3);
        for _ in 0..2 {
            run_frames(&mut a.0, &mut a.1, 1);
            ring.on_frame(&a.0, &a.1);
        }
        assert_eq!(view(&a), want);
        assert_eq!(ring.len(), 4);
        let mut b = machine(&r);
        assert_eq!(ring.rewind(&mut b.0, &mut b.1, 1), Ok(true));
        assert_eq!(snapshot(&b.0, &b.1), at_frame[9]);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn snapshot_restore_run_equals_running_straight(
        (kind, cgb, code, wram) in program(),
        pre in 1u64..4,
        extra in 0usize..6000,
    ) {
        let (r, mut a) = build(kind, cgb, &code, &wram);
        run_frames(&mut a.0, &mut a.1, pre);
        steps(&mut a, extra);
        a.1.cart.as_mut().unwrap().set_time(BASE + 90_061);
        let s = snapshot(&a.0, &a.1);
        run_frames(&mut a.0, &mut a.1, 2);
        let want = view(&a);
        let (_, mut b) = build(kind, cgb, &[0xFF; 3], &[1; 5]);
        b.1.cart = Some(Cartridge::parse(&r).unwrap());
        prop_assert_eq!(restore(&mut b.0, &mut b.1, &s), Ok(()));
        prop_assert_eq!(snapshot(&b.0, &b.1), s.clone());
        run_frames(&mut b.0, &mut b.1, 2);
        prop_assert_eq!(view(&b), want.clone());
        prop_assert_eq!(a.1.apu.drain_samples(), b.1.apu.drain_samples());
        prop_assert_eq!(restore(&mut a.0, &mut a.1, &s), Ok(()));
        run_frames(&mut a.0, &mut a.1, 2);
        prop_assert_eq!(view(&a), want);
    }

    #[test]
    fn restore_never_panics_on_random_bytes(bytes in prop::collection::vec(any::<u8>(), 0..300)) {
        let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
        let _ = restore(&mut cpu, &mut bus, &bytes);
        let mut framed = MAGIC.to_vec();
        framed.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        framed.extend_from_slice(&bytes);
        let _ = restore(&mut cpu, &mut bus, &framed);
    }

    #[test]
    fn damaged_snapshots_never_panic_when_run(
        (kind, cgb, code, wram) in program(),
        hits in prop::collection::vec((any::<u32>(), any::<u8>()), 1..12),
    ) {
        let (_, mut a) = build(kind, cgb, &code, &wram);
        run_frames(&mut a.0, &mut a.1, 1);
        let mut s = snapshot(&a.0, &a.1);
        let (head, len) = (HEADER_LEN + 25, s.len());
        for (at, v) in hits {
            let i = if at % 2 == 0 { at as usize % head } else { 65_551 + at as usize % (len - 65_551) };
            s[i] = v;
        }
        let (_, mut b) = build(kind, cgb, &code, &wram);
        if restore(&mut b.0, &mut b.1, &s).is_ok() {
            run_frames(&mut b.0, &mut b.1, 1);
        }
    }
}
