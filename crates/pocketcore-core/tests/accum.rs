mod common;
use common::{run_vectors, vector, Vector};
use pocketcore_core::{FLAG_C, FLAG_H, FLAG_N, FLAG_Z};

fn rotates() -> Vec<Vector> {
    vec![
        vector(
            "rlca",
            &[0x07],
            1,
            |r| {
                r.a = 0x85;
                r.f = FLAG_Z | FLAG_N | FLAG_H;
            },
            |r| {
                r.a = 0x0B;
                r.f = FLAG_C;
            },
        ),
        vector("rlca zero result keeps Z clear", &[0x07], 1, |_| {}, |_| {}),
        vector(
            "rrca",
            &[0x0F],
            1,
            |r| {
                r.a = 0x01;
                r.f = FLAG_Z;
            },
            |r| {
                r.a = 0x80;
                r.f = FLAG_C;
            },
        ),
        vector(
            "rla",
            &[0x17],
            1,
            |r| {
                r.a = 0x80;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0x01;
                r.f = FLAG_C;
            },
        ),
        vector(
            "rla clears flags",
            &[0x17],
            1,
            |r| r.f = FLAG_Z | FLAG_N | FLAG_H,
            |r| r.f = 0,
        ),
        vector(
            "rra",
            &[0x1F],
            1,
            |r| r.a = 0x01,
            |r| {
                r.a = 0;
                r.f = FLAG_C;
            },
        ),
        vector(
            "rra carry in",
            &[0x1F],
            1,
            |r| {
                r.a = 0x02;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0x81;
                r.f = 0;
            },
        ),
    ]
}

fn daa() -> Vec<Vector> {
    vec![
        vector("daa low nibble", &[0x27], 1, |r| r.a = 0x0A, |r| r.a = 0x10),
        vector(
            "daa wraps to zero",
            &[0x27],
            1,
            |r| r.a = 0x9A,
            |r| {
                r.a = 0;
                r.f = FLAG_Z | FLAG_C;
            },
        ),
        vector(
            "daa half carry",
            &[0x27],
            1,
            |r| {
                r.a = 0x15;
                r.f = FLAG_H;
            },
            |r| {
                r.a = 0x1B;
                r.f = 0;
            },
        ),
        vector("daa no change", &[0x27], 1, |r| r.a = 0x99, |_| {}),
        vector("daa zero", &[0x27], 1, |_| {}, |r| r.f = FLAG_Z),
        vector(
            "daa carry in",
            &[0x27],
            1,
            |r| {
                r.a = 0x05;
                r.f = FLAG_C;
            },
            |r| {
                r.a = 0x65;
                r.f = FLAG_C;
            },
        ),
        vector(
            "daa after sub half",
            &[0x27],
            1,
            |r| {
                r.a = 0x10;
                r.f = FLAG_N | FLAG_H;
            },
            |r| {
                r.a = 0x0A;
                r.f = FLAG_N;
            },
        ),
        vector(
            "daa after sub carry",
            &[0x27],
            1,
            |r| {
                r.a = 0x00;
                r.f = FLAG_N | FLAG_C;
            },
            |r| {
                r.a = 0xA0;
                r.f = FLAG_N | FLAG_C;
            },
        ),
        vector(
            "daa after sub both",
            &[0x27],
            1,
            |r| {
                r.a = 0x66;
                r.f = FLAG_N | FLAG_H | FLAG_C;
            },
            |r| {
                r.a = 0;
                r.f = FLAG_Z | FLAG_N | FLAG_C;
            },
        ),
        vector(
            "daa after sub ignores big A without carry",
            &[0x27],
            1,
            |r| {
                r.a = 0xFF;
                r.f = FLAG_N;
            },
            |r| {
                r.a = 0xFF;
                r.f = FLAG_N;
            },
        ),
        vector(
            "daa table 9F with half carry",
            &[0x27],
            1,
            |r| {
                r.a = 0x9F;
                r.f = FLAG_H;
            },
            |r| {
                r.a = 0x05;
                r.f = FLAG_C;
            },
        ),
        vector(
            "daa table A0",
            &[0x27],
            1,
            |r| r.a = 0xA0,
            |r| {
                r.a = 0;
                r.f = FLAG_Z | FLAG_C;
            },
        ),
        vector("daa table 7A", &[0x27], 1, |r| r.a = 0x7A, |r| r.a = 0x80),
        vector(
            "daa table FA",
            &[0x27],
            1,
            |r| r.a = 0xFA,
            |r| {
                r.a = 0x60;
                r.f = FLAG_C;
            },
        ),
        vector(
            "daa table sub 00 with both",
            &[0x27],
            1,
            |r| {
                r.a = 0x00;
                r.f = FLAG_N | FLAG_H | FLAG_C;
            },
            |r| {
                r.a = 0x9A;
                r.f = FLAG_N | FLAG_C;
            },
        ),
    ]
}

#[test]
fn rotate_vectors() {
    run_vectors(rotates());
}

#[test]
fn daa_vectors() {
    run_vectors(daa());
}

fn daa_reference(a: u8, n: bool, h: bool, c: bool) -> (u8, bool) {
    let mut adj = 0u8;
    let mut carry = c;
    if h || (!n && a & 0xF > 9) {
        adj |= 0x06;
    }
    if c || (!n && a > 0x99) {
        adj |= 0x60;
        carry = true;
    }
    let res = if n {
        a.wrapping_sub(adj)
    } else {
        a.wrapping_add(adj)
    };
    (res, carry)
}

#[test]
fn daa_matches_reference_for_all_inputs() {
    for a in 0..=255u8 {
        for flags in 0..8u8 {
            let n = flags & 1 != 0;
            let h = flags & 2 != 0;
            let c = flags & 4 != 0;
            let mut bus = pocketcore_core::RamBus::new();
            bus.load(0x100, &[0x27]);
            let mut cpu = pocketcore_core::Cpu::new();
            cpu.regs.pc = 0x100;
            cpu.regs.a = a;
            cpu.regs.f = (n as u8 * FLAG_N) | (h as u8 * FLAG_H) | (c as u8 * FLAG_C);
            cpu.step(&mut bus);
            let (res, carry) = daa_reference(a, n, h, c);
            let want = ((res == 0) as u8 * FLAG_Z) | (n as u8 * FLAG_N) | (carry as u8 * FLAG_C);
            assert_eq!(
                (cpu.regs.a, cpu.regs.f),
                (res, want),
                "a={a:02X} n={n} h={h} c={c}"
            );
        }
    }
}
