use pocketcore_core::{Bus, Cpu, SysBus};

const IF: u16 = 0xFF0F;
const IE: u16 = 0xFFFF;

fn setup(code: &[u8]) -> (Cpu, SysBus) {
    let mut bus = SysBus::new();
    bus.mem[0x100..0x100 + code.len()].copy_from_slice(code);
    let mut cpu = Cpu::new();
    cpu.regs.pc = 0x100;
    cpu.regs.sp = 0xD000;
    (cpu, bus)
}

#[test]
fn ime_starts_off_and_ei_di_toggle_it() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0x00, 0xF3]);
    assert!(!cpu.ime);
    cpu.step(&mut bus);
    assert!(!cpu.ime);
    cpu.step(&mut bus);
    assert!(cpu.ime);
    cpu.step(&mut bus);
    assert!(!cpu.ime);
}

#[test]
fn ei_then_di_leaves_ime_off() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0xF3, 0x00]);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert!(!cpu.ime);
}

#[test]
fn ei_delay_runs_one_more_instruction_before_dispatch() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0x3C, 0x3C]);
    bus.write(IE, 0x01);
    bus.write(IF, 0x01);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.a, 1);
    assert_eq!(cpu.regs.pc, 0x102);
    let used = cpu.step(&mut bus);
    assert_eq!(used, 5);
    assert_eq!(cpu.regs.pc, 0x40);
    assert_eq!(cpu.regs.a, 1);
}

#[test]
fn dispatch_pushes_pc_clears_flag_and_ime() {
    let (mut cpu, mut bus) = setup(&[0x00]);
    cpu.ime = true;
    bus.write(IE, 0x04);
    bus.write(IF, 0x04);
    let used = cpu.step(&mut bus);
    assert_eq!(used, 5);
    assert_eq!(cpu.regs.pc, 0x50);
    assert_eq!(cpu.regs.sp, 0xCFFE);
    assert_eq!(bus.mem[0xCFFE], 0x00);
    assert_eq!(bus.mem[0xCFFF], 0x01);
    assert!(!cpu.ime);
    assert_eq!(bus.read(IF) & 0x1F, 0);
}

#[test]
fn vectors_and_priority() {
    let vectors = [0x40, 0x48, 0x50, 0x58, 0x60];
    for (bit, want) in vectors.iter().enumerate() {
        let (mut cpu, mut bus) = setup(&[0x00]);
        cpu.ime = true;
        bus.write(IE, 0x1F);
        bus.write(IF, 0x1F << bit & 0x1F);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs.pc, *want, "bit {bit}");
        assert_eq!(bus.read(IF) & 0x1F, (0x1F << bit & 0x1F) & !(1 << bit));
    }
}

#[test]
fn masked_interrupt_is_not_taken() {
    let (mut cpu, mut bus) = setup(&[0x3C]);
    cpu.ime = true;
    bus.write(IE, 0x01);
    bus.write(IF, 0x02);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x101);
    assert_eq!(cpu.regs.a, 1);
}

#[test]
fn reti_sets_ime_at_once() {
    let (mut cpu, mut bus) = setup(&[0xD9]);
    cpu.regs.sp = 0xCFFE;
    bus.mem[0xCFFE] = 0x34;
    bus.mem[0xCFFF] = 0x12;
    assert!(!cpu.ime);
    let used = cpu.step(&mut bus);
    assert_eq!(used, 4);
    assert!(cpu.ime);
    assert_eq!(cpu.regs.pc, 0x1234);
}

#[test]
fn ret_leaves_ime_alone() {
    let (mut cpu, mut bus) = setup(&[0xC9]);
    cpu.regs.sp = 0xCFFE;
    cpu.step(&mut bus);
    assert!(!cpu.ime);
}

#[test]
fn reti_then_pending_interrupt_dispatches_next() {
    let (mut cpu, mut bus) = setup(&[0xD9]);
    cpu.regs.sp = 0xCFFE;
    bus.mem[0xCFFE] = 0x00;
    bus.mem[0xCFFF] = 0x02;
    bus.write(IE, 0x01);
    bus.write(IF, 0x01);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x40);
}

#[test]
fn halt_waits_then_wakes_on_interrupt_without_ime() {
    let (mut cpu, mut bus) = setup(&[0x76, 0x3C]);
    cpu.step(&mut bus);
    assert!(cpu.halted);
    assert_eq!(cpu.step(&mut bus), 1);
    assert!(cpu.halted);
    bus.write(IE, 0x04);
    bus.write(IF, 0x04);
    cpu.step(&mut bus);
    assert!(!cpu.halted);
    assert_eq!(cpu.regs.a, 1);
    assert_eq!(cpu.regs.pc, 0x102);
    assert_eq!(bus.read(IF) & 0x04, 0x04);
}

#[test]
fn halt_wakes_and_dispatches_with_ime() {
    let (mut cpu, mut bus) = setup(&[0x76, 0x3C]);
    cpu.ime = true;
    cpu.step(&mut bus);
    bus.write(IE, 0x01);
    bus.write(IF, 0x01);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x40);
    assert_eq!(bus.mem[0xCFFE], 0x01);
    assert_eq!(bus.mem[0xCFFF], 0x01);
}

#[test]
fn halt_bug_repeats_next_byte() {
    let (mut cpu, mut bus) = setup(&[0x76, 0x3C, 0x00]);
    bus.write(IE, 0x01);
    bus.write(IF, 0x01);
    cpu.step(&mut bus);
    assert!(!cpu.halted);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.a, 1);
    assert_eq!(cpu.regs.pc, 0x101);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.a, 2);
    assert_eq!(cpu.regs.pc, 0x102);
}

