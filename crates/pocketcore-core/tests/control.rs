mod common;
use common::{run_vectors, vector, Vector};
use pocketcore_core::{FLAG_C, FLAG_H, FLAG_N, FLAG_Z};

fn jumps() -> Vec<Vector> {
    vec![
        vector("jp nn", &[0xC3, 0x34, 0x12], 4, |_| {}, |r| r.pc = 0x1234),
        vector("jp hl", &[0xE9], 1, |r| r.set_hl(0x4000), |r| r.pc = 0x4000),
        vector(
            "jp nz taken",
            &[0xC2, 0x00, 0x20],
            4,
            |_| {},
            |r| r.pc = 0x2000,
        ),
        vector(
            "jp nz not taken",
            &[0xC2, 0x00, 0x20],
            3,
            |r| r.f = FLAG_Z,
            |_| {},
        ),
        vector(
            "jp z taken",
            &[0xCA, 0x00, 0x20],
            4,
            |r| r.f = FLAG_Z,
            |r| r.pc = 0x2000,
        ),
        vector("jp z not taken", &[0xCA, 0x00, 0x20], 3, |_| {}, |_| {}),
        vector(
            "jp nc taken",
            &[0xD2, 0x00, 0x20],
            4,
            |_| {},
            |r| r.pc = 0x2000,
        ),
        vector(
            "jp nc not taken",
            &[0xD2, 0x00, 0x20],
            3,
            |r| r.f = FLAG_C,
            |_| {},
        ),
        vector(
            "jp c taken",
            &[0xDA, 0x00, 0x20],
            4,
            |r| r.f = FLAG_C,
            |r| r.pc = 0x2000,
        ),
        vector("jp c not taken", &[0xDA, 0x00, 0x20], 3, |_| {}, |_| {}),
        vector("jr forward", &[0x18, 0x05], 3, |_| {}, |r| r.pc = 0x0107),
        vector("jr back", &[0x18, 0xFE], 3, |_| {}, |r| r.pc = 0x0100),
        vector("jr nz taken", &[0x20, 0x10], 3, |_| {}, |r| r.pc = 0x0112),
        vector(
            "jr nz not taken",
            &[0x20, 0x10],
            2,
            |r| r.f = FLAG_Z,
            |_| {},
        ),
        vector(
            "jr z taken",
            &[0x28, 0x10],
            3,
            |r| r.f = FLAG_Z,
            |r| r.pc = 0x0112,
        ),
        vector("jr z not taken", &[0x28, 0x10], 2, |_| {}, |_| {}),
        vector("jr nc taken", &[0x30, 0xF0], 3, |_| {}, |r| r.pc = 0x00F2),
        vector(
            "jr nc not taken",
            &[0x30, 0x10],
            2,
            |r| r.f = FLAG_C,
            |_| {},
        ),
        vector(
            "jr c taken",
            &[0x38, 0x01],
            3,
            |r| r.f = FLAG_C,
            |r| r.pc = 0x0103,
        ),
        vector("jr c not taken", &[0x38, 0x01], 2, |_| {}, |_| {}),
    ]
}

fn calls() -> Vec<Vector> {
    vec![
        vector(
            "call nn",
            &[0xCD, 0x00, 0x30],
            6,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x3000;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x03),
        vector(
            "call nz taken",
            &[0xC4, 0x00, 0x30],
            6,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x3000;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x03),
        vector(
            "call nz not taken",
            &[0xC4, 0x00, 0x30],
            3,
            |r| {
                r.sp = 0xD000;
                r.f = FLAG_Z;
            },
            |_| {},
        ),
        vector(
            "call z taken",
            &[0xCC, 0x00, 0x30],
            6,
            |r| {
                r.sp = 0xD000;
                r.f = FLAG_Z;
            },
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x3000;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x03),
        vector(
            "call z not taken",
            &[0xCC, 0x00, 0x30],
            3,
            |r| r.sp = 0xD000,
            |_| {},
        ),
        vector(
            "call nc taken",
            &[0xD4, 0x00, 0x30],
            6,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x3000;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x03),
        vector(
            "call nc not taken",
            &[0xD4, 0x00, 0x30],
            3,
            |r| {
                r.sp = 0xD000;
                r.f = FLAG_C;
            },
            |_| {},
        ),
        vector(
            "call c taken",
            &[0xDC, 0x00, 0x30],
            6,
            |r| {
                r.sp = 0xD000;
                r.f = FLAG_C;
            },
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x3000;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x03),
        vector(
            "call c not taken",
            &[0xDC, 0x00, 0x30],
            3,
            |r| r.sp = 0xD000,
            |_| {},
        ),
        vector(
            "ret",
            &[0xC9],
            4,
            |r| r.sp = 0xCFFE,
            |r| {
                r.sp = 0xD000;
                r.pc = 0x1234;
            },
        )
        .mem(0xCFFE, 0x34)
        .mem(0xCFFF, 0x12),
        vector(
            "reti",
            &[0xD9],
            4,
            |r| r.sp = 0xCFFE,
            |r| {
                r.sp = 0xD000;
                r.pc = 0x1234;
            },
        )
        .mem(0xCFFE, 0x34)
        .mem(0xCFFF, 0x12),
        vector(
            "ret nz taken",
            &[0xC0],
            5,
            |r| r.sp = 0xCFFE,
            |r| {
                r.sp = 0xD000;
                r.pc = 0x1234;
            },
        )
        .mem(0xCFFE, 0x34)
        .mem(0xCFFF, 0x12),
        vector(
            "ret nz not taken",
            &[0xC0],
            2,
            |r| {
                r.sp = 0xCFFE;
                r.f = FLAG_Z;
            },
            |_| {},
        ),
        vector(
            "ret z taken",
            &[0xC8],
            5,
            |r| {
                r.sp = 0xCFFE;
                r.f = FLAG_Z;
            },
            |r| {
                r.sp = 0xD000;
                r.pc = 0x1234;
            },
        )
        .mem(0xCFFE, 0x34)
        .mem(0xCFFF, 0x12),
        vector("ret z not taken", &[0xC8], 2, |r| r.sp = 0xCFFE, |_| {}),
        vector(
            "ret nc taken",
            &[0xD0],
            5,
            |r| r.sp = 0xCFFE,
            |r| {
                r.sp = 0xD000;
                r.pc = 0x1234;
            },
        )
        .mem(0xCFFE, 0x34)
        .mem(0xCFFF, 0x12),
        vector(
            "ret nc not taken",
            &[0xD0],
            2,
            |r| {
                r.sp = 0xCFFE;
                r.f = FLAG_C;
            },
            |_| {},
        ),
        vector(
            "ret c taken",
            &[0xD8],
            5,
            |r| {
                r.sp = 0xCFFE;
                r.f = FLAG_C;
            },
            |r| {
                r.sp = 0xD000;
                r.pc = 0x1234;
            },
        )
        .mem(0xCFFE, 0x34)
        .mem(0xCFFF, 0x12),
        vector("ret c not taken", &[0xD8], 2, |r| r.sp = 0xCFFE, |_| {}),
        vector(
            "rst 00",
            &[0xC7],
            4,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x00;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x01),
        vector(
            "rst 08",
            &[0xCF],
            4,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x08;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x01),
        vector(
            "rst 10",
            &[0xD7],
            4,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x10;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x01),
        vector(
            "rst 18",
            &[0xDF],
            4,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x18;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x01),
        vector(
            "rst 20",
            &[0xE7],
            4,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x20;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x01),
        vector(
            "rst 28",
            &[0xEF],
            4,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x28;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x01),
        vector(
            "rst 30",
            &[0xF7],
            4,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x30;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x01),
        vector(
            "rst 38",
            &[0xFF],
            4,
            |r| r.sp = 0xD000,
            |r| {
                r.sp = 0xCFFE;
                r.pc = 0x38;
            },
        )
        .writes(0xCFFF, 0x01)
        .writes(0xCFFE, 0x01),
    ]
}

