use pocketcore_core::{Cpu, RamBus, Regs, FLAG_C, FLAG_H, FLAG_N, FLAG_Z};

const START: u16 = 0x0100;

struct Vector {
    name: &'static str,
    code: &'static [u8],
    init: Regs,
    mem: Vec<(u16, u8)>,
    want: Regs,
    writes: Vec<(u16, u8)>,
    cycles: u32,
}

fn vector(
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
    fn mem(mut self, addr: u16, v: u8) -> Vector {
        self.mem.push((addr, v));
        self
    }

    fn writes(mut self, addr: u16, v: u8) -> Vector {
        self.writes.push((addr, v));
        self
    }
}

fn vectors() -> Vec<Vector> {
    vec![
        vector("nop", &[0x00], 1, |_| {}, |_| {}),
        vector("ld b,n", &[0x06, 0x42], 2, |_| {}, |r| r.b = 0x42),
        vector("ld a,n", &[0x3E, 0x99], 2, |_| {}, |r| r.a = 0x99),
        vector("ld c,d", &[0x4A], 1, |r| r.d = 7, |r| r.c = 7),
        vector("ld a,l", &[0x7D], 1, |r| r.l = 9, |r| r.a = 9),
        vector("ld h,h", &[0x64], 1, |r| r.h = 3, |_| {}),
        vector(
            "ld e,(hl)",
            &[0x5E],
            2,
            |r| r.set_hl(0xC000),
            |r| r.e = 0x55,
        )
        .mem(0xC000, 0x55),
        vector(
            "ld (hl),b",
            &[0x70],
            2,
            |r| {
                r.set_hl(0xC010);
                r.b = 0x77;
            },
            |_| {},
        )
        .writes(0xC010, 0x77),
        vector("ld (hl),n", &[0x36, 0x21], 3, |r| r.set_hl(0xC020), |_| {}).writes(0xC020, 0x21),
        vector(
            "ld bc,nn",
            &[0x01, 0x34, 0x12],
            3,
            |_| {},
            |r| r.set_bc(0x1234),
        ),
        vector(
            "ld de,nn",
            &[0x11, 0xCD, 0xAB],
            3,
            |_| {},
            |r| r.set_de(0xABCD),
        ),
        vector(
            "ld hl,nn",
            &[0x21, 0x00, 0xC0],
            3,
            |_| {},
            |r| r.set_hl(0xC000),
        ),
        vector(
            "ld sp,nn",
            &[0x31, 0xFE, 0xFF],
            3,
            |_| {},
            |r| r.sp = 0xFFFE,
        ),
        vector(
            "ld (bc),a",
            &[0x02],
            2,
            |r| {
                r.set_bc(0xC030);
                r.a = 0x11;
            },
            |_| {},
        )
        .writes(0xC030, 0x11),
        vector(
            "ld (de),a",
            &[0x12],
            2,
            |r| {
                r.set_de(0xC031);
                r.a = 0x12;
            },
            |_| {},
        )
        .writes(0xC031, 0x12),
        vector(
            "ld a,(bc)",
            &[0x0A],
            2,
            |r| r.set_bc(0xC040),
            |r| r.a = 0x6A,
        )
        .mem(0xC040, 0x6A),
        vector(
            "ld a,(de)",
            &[0x1A],
            2,
            |r| r.set_de(0xC041),
            |r| r.a = 0x6B,
        )
        .mem(0xC041, 0x6B),
        vector(
            "ld (hl+),a",
            &[0x22],
            2,
            |r| {
                r.set_hl(0xC050);
                r.a = 5;
            },
            |r| r.set_hl(0xC051),
        )
        .writes(0xC050, 5),
        vector(
            "ld (hl-),a",
            &[0x32],
            2,
            |r| {
                r.set_hl(0xC050);
                r.a = 6;
            },
            |r| r.set_hl(0xC04F),
        )
        .writes(0xC050, 6),
        vector(
            "ld a,(hl+)",
            &[0x2A],
            2,
            |r| r.set_hl(0xC060),
            |r| {
                r.a = 0x31;
                r.set_hl(0xC061);
            },
        )
        .mem(0xC060, 0x31),
        vector(
            "ld a,(hl-) wraps hl",
            &[0x3A],
            2,
            |r| r.set_hl(0x0000),
            |r| {
                r.a = 0x32;
                r.set_hl(0xFFFF);
            },
        )
        .mem(0x0000, 0x32),
        vector("ldh (n),a", &[0xE0, 0x80], 3, |r| r.a = 0x44, |_| {}).writes(0xFF80, 0x44),
        vector("ldh a,(n)", &[0xF0, 0x81], 3, |_| {}, |r| r.a = 0x45).mem(0xFF81, 0x45),
        vector(
            "ld (c),a",
            &[0xE2],
            2,
            |r| {
                r.c = 0x82;
                r.a = 0x46;
            },
            |_| {},
        )
        .writes(0xFF82, 0x46),
        vector("ld a,(c)", &[0xF2], 2, |r| r.c = 0x83, |r| r.a = 0x47).mem(0xFF83, 0x47),
        vector("ld (nn),a", &[0xEA, 0x00, 0xC1], 4, |r| r.a = 0x48, |_| {}).writes(0xC100, 0x48),
        vector("ld a,(nn)", &[0xFA, 0x01, 0xC1], 4, |_| {}, |r| r.a = 0x49).mem(0xC101, 0x49),
        vector(
            "ld (nn),sp",
            &[0x08, 0x00, 0xC2],
            5,
            |r| r.sp = 0xBEEF,
            |_| {},
        )
        .writes(0xC200, 0xEF)
        .writes(0xC201, 0xBE),
        vector(
            "ld sp,hl",
            &[0xF9],
            2,
            |r| r.set_hl(0x1234),
            |r| r.sp = 0x1234,
        ),
        vector(
            "ld hl,sp+e",
            &[0xF8, 0x02],
            3,
            |r| r.sp = 0x00FF,
            |r| {
                r.set_hl(0x0101);
                r.f = FLAG_H | FLAG_C;
            },
        ),
        vector(
            "ld hl,sp-e",
            &[0xF8, 0xFE],
            3,
            |r| r.sp = 0x0010,
            |r| {
                r.set_hl(0x000E);
                r.f = FLAG_C;
            },
        ),
        vector(
            "add sp,e",
            &[0xE8, 0x01],
            4,
            |r| {
                r.sp = 0x000F;
                r.f = FLAG_Z | FLAG_N;
            },
            |r| {
                r.sp = 0x0010;
                r.f = FLAG_H;
            },
        ),
        vector(
            "add a,b",
            &[0x80],
            1,
            |r| {
                r.a = 0x3A;
                r.b = 0xC6;
            },
            |r| {
                r.a = 0;
                r.f = FLAG_Z | FLAG_H | FLAG_C;
            },
        ),
        vector(
            "add a,n no flags",
            &[0xC6, 0x01],
            2,
            |r| r.a = 0x10,
            |r| r.a = 0x11,
        ),
        vector(
            "adc a,c with carry",
            &[0x89],
            1,
            |r| {
                r.a = 0x0E;
                r.c = 0x01;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0x10;
                r.f = FLAG_H;
            },
        ),
        vector(
            "adc a,n full",
            &[0xCE, 0xFF],
            2,
            |r| {
                r.a = 0xFF;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0xFF;
                r.f = FLAG_H | FLAG_C;
            },
        ),
        vector(
            "add a,(hl)",
            &[0x86],
            2,
            |r| {
                r.a = 1;
                r.set_hl(0xC070);
            },
            |r| r.a = 3,
        )
        .mem(0xC070, 2),
        vector(
            "sub b",
            &[0x90],
            1,
            |r| {
                r.a = 0x3E;
                r.b = 0x3E;
            },
            |r| {
                r.a = 0;
                r.f = FLAG_Z | FLAG_N;
            },
        ),
        vector(
            "sub n borrow",
            &[0xD6, 0x01],
            2,
            |r| r.a = 0x00,
            |r| {
                r.a = 0xFF;
                r.f = FLAG_N | FLAG_H | FLAG_C;
            },
        ),
        vector(
            "sbc a,n with carry",
            &[0xDE, 0x0F],
            2,
            |r| {
                r.a = 0x10;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0x00;
                r.f = FLAG_Z | FLAG_N | FLAG_H;
            },
        ),
        vector(
            "sbc a,a with carry",
            &[0x9F],
            1,
            |r| {
                r.a = 0x42;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0xFF;
                r.f = FLAG_N | FLAG_H | FLAG_C;
            },
        ),
        vector(
            "and c",
            &[0xA1],
            1,
            |r| {
                r.a = 0xF0;
                r.c = 0x0F;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0;
                r.f = FLAG_Z | FLAG_H;
            },
        ),
        vector(
            "xor a",
            &[0xAF],
            1,
            |r| {
                r.a = 0x77;
                r.f = FLAG_C | FLAG_N;
            },
            |r| {
                r.a = 0;
                r.f = FLAG_Z;
            },
        ),
        vector("or n", &[0xF6, 0x0F], 2, |r| r.a = 0xF0, |r| r.a = 0xFF),
        vector(
            "cp n equal",
            &[0xFE, 0x20],
            2,
            |r| r.a = 0x20,
            |r| r.f = FLAG_Z | FLAG_N,
        ),
        vector(
            "cp b less",
            &[0xB8],
            1,
            |r| {
                r.a = 0x10;
                r.b = 0x20;
            },
            |r| r.f = FLAG_N | FLAG_C,
        ),
        vector(
            "cp n half borrow",
            &[0xFE, 0x01],
            2,
            |r| r.a = 0x10,
            |r| r.f = FLAG_N | FLAG_H,
        ),
        vector(
            "inc b half carry",
            &[0x04],
            1,
            |r| {
                r.b = 0x0F;
                r.f = FLAG_C;
            },
            |r| {
                r.b = 0x10;
                r.f = FLAG_H | FLAG_C;
            },
        ),
        vector(
            "inc a wraps to zero",
            &[0x3C],
            1,
            |r| r.a = 0xFF,
            |r| {
                r.a = 0;
                r.f = FLAG_Z | FLAG_H;
            },
        ),
        vector(
            "dec c",
            &[0x0D],
            1,
            |r| r.c = 0x10,
            |r| {
                r.c = 0x0F;
                r.f = FLAG_N | FLAG_H;
            },
        ),
        vector(
            "dec d to zero",
            &[0x15],
            1,
            |r| r.d = 1,
            |r| {
                r.d = 0;
                r.f = FLAG_Z | FLAG_N;
            },
        ),
        vector("inc (hl)", &[0x34], 3, |r| r.set_hl(0xC080), |r| r.f = 0)
            .mem(0xC080, 0x41)
            .writes(0xC080, 0x42),
        vector(
            "dec (hl)",
            &[0x35],
            3,
            |r| r.set_hl(0xC081),
            |r| r.f = FLAG_N,
        )
        .mem(0xC081, 0x41)
        .writes(0xC081, 0x40),
        vector("inc bc", &[0x03], 2, |r| r.set_bc(0xFFFF), |r| r.set_bc(0)),
        vector(
            "inc sp keeps flags",
            &[0x33],
            2,
            |r| {
                r.sp = 1;
                r.f = FLAG_Z;
            },
            |r| r.sp = 2,
        ),
        vector("dec de", &[0x1B], 2, |r| r.set_de(0), |r| r.set_de(0xFFFF)),
        vector(
            "add hl,bc",
            &[0x09],
            2,
            |r| {
                r.set_hl(0x0FFF);
                r.set_bc(0x0001);
                r.f = FLAG_Z;
            },
            |r| {
                r.set_hl(0x1000);
                r.f = FLAG_Z | FLAG_H;
            },
        ),
        vector(
            "add hl,hl carry",
            &[0x29],
            2,
            |r| r.set_hl(0x8000),
            |r| {
                r.set_hl(0);
                r.f = FLAG_C;
            },
        ),
        vector(
            "cpl",
            &[0x2F],
            1,
            |r| r.a = 0x35,
            |r| {
                r.a = 0xCA;
                r.f = FLAG_N | FLAG_H;
            },
        ),
        vector(
            "scf",
            &[0x37],
            1,
            |r| r.f = FLAG_N | FLAG_H,
            |r| r.f = FLAG_C,
        ),
        vector(
            "ccf",
            &[0x3F],
            1,
            |r| r.f = FLAG_C | FLAG_Z,
            |r| r.f = FLAG_Z,
        ),
        vector(
            "add sp,-1 from zero",
            &[0xE8, 0xFF],
            4,
            |_| {},
            |r| r.sp = 0xFFFF,
        ),
        vector(
            "add sp,e sets carry",
            &[0xE8, 0x10],
            4,
            |r| r.sp = 0x00F0,
            |r| {
                r.sp = 0x0100;
                r.f = FLAG_C;
            },
        ),
        vector(
            "add sp,e crosses 0x0100",
            &[0xE8, 0x01],
            4,
            |r| r.sp = 0x00FF,
            |r| {
                r.sp = 0x0100;
                r.f = FLAG_H | FLAG_C;
            },
        ),
        vector(
            "add sp,-1 from one",
            &[0xE8, 0xFF],
            4,
            |r| r.sp = 0x0001,
            |r| {
                r.sp = 0x0000;
                r.f = FLAG_H | FLAG_C;
            },
        ),
        vector(
            "ld hl,sp-1 from zero",
            &[0xF8, 0xFF],
            3,
            |_| {},
            |r| r.set_hl(0xFFFF),
        ),
        vector(
            "ld hl,sp+e sets carry",
            &[0xF8, 0x10],
            3,
            |r| r.sp = 0x00F0,
            |r| {
                r.set_hl(0x0100);
                r.f = FLAG_C;
            },
        ),
        vector(
            "ld hl,sp+e crosses 0x0100",
            &[0xF8, 0x01],
            3,
            |r| r.sp = 0x00FF,
            |r| {
                r.set_hl(0x0100);
                r.f = FLAG_H | FLAG_C;
            },
        ),
        vector(
            "ld hl,sp-1 from one",
            &[0xF8, 0xFF],
            3,
            |r| r.sp = 0x0001,
            |r| {
                r.set_hl(0x0000);
                r.f = FLAG_H | FLAG_C;
            },
        ),
        vector(
            "adc carry in sets C not H",
            &[0xCE, 0x10],
            2,
            |r| {
                r.a = 0xF0;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0x01;
                r.f = FLAG_C;
            },
        ),
        vector(
            "sbc zero minus zero minus carry",
            &[0xDE, 0x00],
            2,
            |r| r.f = FLAG_C,
            |r| {
                r.a = 0xFF;
                r.f = FLAG_N | FLAG_H | FLAG_C;
            },
        ),
        vector(
            "sub half borrow high nibble",
            &[0xD6, 0x02],
            2,
            |r| r.a = 0x31,
            |r| {
                r.a = 0x2F;
                r.f = FLAG_N | FLAG_H;
            },
        ),
        vector(
            "cp half borrow high nibble",
            &[0xFE, 0x02],
            2,
            |r| r.a = 0x31,
            |r| r.f = FLAG_N | FLAG_H,
        ),
        vector(
            "add hl,sp",
            &[0x39],
            2,
            |r| {
                r.set_hl(0x8FFF);
                r.sp = 0x8001;
            },
            |r| {
                r.set_hl(0x1000);
                r.f = FLAG_H | FLAG_C;
            },
        ),
        vector(
            "inc (hl) half carry",
            &[0x34],
            3,
            |r| r.set_hl(0xC082),
            |r| r.f = FLAG_H,
        )
        .mem(0xC082, 0x0F)
        .writes(0xC082, 0x10),
        vector(
            "inc (hl) to zero",
            &[0x34],
            3,
            |r| r.set_hl(0xC083),
            |r| r.f = FLAG_Z | FLAG_H,
        )
        .mem(0xC083, 0xFF)
        .writes(0xC083, 0x00),
        vector(
            "dec (hl) half borrow",
            &[0x35],
            3,
            |r| r.set_hl(0xC084),
            |r| r.f = FLAG_N | FLAG_H,
        )
        .mem(0xC084, 0x10)
        .writes(0xC084, 0x0F),
        vector(
            "cpl keeps Z and C",
            &[0x2F],
            1,
            |r| r.f = FLAG_Z | FLAG_C,
            |r| {
                r.a = 0xFF;
                r.f = FLAG_Z | FLAG_C | FLAG_N | FLAG_H;
            },
        ),
        vector(
            "scf keeps Z",
            &[0x37],
            1,
            |r| r.f = FLAG_Z,
            |r| r.f = FLAG_Z | FLAG_C,
        ),
        vector(
            "ccf sets C and keeps Z",
            &[0x3F],
            1,
            |r| r.f = FLAG_Z,
            |r| r.f = FLAG_Z | FLAG_C,
        ),
    ]
}

#[test]
fn all_vectors_pass() {
    let list = vectors();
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

fn reg(cpu: &Cpu, bus: &RamBus, i: u8) -> u8 {
    let r = &cpu.regs;
    [r.b, r.c, r.d, r.e, r.h, r.l, bus.mem[0xC200], r.a][i as usize]
}

#[test]
fn every_register_move_works() {
    for dst in 0..8u8 {
        for src in 0..8u8 {
            let op = 0x40 | (dst << 3) | src;
            if op == 0x76 {
                continue;
            }
            let mut bus = RamBus::new();
            bus.load(START, &[op]);
            bus.mem[0xC200] = 0x5A;
            let mut cpu = Cpu::new();
            cpu.regs = Regs {
                b: 1,
                c: 2,
                d: 3,
                e: 4,
                h: 0xC2,
                l: 0x00,
                a: 8,
                pc: START,
                ..Regs::default()
            };
            let want = reg(&cpu, &bus, src);
            cpu.step(&mut bus);
            assert!(!cpu.halted, "op {:02X}", op);
            assert_eq!(reg(&cpu, &bus, dst), want, "op {:02X}", op);
        }
    }
}
