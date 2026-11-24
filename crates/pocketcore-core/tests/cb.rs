mod common;
use common::{run_vectors, vector, Vector, START};
use pocketcore_core::{Cpu, RamBus, FLAG_C, FLAG_H, FLAG_N, FLAG_Z};

fn shifts() -> Vec<Vector> {
    vec![
        vector(
            "rlc b",
            &[0xCB, 0x00],
            2,
            |r| {
                r.b = 0x85;
                r.f = FLAG_Z | FLAG_N | FLAG_H;
            },
            |r| {
                r.b = 0x0B;
                r.f = FLAG_C;
            },
        ),
        vector(
            "rlc zero sets Z",
            &[0xCB, 0x01],
            2,
            |r| r.f = FLAG_N,
            |r| r.f = FLAG_Z,
        ),
        vector(
            "rrc c",
            &[0xCB, 0x09],
            2,
            |r| r.c = 0x01,
            |r| {
                r.c = 0x80;
                r.f = FLAG_C;
            },
        ),
        vector(
            "rl d carry in",
            &[0xCB, 0x12],
            2,
            |r| {
                r.d = 0x80;
                r.f = FLAG_C;
            },
            |r| {
                r.d = 0x01;
                r.f = FLAG_C;
            },
        ),
        vector(
            "rl d carry out only",
            &[0xCB, 0x12],
            2,
            |r| r.d = 0x80,
            |r| {
                r.d = 0;
                r.f = FLAG_Z | FLAG_C;
            },
        ),
        vector(
            "rr e",
            &[0xCB, 0x1B],
            2,
            |r| r.e = 0x01,
            |r| {
                r.e = 0;
                r.f = FLAG_Z | FLAG_C;
            },
        ),
        vector(
            "rr e carry in",
            &[0xCB, 0x1B],
            2,
            |r| {
                r.e = 0x00;
                r.f = FLAG_C;
            },
            |r| {
                r.e = 0x80;
                r.f = 0;
            },
        ),
        vector(
            "sla h",
            &[0xCB, 0x24],
            2,
            |r| r.h = 0xC0,
            |r| {
                r.h = 0x80;
                r.f = FLAG_C;
            },
        ),
        vector(
            "sra l keeps sign",
            &[0xCB, 0x2D],
            2,
            |r| r.l = 0x81,
            |r| {
                r.l = 0xC0;
                r.f = FLAG_C;
            },
        ),
        vector(
            "swap a",
            &[0xCB, 0x37],
            2,
            |r| {
                r.a = 0xF1;
                r.f = FLAG_C | FLAG_N;
            },
            |r| {
                r.a = 0x1F;
                r.f = 0;
            },
        ),
        vector("swap zero", &[0xCB, 0x30], 2, |_| {}, |r| r.f = FLAG_Z),
        vector(
            "srl b",
            &[0xCB, 0x38],
            2,
            |r| r.b = 0x01,
            |r| {
                r.b = 0;
                r.f = FLAG_Z | FLAG_C;
            },
        ),
        vector(
            "srl b clears top bit",
            &[0xCB, 0x38],
            2,
            |r| r.b = 0xFE,
            |r| r.b = 0x7F,
        ),
        vector(
            "rlc (hl)",
            &[0xCB, 0x06],
            4,
            |r| r.set_hl(0xC300),
            |r| r.f = FLAG_C,
        )
        .mem(0xC300, 0x80)
        .writes(0xC300, 0x01),
        vector(
            "rrc (hl)",
            &[0xCB, 0x0E],
            4,
            |r| r.set_hl(0xC301),
            |r| r.f = FLAG_C,
        )
        .mem(0xC301, 0x01)
        .writes(0xC301, 0x80),
        vector(
            "rl (hl)",
            &[0xCB, 0x16],
            4,
            |r| {
                r.set_hl(0xC302);
                r.f = FLAG_C;
            },
            |r| r.f = 0,
        )
        .mem(0xC302, 0x01)
        .writes(0xC302, 0x03),
        vector(
            "rr (hl)",
            &[0xCB, 0x1E],
            4,
            |r| r.set_hl(0xC303),
            |r| r.f = FLAG_C,
        )
        .mem(0xC303, 0x03)
        .writes(0xC303, 0x01),
        vector(
            "sla (hl)",
            &[0xCB, 0x26],
            4,
            |r| r.set_hl(0xC304),
            |r| r.f = FLAG_Z | FLAG_C,
        )
        .mem(0xC304, 0x80)
        .writes(0xC304, 0x00),
        vector(
            "sra (hl)",
            &[0xCB, 0x2E],
            4,
            |r| r.set_hl(0xC305),
            |r| r.f = 0,
        )
        .mem(0xC305, 0x80)
        .writes(0xC305, 0xC0),
        vector(
            "swap (hl)",
            &[0xCB, 0x36],
            4,
            |r| r.set_hl(0xC306),
            |r| r.f = 0,
        )
        .mem(0xC306, 0xAB)
        .writes(0xC306, 0xBA),
        vector(
            "srl (hl)",
            &[0xCB, 0x3E],
            4,
            |r| r.set_hl(0xC307),
            |r| r.f = 0,
        )
        .mem(0xC307, 0xFE)
        .writes(0xC307, 0x7F),
    ]
}