fn stack() -> Vec<Vector> {
    vec![
        vector(
            "push bc",
            &[0xC5],
            4,
            |r| {
                r.sp = 0xD000;
                r.set_bc(0x1234);
            },
            |r| r.sp = 0xCFFE,
        )
        .writes(0xCFFF, 0x12)
        .writes(0xCFFE, 0x34),
        vector(
            "push de",
            &[0xD5],
            4,
            |r| {
                r.sp = 0xD000;
                r.set_de(0xABCD);
            },
            |r| r.sp = 0xCFFE,
        )
        .writes(0xCFFF, 0xAB)
        .writes(0xCFFE, 0xCD),
        vector(
            "push hl",
            &[0xE5],
            4,
            |r| {
                r.sp = 0xD000;
                r.set_hl(0x5566);
            },
            |r| r.sp = 0xCFFE,
        )
        .writes(0xCFFF, 0x55)
        .writes(0xCFFE, 0x66),
        vector(
            "push af",
            &[0xF5],
            4,
            |r| {
                r.sp = 0xD000;
                r.a = 0x77;
                r.f = FLAG_Z | FLAG_C;
            },
            |r| r.sp = 0xCFFE,
        )
        .writes(0xCFFF, 0x77)
        .writes(0xCFFE, 0x90),
        vector(
            "pop bc",
            &[0xC1],
            3,
            |r| r.sp = 0xCFFE,
            |r| {
                r.sp = 0xD000;
                r.set_bc(0x1234);
            },
        )
        .mem(0xCFFE, 0x34)
        .mem(0xCFFF, 0x12),
        vector(
            "pop de",
            &[0xD1],
            3,
            |r| r.sp = 0xCFFE,
            |r| {
                r.sp = 0xD000;
                r.set_de(0xABCD);
            },
        )
        .mem(0xCFFE, 0xCD)
        .mem(0xCFFF, 0xAB),
        vector(
            "pop hl",
            &[0xE1],
            3,
            |r| r.sp = 0xCFFE,
            |r| {
                r.sp = 0xD000;
                r.set_hl(0x5566);
            },
        )
        .mem(0xCFFE, 0x66)
        .mem(0xCFFF, 0x55),
        vector(
            "pop af masks low flag bits",
            &[0xF1],
            3,
            |r| r.sp = 0xCFFE,
            |r| {
                r.sp = 0xD000;
                r.a = 0x77;
                r.f = FLAG_N | FLAG_H;
            },
        )
        .mem(0xCFFE, 0x6F)
        .mem(0xCFFF, 0x77),
        vector(
            "push wraps sp",
            &[0xC5],
            4,
            |r| {
                r.sp = 0x0001;
                r.set_bc(0xBEEF);
            },
            |r| r.sp = 0xFFFF,
        )
        .writes(0x0000, 0xBE)
        .writes(0xFFFF, 0xEF),
    ]
}

#[test]
fn jump_vectors() {
    run_vectors(jumps());
}

#[test]
fn call_and_return_vectors() {
    run_vectors(calls());
}

#[test]
fn stack_vectors() {
    run_vectors(stack());
}
