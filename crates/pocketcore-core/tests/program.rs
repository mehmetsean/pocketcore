use pocketcore_core::{Cpu, RamBus};

// LD A,5; LD B,3; ADD A,B; LD (C000),A; HALT
const PROGRAM: [u8; 9] = [0x3E, 0x05, 0x06, 0x03, 0x80, 0xEA, 0x00, 0xC0, 0x76];

fn run(program: &[u8], max: u32) -> (Cpu, RamBus, u32) {
    let mut bus = RamBus::new();
    bus.load(0, program);
    let mut cpu = Cpu::new();
    let steps = cpu.run(&mut bus, max);
    (cpu, bus, steps)
}

#[test]
fn adds_and_stores() {
    let (cpu, bus, steps) = run(&PROGRAM, 100);
    assert_eq!(steps, 5);
    assert_eq!(cpu.regs.a, 8);
    assert_eq!(bus.mem[0xC000], 8);
    assert!(cpu.halted);
}

#[test]
fn add_wraps() {
    let (cpu, _, _) = run(&[0x3E, 0xFF, 0x06, 0x02, 0x80, 0x76], 100);
    assert_eq!(cpu.regs.a, 1);
}

#[test]
fn step_limit_stops_a_nop_run() {
    let (cpu, _, steps) = run(&[], 10);
    assert_eq!(steps, 10);
    assert!(!cpu.halted);
}

#[test]
fn unknown_opcode_halts() {
    let (cpu, _, steps) = run(&[0xD3, 0x3E, 0x05], 10);
    assert_eq!(steps, 1);
    assert!(cpu.halted);
    assert_eq!(cpu.regs.a, 0);
}

#[test]
fn counts_m_cycles() {
    let (cpu, _, _) = run(&PROGRAM, 100);
    assert_eq!(cpu.m_cycles, 2 + 2 + 1 + 4 + 1);
}
