// Baseline N1.
pub struct Naive {
    pub mem: Vec<u8>,
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub h: u8,
    pub l: u8,
    pub zero: bool,
    pub pc: u16,
}

type Op = Box<dyn Fn(&mut Naive)>;

impl Naive {
    fn next(&mut self) -> u8 {
        let v = self.mem[self.pc as usize];
        self.pc = self.pc.wrapping_add(1);
        v
    }

    fn jump(&mut self) {
        let off = self.next() as i8;
        self.pc = self.pc.wrapping_add(off as u16);
    }
}

pub struct Interp {
    pub state: Naive,
    table: Vec<Op>,
}

impl Interp {
    pub fn new(program: &[u8]) -> Interp {
        let mut mem = vec![0u8; 0x10000];
        mem[..program.len()].copy_from_slice(program);
        let state = Naive {
            mem,
            a: 0,
            b: 0,
            c: 0,
            h: 0,
            l: 0,
            zero: false,
            pc: 0,
        };
        let mut table: Vec<Op> = Vec::new();
        for _ in 0..256 {
            table.push(Box::new(|_| panic!("opcode not in the benchmark subset")));
        }
        table[0x06] = Box::new(|s| s.b = s.next());
        table[0x0E] = Box::new(|s| s.c = s.next());
        table[0x21] = Box::new(|s| {
            s.l = s.next();
            s.h = s.next();
        });
        table[0x80] = Box::new(|s| s.a = s.a.wrapping_add(s.b));
        table[0x3C] = Box::new(|s| s.a = s.a.wrapping_add(1));
        table[0x77] = Box::new(|s| {
            let at = ((s.h as usize) << 8) | s.l as usize;
            s.mem[at] = s.a;
        });
        table[0x0D] = Box::new(|s| {
            s.c = s.c.wrapping_sub(1);
            s.zero = s.c == 0;
        });
        table[0x20] = Box::new(|s| {
            if s.zero {
                s.pc = s.pc.wrapping_add(1);
            } else {
                s.jump();
            }
        });
        table[0x18] = Box::new(|s| s.jump());
        Interp { state, table }
    }

    pub fn run(&mut self, instructions: u64) {
        for _ in 0..instructions {
            let op = self.state.next();
            (self.table[op as usize])(&mut self.state);
        }
    }
}
