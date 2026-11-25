use super::*;

fn ring(cap: usize, items: &[u8]) -> RewindBuffer {
    let mut r = RewindBuffer::new(1, cap);
    for i in items {
        r.push(vec![*i]);
    }
    r
}

#[test]
fn ring_wraps_and_keeps_the_newest() {
    let mut r = ring(3, &[1, 2, 3, 4, 5]);
    assert_eq!(r.len(), 3);
    assert_eq!(r.bytes(), 3);
    assert_eq!(r.pop_back(3), Some(vec![3]));
    assert!(r.is_empty());
}

#[test]
fn pop_back_counts_from_the_newest() {
    let mut r = ring(4, &[10, 20, 30, 40]);
    assert_eq!(r.pop_back(1), Some(vec![40]));
    assert_eq!(r.pop_back(2), Some(vec![20]));
    assert_eq!(r.len(), 1);
    assert_eq!(r.pop_back(1), Some(vec![10]));
}

#[test]
fn pop_back_out_of_range_changes_nothing() {
    let mut r = ring(4, &[1, 2]);
    assert_eq!(r.pop_back(0), None);
    assert_eq!(r.pop_back(3), None);
    assert_eq!(r.len(), 2);
}

#[test]
fn zero_settings_are_raised_to_one() {
    let mut r = RewindBuffer::new(0, 0);
    r.push(vec![1]);
    r.push(vec![2]);
    assert_eq!(r.len(), 1);
    r.on_frame(&Cpu::new(), &SysBus::new());
    assert_eq!(r.len(), 1);
}

#[test]
fn one_snapshot_every_n_frames() {
    let (cpu, bus) = (Cpu::new(), SysBus::new());
    let mut r = RewindBuffer::new(3, 10);
    for _ in 0..8 {
        r.on_frame(&cpu, &bus);
    }
    assert_eq!(r.len(), 2);
    assert_eq!(r.bytes(), 2 * snapshot(&cpu, &bus).len());
}

#[test]
fn rewind_restores_the_older_state() {
    let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
    let mut r = RewindBuffer::new(1, 4);
    for pc in [0x10u16, 0x20, 0x30] {
        cpu.regs.pc = pc;
        r.on_frame(&cpu, &bus);
    }
    cpu.regs.pc = 0x99;
    assert_eq!(r.rewind(&mut cpu, &mut bus, 2), Ok(true));
    assert_eq!(cpu.regs.pc, 0x20);
    assert_eq!(r.len(), 1);
    assert_eq!(r.rewind(&mut cpu, &mut bus, 2), Ok(false));
    assert_eq!(cpu.regs.pc, 0x20);
}
