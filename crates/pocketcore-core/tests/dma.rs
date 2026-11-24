use pocketcore_core::{Bus, Cpu, SysBus};

// runs in HRAM at 0xFF80, results go to 0xFFE0 and up
const ROUTINE: &[u8] = &[
    0x3E, 0xC0, // LD A,C0
    0xE0, 0x46, // start DMA
    0xFA, 0x00, 0xC1, // read WRAM
    0xE0, 0xE0, // store
    0xFA, 0x50, 0x01, // read ROM area
    0xE0, 0xE1, // store
    0x3E, 0x55, // LD A,55
    0xEA, 0x4D, 0xFF, // write FF4D, dropped
    0x06, 0x28, // LD B,40
    0x05, // DEC B
    0x20, 0xFD, // JR NZ
    0xFA, 0x00, 0xC1, // read WRAM again
    0xE0, 0xE2, // store
    0xFA, 0x4D, 0xFF, // read FF4D
    0xE0, 0xE3, // store
    0x3E, 0x33, // LD A,33
    0xEA, 0x4D, 0xFF, // write FF4D
    0xFA, 0x4D, 0xFF, // read FF4D
    0xE0, 0xE4, // store
    0x76, // HALT
    0x00, 0x00,
];

#[test]
fn hram_routine_runs_during_dma_and_io_is_blocked() {
    let mut bus = SysBus::new();
    for i in 0..160 {
        bus.mem[0xC000 + i] = i as u8 + 1;
    }
    bus.mem[0xC100] = 0x42;
    bus.mem[0x0150] = 0x77;
    bus.mem[0xFF80..0xFF80 + ROUTINE.len()].copy_from_slice(&ROUTINE);
    let mut cpu = Cpu::new();
    cpu.regs.pc = 0xFF80;
    cpu.run(&mut bus, 1000);
    assert!(cpu.halted);
    assert!(!cpu.locked);
    assert_eq!(bus.mem[0xFFE0], 0xFF, "WRAM read during DMA");
    assert_eq!(bus.mem[0xFFE1], 0xFF, "ROM read during DMA");
    assert_eq!(bus.mem[0xFFE2], 0x42, "WRAM read after DMA");
    assert_eq!(bus.mem[0xFFE3], 0x00, "FF4D write during DMA was dropped");
    assert_eq!(bus.mem[0xFFE4], 0x33, "FF4D write after DMA");
    assert!(!bus.dma_active());
    assert_eq!(bus.mem[0xFE00], 1);
    assert_eq!(bus.mem[0xFE9F], 160);
    assert_eq!(bus.read(0xFF4D), 0x33);
    bus.write(0xFF4D, 0x07);
    assert_eq!(bus.read(0xFF4D), 0x07);
}
