use pocketcore_core::Cpu;

// LD A,5; LD B,3; ADD A,B; LD (C000),A; HALT
const PROGRAM: [u8; 9] = [0x3E, 0x05, 0x06, 0x03, 0x80, 0xEA, 0x00, 0xC0, 0x76];

#[test]
fn adds_and_stores() {
    let mut cpu = Cpu::new(&PROGRAM);
    let steps = cpu.run(100);
    assert_eq!(steps, 5);
    assert_eq!(cpu.a, 8);
    assert_eq!(cpu.mem[0xC000], 8);
    assert!(cpu.halted);
}

#[test]
fn add_wraps() {
    let mut cpu = Cpu::new(&[0x3E, 0xFF, 0x06, 0x02, 0x80, 0x76]);
    cpu.run(100);
    assert_eq!(cpu.a, 1);
}

#[test]
fn step_limit_stops_a_nop_run() {
    let mut cpu = Cpu::new(&[]);
    assert_eq!(cpu.run(10), 10);
    assert!(!cpu.halted);
}

#[test]
fn unknown_opcode_halts() {
    let mut cpu = Cpu::new(&[0xFF, 0x3E, 0x05]);
    assert_eq!(cpu.run(10), 1);
    assert!(cpu.halted);
    assert_eq!(cpu.a, 0);
}

#[test]
fn store_uses_low_byte_first() {
    let mut cpu = Cpu::new(&[0x3E, 0x07, 0xEA, 0x34, 0xC0, 0x76]);
    cpu.run(10);
    assert_eq!(cpu.mem[0xC034], 7);
}