#[test]
fn stop_is_two_bytes_and_halts() {
    let (mut cpu, mut bus) = setup(&[0x10, 0x00, 0x3C]);
    cpu.step(&mut bus);
    assert!(cpu.halted);
    assert_eq!(cpu.regs.pc, 0x102);
    bus.write(IE, 0x10);
    bus.write(IF, 0x10);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.a, 1);
}

#[test]
fn unused_opcode_locks_the_cpu() {
    let (mut cpu, mut bus) = setup(&[0xD3, 0x3C]);
    cpu.step(&mut bus);
    assert!(cpu.locked);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.a, 0);
}

#[test]
fn timer_overflow_raises_interrupt_flag() {
    let (mut cpu, mut bus) = setup(&[0x00; 64]);
    bus.write(0xFF07, 0x05);
    bus.write(0xFF05, 0xFF);
    bus.write(0xFF06, 0x42);
    for _ in 0..2 {
        cpu.step(&mut bus);
    }
    assert_eq!(bus.read(IF) & 0x04, 0x04);
    assert_eq!(bus.read(0xFF05), 0x42);
}

#[test]
fn timer_interrupt_end_to_end() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    bus.write(IE, 0x04);
    bus.write(0xFF07, 0x05);
    bus.write(0xFF05, 0xFF);
    for _ in 0..10 {
        cpu.step(&mut bus);
        if cpu.regs.pc == 0x50 {
            break;
        }
    }
    assert_eq!(cpu.regs.pc, 0x50);
}

fn pend(bus: &mut SysBus, ie: u8, flags: u8) {
    bus.write(IE, ie);
    bus.write(IF, flags);
}

#[test]
fn ei_then_halt_wakes_and_dispatches() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0x76, 0x3C]);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert!(cpu.halted);
    assert!(cpu.ime);
    pend(&mut bus, 0x01, 0x01);
    let used = cpu.step(&mut bus);
    assert_eq!(used, 5);
    assert_eq!(cpu.regs.pc, 0x40);
    assert_eq!(bus.mem[0xCFFE], 0x02);
    assert_eq!(bus.mem[0xCFFF], 0x01);
}

#[test]
fn ei_then_halt_with_pending_takes_the_interrupt_next() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0x76, 0x3C]);
    pend(&mut bus, 0x01, 0x01);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert!(!cpu.halted);
    assert!(cpu.ime);
    let used = cpu.step(&mut bus);
    assert_eq!(used, 5);
    assert_eq!(cpu.regs.pc, 0x40);
    assert_eq!(cpu.regs.a, 0);
    // Return address is the HALT byte
    let ret = u16::from(bus.mem[0xCFFF]) << 8 | u16::from(bus.mem[0xCFFE]);
    assert_eq!(ret, 0x0101);
}

#[test]
fn double_ei_does_not_extend_the_delay() {
    let (mut cpu, mut bus) = setup(&[0xFB, 0xFB, 0x3C]);
    pend(&mut bus, 0x01, 0x01);
    cpu.step(&mut bus);
    assert!(!cpu.ime);
    cpu.step(&mut bus);
    assert!(cpu.ime);
    assert_eq!(cpu.regs.a, 0);
    let used = cpu.step(&mut bus);
    assert_eq!(used, 5);
    assert_eq!(cpu.regs.pc, 0x40);
}

#[test]
fn partly_masked_sources_dispatch_in_priority_order() {
    let (mut cpu, mut bus) = setup(&[0x00]);
    cpu.ime = true;
    pend(&mut bus, 0x0A, 0x1F);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x48);
    assert_eq!(bus.read(IF) & 0x1F, 0x1D);
    cpu.ime = true;
    bus.mem[0x48] = 0x00;
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x58);
    assert_eq!(bus.read(IF) & 0x1F, 0x15);
    cpu.ime = true;
    bus.mem[0x58] = 0x00;
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x59);
    assert_eq!(bus.read(IF) & 0x1F, 0x15);
}

#[test]
fn reti_with_ime_already_on_keeps_it_on() {
    let (mut cpu, mut bus) = setup(&[0xD9]);
    cpu.ime = true;
    cpu.regs.sp = 0xCFFE;
    bus.mem[0xCFFE] = 0x00;
    bus.mem[0xCFFF] = 0x02;
    let used = cpu.step(&mut bus);
    assert_eq!(used, 4);
    assert!(cpu.ime);
    assert_eq!(cpu.regs.pc, 0x200);
}

#[test]
fn di_with_pending_interrupt_blocks_dispatch() {
    let (mut cpu, mut bus) = setup(&[0xF3, 0x3C]);
    pend(&mut bus, 0x01, 0x01);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x102);
    assert_eq!(cpu.regs.a, 1);
    assert_eq!(bus.read(IF) & 0x01, 0x01);
}

#[test]
fn dispatch_wins_over_di_when_ime_is_on() {
    let (mut cpu, mut bus) = setup(&[0xF3]);
    cpu.ime = true;
    pend(&mut bus, 0x01, 0x01);
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.pc, 0x40);
}

#[test]
fn dispatch_from_halt_takes_five_cycles() {
    let (mut cpu, mut bus) = setup(&[0x76]);
    cpu.ime = true;
    cpu.step(&mut bus);
    assert!(cpu.halted);
    pend(&mut bus, 0x08, 0x08);
    let used = cpu.step(&mut bus);
    assert_eq!(used, 5);
    assert!(!cpu.halted);
    assert_eq!(cpu.regs.pc, 0x58);
}