fn bits() -> Vec<Vector> {
    vec![
        vector(
            "bit 7,h set",
            &[0xCB, 0x7C],
            2,
            |r| {
                r.h = 0x80;
                r.f = FLAG_C | FLAG_N;
            },
            |r| r.f = FLAG_H | FLAG_C,
        ),
        vector(
            "bit 0,a clear",
            &[0xCB, 0x47],
            2,
            |r| r.a = 0xFE,
            |r| r.f = FLAG_Z | FLAG_H,
        ),
        vector(
            "bit 3,(hl)",
            &[0xCB, 0x5E],
            3,
            |r| r.set_hl(0xC310),
            |r| r.f = FLAG_H,
        )
        .mem(0xC310, 0x08),
        vector(
            "bit 3,(hl) clear",
            &[0xCB, 0x5E],
            3,
            |r| r.set_hl(0xC311),
            |r| r.f = FLAG_Z | FLAG_H,
        ),
        vector(
            "res 0,b",
            &[0xCB, 0x80],
            2,
            |r| {
                r.b = 0xFF;
                r.f = FLAG_Z | FLAG_C;
            },
            |r| r.b = 0xFE,
        ),
        vector("res 7,c", &[0xCB, 0xB9], 2, |r| r.c = 0xFF, |r| r.c = 0x7F),
        vector("res 3,(hl)", &[0xCB, 0x9E], 4, |r| r.set_hl(0xC312), |_| {})
            .mem(0xC312, 0xFF)
            .writes(0xC312, 0xF7),
        vector(
            "set 7,c",
            &[0xCB, 0xF9],
            2,
            |r| r.f = FLAG_N,
            |r| r.c = 0x80,
        ),
        vector("set 0,a", &[0xCB, 0xC7], 2, |r| r.a = 0x10, |r| r.a = 0x11),
        vector("set 4,(hl)", &[0xCB, 0xE6], 4, |r| r.set_hl(0xC313), |_| {}).writes(0xC313, 0x10),
    ]
}

#[test]
fn shift_vectors() {
    run_vectors(shifts());
}

#[test]
fn bit_vectors() {
    run_vectors(bits());
}

fn run_cb(op: u8, target: u8, value: u8, flags: u8) -> (Cpu, RamBus, u32) {
    let mut bus = RamBus::new();
    bus.load(START, &[0xCB, op]);
    bus.mem[0xC400] = value;
    let mut cpu = Cpu::new();
    cpu.regs.pc = START;
    cpu.regs.set_hl(0xC400);
    cpu.regs.f = flags;
    match target {
        0 => cpu.regs.b = value,
        1 => cpu.regs.c = value,
        2 => cpu.regs.d = value,
        3 => cpu.regs.e = value,
        4 => {
            cpu.regs.h = value;
            bus.mem[0xC400] = 0;
        }
        5 => cpu.regs.l = value,
        7 => cpu.regs.a = value,
        _ => {}
    }
    let used = cpu.step(&mut bus);
    (cpu, bus, used)
}

fn target_value(cpu: &Cpu, bus: &RamBus, target: u8) -> u8 {
    let r = &cpu.regs;
    [r.b, r.c, r.d, r.e, r.h, r.l, bus.mem[0xC400], r.a][target as usize]
}

#[test]
fn bit_res_set_work_on_every_target_and_bit() {
    for target in [0u8, 1, 2, 3, 5, 6, 7] {
        for bit in 0..8u8 {
            for value in [0x00u8, 0xFF, 0xA5, 0x5A] {
                let mask = 1 << bit;
                let (cpu, bus, used) = run_cb(0x40 | (bit << 3) | target, target, value, FLAG_C);
                let zero = value & mask == 0;
                let flags = (zero as u8 * FLAG_Z) | FLAG_H | FLAG_C;
                assert_eq!(cpu.regs.f, flags, "bit {bit} t{target} v{value:02X}");
                assert_eq!(used, if target == 6 { 3 } else { 2 });
                assert_eq!(target_value(&cpu, &bus, target), value);

                let (cpu, bus, used) = run_cb(0x80 | (bit << 3) | target, target, value, 0xF0);
                assert_eq!(target_value(&cpu, &bus, target), value & !mask);
                assert_eq!(cpu.regs.f, 0xF0);
                assert_eq!(used, if target == 6 { 4 } else { 2 });

                let (cpu, bus, used) = run_cb(0xC0 | (bit << 3) | target, target, value, 0x00);
                assert_eq!(target_value(&cpu, &bus, target), value | mask);
                assert_eq!(cpu.regs.f, 0x00);
                assert_eq!(used, if target == 6 { 4 } else { 2 });
            }
        }
    }
}

#[test]
fn shift_cycles_and_swap_round_trip() {
    for target in [0u8, 1, 2, 3, 5, 6, 7] {
        for kind in 0..8u8 {
            let (_, _, used) = run_cb((kind << 3) | target, target, 0x5A, 0);
            assert_eq!(used, if target == 6 { 4 } else { 2 });
        }
        for value in 0..=255u8 {
            let (cpu, bus, _) = run_cb(0x30 | target, target, value, 0);
            let swapped = target_value(&cpu, &bus, target);
            assert_eq!(swapped, value.rotate_left(4));
        }
    }
}

#[test]
fn shifts_match_bit_model_for_all_values() {
    for value in 0..=255u8 {
        for carry in [false, true] {
            let c = carry as u8;
            let flags = if carry { FLAG_C } else { 0 };
            let cases = [
                (0u8, value.rotate_left(1), value >> 7),
                (1, value.rotate_right(1), value & 1),
                (2, (value << 1) | c, value >> 7),
                (3, (value >> 1) | (c << 7), value & 1),
                (4, value << 1, value >> 7),
                (5, ((value as i8) >> 1) as u8, value & 1),
                (7, value >> 1, value & 1),
            ];
            for (kind, res, out) in cases {
                let (cpu, _, _) = run_cb(kind << 3, 0, value, flags);
                let want = ((res == 0) as u8 * FLAG_Z) | (out * FLAG_C);
                assert_eq!(
                    (cpu.regs.b, cpu.regs.f),
                    (res, want),
                    "k{kind} v{value:02X}"
                );
            }
        }
    }
}
