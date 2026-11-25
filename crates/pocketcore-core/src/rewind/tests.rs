use super::*;
use crate::SnapshotError;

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
    assert_eq!(r.pop_back(1), Some(vec![2]));
    r.on_frame(&Cpu::new(), &SysBus::new());
    assert_eq!(r.len(), 1);
    r.on_frame(&Cpu::new(), &SysBus::new());
    assert_eq!(r.len(), 1);
    assert_eq!(r.bytes(), snapshot(&Cpu::new(), &SysBus::new()).len());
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

#[test]
fn pop_back_with_the_largest_count_changes_nothing() {
    let mut r = ring(4, &[1, 2]);
    assert_eq!(r.pop_back(usize::MAX), None);
    assert_eq!(r.len(), 2);
}

#[test]
fn a_failed_rewind_keeps_every_entry() {
    let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
    let good = snapshot(&cpu, &bus);
    let mut bad_magic = good.clone();
    bad_magic[0] = b'X';
    let mut bad_line = good.clone();
    bad_line[15 + 25 + 65_536 + 7 + 4] = 200;
    let mut r = RewindBuffer::new(1, 4);
    for s in [good.clone(), bad_magic, bad_line] {
        r.push(s);
    }
    assert_eq!(
        r.rewind(&mut cpu, &mut bus, 2),
        Err(SnapshotError::BadMagic)
    );
    assert_eq!(r.len(), 3);
    let e = r.rewind(&mut cpu, &mut bus, 1);
    assert_eq!(e, Err(SnapshotError::Invalid("ppu line")));
    assert_eq!(r.len(), 3);
    assert_eq!(r.rewind(&mut cpu, &mut bus, 3), Ok(true));
    assert!(r.is_empty());
}

#[test]
fn rewind_with_zero_or_too_many_steps_changes_nothing() {
    let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
    let mut r = ring(4, &[1, 2]);
    assert_eq!(r.rewind(&mut cpu, &mut bus, 0), Ok(false));
    assert_eq!(r.rewind(&mut cpu, &mut bus, usize::MAX), Ok(false));
    assert_eq!(r.len(), 2);
}

#[test]
fn the_frame_count_is_kept_after_a_rewind() {
    let (mut cpu, mut bus) = (Cpu::new(), SysBus::new());
    let mut r = RewindBuffer::new(3, 10);
    for _ in 0..6 {
        r.on_frame(&cpu, &bus);
    }
    r.on_frame(&cpu, &bus);
    assert_eq!(r.len(), 2);
    assert_eq!(r.rewind(&mut cpu, &mut bus, 1), Ok(true));
    assert_eq!(r.len(), 1);
    r.on_frame(&cpu, &bus);
    assert_eq!(r.len(), 1);
    r.on_frame(&cpu, &bus);
    assert_eq!(r.len(), 2);
}
