// Plain timer.
mod naive;

use pocketcore_core::{restore, snapshot, Bus, Cpu, RamBus, SysBus};
use std::hint::black_box;
use std::time::Instant;

const PROGRAM: [u8; 15] = [
    0x06, 0x03, 0x21, 0x00, 0xC0, 0x0E, 0x00, 0x80, 0x3C, 0x77, 0x0D, 0x20, 0xFA, 0x18, 0xF6,
];
const INSTRUCTIONS: u64 = 20_000_000;
const FRAMES: u64 = 600;
const FRAME_CYCLES: u64 = 17_556;
const RUNS: usize = 5;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn timed(mut f: impl FnMut()) -> f64 {
    let start = Instant::now();
    f();
    start.elapsed().as_secs_f64()
}

fn check_same() {
    let mut n = naive::Interp::new(&PROGRAM);
    n.run(100_000);
    let mut bus = RamBus::new();
    bus.load(0, &PROGRAM);
    let mut cpu = Cpu::new();
    cpu.run(&mut bus, 100_000);
    let same = n.state.a == cpu.regs.a
        && n.state.c == cpu.regs.c
        && n.state.pc == cpu.regs.pc
        && n.state.mem[0xC000] == bus.mem[0xC000];
    if !same {
        eprintln!("baseline and core disagree");
        std::process::exit(1);
    }
}

fn naive_run() -> f64 {
    let mut n = naive::Interp::new(&PROGRAM);
    let secs = timed(|| n.run(INSTRUCTIONS));
    black_box(n.state.a);
    INSTRUCTIONS as f64 / secs
}

fn core_cpu_only() -> f64 {
    let mut bus = RamBus::new();
    bus.load(0, &PROGRAM);
    let mut cpu = Cpu::new();
    let secs = timed(|| {
        cpu.run(&mut bus, INSTRUCTIONS as u32);
    });
    black_box(cpu.regs.a);
    INSTRUCTIONS as f64 / secs
}

fn core_system() -> (f64, f64) {
    let mut bus = SysBus::new();
    bus.mem[..PROGRAM.len()].copy_from_slice(&PROGRAM);
    bus.write(0xFF40, 0x91);
    let mut cpu = Cpu::new();
    let mut steps = 0u64;
    let limit = FRAMES * FRAME_CYCLES;
    let secs = timed(|| {
        while cpu.m_cycles < limit {
            cpu.step(&mut bus);
            steps += 1;
        }
    });
    black_box(bus.ppu.framebuffer()[0]);
    (steps as f64 / secs, FRAMES as f64 / secs)
}

const COPIES: u32 = 200;

fn snap_times() -> (f64, f64, usize) {
    let mut bus = SysBus::new();
    bus.mem[..PROGRAM.len()].copy_from_slice(&PROGRAM);
    bus.write(0xFF40, 0x91);
    let mut cpu = Cpu::new();
    pocketcore_core::run_frames(&mut cpu, &mut bus, 30);
    let bytes = snapshot(&cpu, &bus);
    let snap = timed(|| {
        for _ in 0..COPIES {
            black_box(snapshot(black_box(&cpu), black_box(&bus)));
        }
    });
    let back = timed(|| {
        for _ in 0..COPIES {
            restore(black_box(&mut cpu), black_box(&mut bus), black_box(&bytes)).unwrap();
        }
    });
    (snap / COPIES as f64, back / COPIES as f64, bytes.len())
}

fn main() {
    check_same();
    let n1 = median((0..RUNS).map(|_| naive_run()).collect());
    let cpu = median((0..RUNS).map(|_| core_cpu_only()).collect());
    let sys: Vec<(f64, f64)> = (0..RUNS).map(|_| core_system()).collect();
    let sys_ips = median(sys.iter().map(|s| s.0).collect());
    let sys_fps = median(sys.iter().map(|s| s.1).collect());
    println!("runs: {RUNS}, median");
    println!("| Executor | Instructions per second (millions) | Frames per second |");
    println!("| --- | --- | --- |");
    println!("| N1 naive, CPU only | {:.1} | n/a |", n1 / 1e6);
    println!("| core, CPU only (RamBus) | {:.1} | n/a |", cpu / 1e6);
    println!(
        "| core, full system (SysBus, LCD on) | {:.1} | {:.0} |",
        sys_ips / 1e6,
        sys_fps
    );
    let st: Vec<(f64, f64, usize)> = (0..RUNS).map(|_| snap_times()).collect();
    let snap = median(st.iter().map(|s| s.0).collect());
    let back = median(st.iter().map(|s| s.1).collect());
    println!(
        "snapshot: {:.1} us, restore: {:.1} us, {} bytes each (DMG, no cartridge)",
        snap * 1e6,
        back * 1e6,
        st[0].2
    );
    println!(
        "rewind memory, 10 s at one snapshot per 6 frames: {} bytes",
        st[0].2 * 100
    );
}
