#![allow(dead_code)]
use pocketcore_core::{Cpu, RamBus, Regs};

pub const START: u16 = 0x0100;

pub struct Vector {
    name: &'static str,
    code: &'static [u8],
    init: Regs,
    mem: Vec<(u16, u8)>,
    want: Regs,
    writes: Vec<(u16, u8)>,
    cycles: u32,
}

pub fn vector(
    name: &'static str,
    code: &'static [u8],
    cycles: u32,
    init: impl Fn(&mut Regs),
    want: impl Fn(&mut Regs),
) -> Vector {
    let mut i = Regs {
        pc: START,
        ..Regs::default()
    };
    init(&mut i);
    let mut w = i;
    w.pc = START + code.len() as u16;
    want(&mut w);
    Vector {
        name,
        code,
        init: i,
        mem: vec![],
        want: w,
        writes: vec![],
        cycles,
    }
}

impl Vector {
    pub fn mem(mut self, addr: u16, v: u8) -> Vector {
        self.mem.push((addr, v));
        self
    }

    pub fn writes(mut self, addr: u16, v: u8) -> Vector {
        self.writes.push((addr, v));
        self
    }
}

pub fn run_vectors(list: Vec<Vector>) {
    for v in list {
        let mut bus = RamBus::new();
        for (addr, b) in &v.mem {
            bus.mem[*addr as usize] = *b;
        }
        bus.load(START, v.code);
        let before = bus.mem.clone();
        let mut cpu = Cpu::new();
        cpu.regs = v.init;
        let used = cpu.step(&mut bus);
        let mut diff = vec![];
        for (i, (x, y)) in before.iter().zip(bus.mem.iter()).enumerate() {
            if x != y {
                diff.push((i as u16, *y));
            }
        }
        let mut want_writes = v.writes.clone();
        want_writes.sort();
        assert_eq!(diff, want_writes, "{} memory", v.name);
        assert_eq!(cpu.regs, v.want, "{} registers", v.name);
        assert_eq!(used, v.cycles, "{} cycles", v.name);
        assert!(!cpu.halted, "{} halted", v.name);
    }
}
