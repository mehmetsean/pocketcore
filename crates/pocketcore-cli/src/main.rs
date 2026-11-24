use pocketcore_core::{Cpu, RamBus};

fn main() {
    let program = [0x3E, 0x05, 0x06, 0x03, 0x80, 0x76];
    let mut bus = RamBus::new();
    bus.load(0, &program);
    let mut cpu = Cpu::new();
    let steps = cpu.run(&mut bus, 100);
    println!("spike done: a={} steps={}", cpu.regs.a, steps);
}
