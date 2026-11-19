use pocketcore_core::Cpu;

fn main() {
    let program = [0x3E, 0x05, 0x06, 0x03, 0x80, 0x76];
    let mut cpu = Cpu::new(&program);
    let steps = cpu.run(100);
    println!("spike done: a={} steps={}", cpu.a, steps);
}
