use pocketcore_core::{Cpu, RamBus};

// HALT, DI, EI, STOP and the 11 unused opcodes wait for later PRs
const PENDING: [u8; 15] = [
    0x10, 0x76, 0xF3, 0xFB, 0xD3, 0xDB, 0xDD, 0xE3, 0xE4, 0xEB, 0xEC, 0xED, 0xF4, 0xFC, 0xFD,
];

fn implemented(code: &[u8]) -> bool {
    let mut bus = RamBus::new();
    bus.load(0x100, code);
    let mut cpu = Cpu::new();
    cpu.regs.pc = 0x100;
    cpu.regs.sp = 0xD000;
    cpu.step(&mut bus);
    !cpu.halted
}

#[test]
fn base_opcodes_are_implemented_except_pending() {
    let mut missing = vec![];
    for op in 0..=255u8 {
        if !implemented(&[op, 0, 0]) {
            missing.push(op);
        }
    }
    assert_eq!(missing, {
        let mut want = PENDING.to_vec();
        want.sort();
        want
    });
}

#[test]
fn all_256_cb_opcodes_are_implemented() {
    for op in 0..=255u8 {
        assert!(implemented(&[0xCB, op]), "CB {op:02X}");
    }
}
