use pocketcore_core::*;

fn halted(program: &[u8]) -> (Cpu, SysBus) {
    let mut bus = SysBus::new();
    for (i, b) in program.iter().enumerate() {
        bus.write(i as u16, *b);
    }
    let mut cpu = Cpu::new();
    cpu.regs.sp = 0xFFFE;
    (cpu, bus)
}

#[test]
fn cycle_dots_is_four_or_two_at_double_speed() {
    let mut bus = SysBus::new();
    assert_eq!(cycle_dots(&bus), 4);
    bus.cgb.double = true;
    assert_eq!(cycle_dots(&bus), 2);
}

#[test]
fn frame_constants_agree() {
    assert_eq!(FRAME_DOTS, FRAME_CYCLES * 4);
    assert_eq!(FRAME_DOTS, DOTS_PER_FRAME as u64);
}

#[test]
fn one_frame_runs_frame_cycles() {
    let (mut cpu, mut bus) = halted(&[0x76]);
    run_frames(&mut cpu, &mut bus, 1);
    assert!(cpu.halted);
    assert_eq!(cpu.m_cycles, FRAME_CYCLES);
}

#[test]
fn zero_frames_runs_nothing() {
    let (mut cpu, mut bus) = halted(&[0x76]);
    run_frames(&mut cpu, &mut bus, 0);
    assert_eq!(cpu.m_cycles, 0);
}

#[test]
fn double_speed_frame_runs_twice_the_cycles() {
    let (mut cpu, mut bus) = halted(&[0x76]);
    bus.cgb.double = true;
    run_frames(&mut cpu, &mut bus, 2);
    assert_eq!(cpu.m_cycles, 4 * FRAME_CYCLES);
}

#[test]
fn a_long_instruction_ends_past_the_budget() {
    let mut program = vec![0x00; FRAME_CYCLES as usize - 1];
    program.push(0xCD);
    program.extend_from_slice(&[0x00, 0x00]);
    let (mut cpu, mut bus) = halted(&program);
    run_frames(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.m_cycles, FRAME_CYCLES - 1 + 6);
}

#[test]
fn fast_forward_clamps_speed() {
    let (mut cpu, mut bus) = halted(&[0x76]);
    assert_eq!(fast_forward(&mut cpu, &mut bus, 0), 1);
    assert_eq!(cpu.m_cycles, FRAME_CYCLES);
    assert_eq!(fast_forward(&mut cpu, &mut bus, 3), 3);
    assert_eq!(cpu.m_cycles, 4 * FRAME_CYCLES);
    assert_eq!(fast_forward(&mut cpu, &mut bus, 1000), MAX_SPEED);
    assert_eq!(cpu.m_cycles, (4 + MAX_SPEED as u64) * FRAME_CYCLES);
}

#[test]
fn a_locked_cpu_still_uses_up_the_frame() {
    let (mut cpu, mut bus) = halted(&[0xD3]);
    run_frames(&mut cpu, &mut bus, 1);
    assert!(cpu.locked);
    assert_eq!(cpu.m_cycles, FRAME_CYCLES);
}
