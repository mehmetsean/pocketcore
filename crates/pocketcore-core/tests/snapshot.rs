use pocketcore_core::*;
use proptest::prelude::*;

const BASE: u64 = 1_700_000_000;
const DMG_LEN: usize = 121_713;
const LY_AT: usize = 15 + 25 + 65_536 + 7 + 4;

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

#[test]
fn truncated_input_fails_at_every_length() {
    let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
    let good = snapshot(&cpu, &bus);
    for n in 0..good.len() {
        let e = restore(&mut cpu, &mut bus, &good[..n]);
        assert_eq!(e, Err(SnapshotError::Truncated), "length {n}");
    }
}

#[test]
fn wrong_rom_is_rejected_before_any_change() {
    let (cpu, bus) = machine(&rom(0x00, false, 0, &[0x3E, 7]));
    let s = snapshot(&cpu, &bus);
    let mut other = machine(&rom(0x00, false, 0, &[0x3E, 8]));
    other.0.regs.a = 0x55;
    assert_eq!(
        restore(&mut other.0, &mut other.1, &s),
        Ok(()),
        "same header"
    );
    let mut big = rom(0x00, false, 0, &[]);
    big.extend_from_slice(&[0; 0x8000]);
    big[0x148] = 1;
    let sum = big[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
    big[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
    let mut m = machine(&big);
    m.0.regs.a = 0x55;
    assert_eq!(
        restore(&mut m.0, &mut m.1, &s),
        Err(SnapshotError::WrongRom)
    );
    assert_eq!(m.0.regs.a, 0x55);
    let mut none = (Cpu::new(), SysBus::new());
    assert_eq!(
        restore(&mut none.0, &mut none.1, &s),
        Err(SnapshotError::WrongRom)
    );
    let s2 = snapshot(&none.0, &none.1);
    assert_eq!(
        restore(&mut m.0, &mut m.1, &s2),
        Err(SnapshotError::WrongRom)
    );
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
fn fast_forward_runs_the_clamped_frame_count() {
    let mut m = machine(&rom(0x00, false, 0, &[0x18, 0xFE]));
    let (frames, start) = (fast_forward(&mut m.0, &mut m.1, 3), m.0.m_cycles);
    assert_eq!((frames, start >= 3 * FRAME_CYCLES), (3, true));
    assert_eq!(fast_forward(&mut m.0, &mut m.1, 0), 1);
    assert_eq!(fast_forward(&mut m.0, &mut m.1, 1000), MAX_SPEED);
    assert!(m.0.m_cycles >= (4 + MAX_SPEED as u64) * FRAME_CYCLES);
    assert!(m.0.m_cycles < (5 + MAX_SPEED as u64) * FRAME_CYCLES);
}

fn program() -> impl Strategy<Value = (u8, bool, Vec<u8>, Vec<u8>)> {
    (
        prop::sample::select(vec![0x00u8, 0x03, 0x10, 0x1B]),
        any::<bool>(),
        prop::collection::vec(any::<u8>(), 0..48),
        prop::collection::vec(any::<u8>(), 0..32),
    )
}

fn build(kind: u8, cgb: bool, code: &[u8], wram: &[u8]) -> (Vec<u8>, (Cpu, SysBus)) {
    let mut prologue = vec![0x3E, 0x80, 0xE0, 0x26, 0x3E, 0xFF, 0xE0, 0x25];
    prologue.extend_from_slice(code);
    let r = rom(kind, cgb, 3, &prologue);
    let mut m = machine(&r);
    m.1.mem[0xC000..0xC000 + wram.len()].copy_from_slice(wram);
    m.1.apu.set_sample_rate(44_100).unwrap();
    (r, m)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn snapshot_restore_run_equals_running_straight((kind, cgb, code, wram) in program(), pre in 0u64..3) {
        let (r, mut a) = build(kind, cgb, &code, &wram);
        run_frames(&mut a.0, &mut a.1, pre);
        let s = snapshot(&a.0, &a.1);
        run_frames(&mut a.0, &mut a.1, 2);
        let want = view(&a);
        let (_, mut b) = build(kind, cgb, &[0xFF; 3], &[1; 5]);
        b.1.cart = Some(Cartridge::parse(&r).unwrap());
        prop_assert_eq!(restore(&mut b.0, &mut b.1, &s), Ok(()));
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
