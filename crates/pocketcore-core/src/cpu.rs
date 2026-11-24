/// Spike CPU with a few opcodes.
pub struct Cpu {
    /// Accumulator.
    pub a: u8,
    /// Register B.
    pub b: u8,
    /// Program counter.
    pub pc: u16,
    /// Set by HALT.
    pub halted: bool,
    /// Flat 64 KB memory.
    pub mem: Vec<u8>,
}

impl Cpu {
    /// Load a program at address 0.
    pub fn new(program: &[u8]) -> Cpu {
        let mut mem = vec![0u8; 0x10000];
        let n = program.len().min(mem.len());
        mem[..n].copy_from_slice(&program[..n]);
        Cpu {
            a: 0,
            b: 0,
            pc: 0,
            halted: false,
            mem,
        }
    }

    fn fetch(&mut self) -> u8 {
        let v = self.mem[self.pc as usize];
        self.pc = self.pc.wrapping_add(1);
        v
    }

    /// Run one instruction.
    pub fn step(&mut self) {
        match self.fetch() {
            0x00 => {}
            0x06 => self.b = self.fetch(),
            0x3E => self.a = self.fetch(),
            0x80 => self.a = self.a.wrapping_add(self.b),
            0xEA => {
                let lo = self.fetch() as usize;
                let hi = self.fetch() as usize;
                self.mem[(hi << 8) | lo] = self.a;
            }
            0x76 => self.halted = true,
            _ => self.halted = true,
        }
    }

    /// Run until HALT or the step limit. Returns steps used.
    pub fn run(&mut self, max_steps: u32) -> u32 {
        let mut steps = 0;
        while !self.halted && steps < max_steps {
            self.step();
            steps += 1;
        }
        steps
    }
}
