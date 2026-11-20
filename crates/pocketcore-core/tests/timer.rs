use pocketcore_core::{Bus, SysBus, Timer};

const DIV: u16 = 0xFF04;
const TIMA: u16 = 0xFF05;
const TMA: u16 = 0xFF06;
const TAC: u16 = 0xFF07;

fn ticks(bus: &mut SysBus, n: u32) {
    for _ in 0..n {
        bus.idle();
    }
}

#[test]
fn div_counts_every_64_m_cycles() {
    let mut bus = SysBus::new();
    ticks(&mut bus, 63);
    assert_eq!(bus.read(DIV), 0);
    bus.idle();
    assert_eq!(bus.read(DIV), 1);
}

#[test]
fn div_write_resets() {
    let mut bus = SysBus::new();
    ticks(&mut bus, 200);
    bus.write(DIV, 0x55);
    assert_eq!(bus.read(DIV), 0);
}

#[test]
fn tima_rates_by_tac() {
    for (tac, m_cycles) in [(4u8, 256u32), (5, 4), (6, 16), (7, 64)] {
        let mut t = Timer::new();
        t.write(TAC, tac);
        for _ in 0..m_cycles - 1 {
            t.tick();
        }
        assert_eq!(t.read(TIMA), 0, "tac {tac}");
        t.tick();
        assert_eq!(t.read(TIMA), 1, "tac {tac}");
    }
}

#[test]
fn disabled_timer_does_not_count() {
    let mut bus = SysBus::new();
    bus.write(TAC, 0x01);
    ticks(&mut bus, 1000);
    assert_eq!(bus.read(TIMA), 0);
}

#[test]
fn tac_reads_with_upper_bits_set() {
    let mut bus = SysBus::new();
    bus.write(TAC, 0x05);
    assert_eq!(bus.read(TAC), 0xFD);
}

#[test]
fn div_write_can_cause_a_falling_edge() {
    let mut t = Timer::new();
    t.write(TAC, 0x05);
    for _ in 0..2 {
        t.tick();
    }
    assert_eq!(t.read(TIMA), 0);
    t.write(DIV, 0);
    assert_eq!(t.read(TIMA), 1);
}

#[test]
fn tac_disable_can_cause_a_falling_edge() {
    let mut t = Timer::new();
    t.write(TAC, 0x05);
    for _ in 0..2 {
        t.tick();
    }
    t.write(TAC, 0x01);
    assert_eq!(t.read(TIMA), 1);
}

#[test]
fn tac_switch_to_lower_bit_can_cause_a_falling_edge() {
    let mut t = Timer::new();
    t.write(TAC, 0x07);
    for _ in 0..32 {
        t.tick();
    }
    t.write(TAC, 0x05);
    assert_eq!(t.read(TIMA), 1);
}

#[test]
fn overflow_reads_zero_then_reloads_one_cycle_later() {
    let mut t = Timer::new();
    t.write(TAC, 0x05);
    t.write(TMA, 0x23);
    t.write(TIMA, 0xFF);
    let mut irq = false;
    for _ in 0..4 {
        irq |= t.tick();
    }
    assert_eq!(t.read(TIMA), 0);
    assert!(!irq);
    assert!(t.tick());
    assert_eq!(t.read(TIMA), 0x23);
}

#[test]
fn write_to_tima_during_delay_cancels_reload() {
    let mut t = Timer::new();
    t.write(TAC, 0x05);
    t.write(TMA, 0x23);
    t.write(TIMA, 0xFF);
    for _ in 0..4 {
        t.tick();
    }
    t.write(TIMA, 0x10);
    assert!(!t.tick());
    assert_eq!(t.read(TIMA), 0x10);
}

fn lcg(s: &mut u32) -> u32 {
    *s = s.wrapping_mul(1664525).wrapping_add(1013904223);
    *s >> 16
}

fn naive_signal(counter: u16, tac: u8) -> bool {
    let bit = [9, 3, 5, 7][(tac & 3) as usize];
    tac & 4 != 0 && (counter >> bit) & 1 == 1
}

fn model_edge(m: &mut Model, old: bool) {
    if old && !naive_signal(m.counter, m.tac) {
        let (v, over) = m.tima.overflowing_add(1);
        m.tima = v;
        m.reload = over;
    }
}

#[derive(Default)]
struct Model {
    counter: u16,
    tac: u8,
    tima: u8,
    tma: u8,
    reload: bool,
    loading: bool,
}

#[test]
fn falling_edge_matches_a_bit_level_model() {
    for seed in 1..20u32 {
        let mut s = seed;
        let mut t = Timer::new();
        let mut m = Model::default();
        for _ in 0..4000 {
            let r = lcg(&mut s);
            if r.is_multiple_of(50) {
                let old = naive_signal(m.counter, m.tac);
                m.counter = 0;
                model_edge(&mut m, old);
                t.write(DIV, 0);
            } else if r % 50 == 1 {
                let old = naive_signal(m.counter, m.tac);
                m.tac = (lcg(&mut s) & 7) as u8;
                model_edge(&mut m, old);
                t.write(TAC, m.tac);
            } else if r % 50 == 2 {
                let v = (lcg(&mut s) & 0xFF) as u8;
                m.tma = v;
                if m.loading {
                    m.tima = v;
                }
                t.write(TMA, v);
            }
            let irq = t.tick();
            let mut want_irq = false;
            m.loading = false;
            if m.reload {
                m.reload = false;
                m.loading = true;
                m.tima = m.tma;
                want_irq = true;
            }
            for _ in 0..4 {
                let old = naive_signal(m.counter, m.tac);
                m.counter = m.counter.wrapping_add(1);
                model_edge(&mut m, old);
            }
            assert_eq!(irq, want_irq, "seed {seed} irq");
            assert_eq!(t.read(TIMA), m.tima, "seed {seed} tima");
            assert_eq!(t.read(DIV), (m.counter >> 8) as u8);
        }
    }
}

fn into_reload_cycle(t: &mut Timer) {
    t.write(TAC, 0x05);
    t.write(TMA, 0x23);
    t.write(TIMA, 0xFF);
    for _ in 0..4 {
        t.tick();
    }
    assert!(t.tick());
}

#[test]
fn tima_write_during_reload_cycle_is_ignored() {
    let mut t = Timer::new();
    into_reload_cycle(&mut t);
    t.write(TIMA, 0x10);
    assert_eq!(t.read(TIMA), 0x23);
    t.tick();
    assert_eq!(t.read(TIMA), 0x23);
}

#[test]
fn tma_write_during_reload_cycle_goes_to_tima() {
    let mut t = Timer::new();
    into_reload_cycle(&mut t);
    t.write(TMA, 0x77);
    assert_eq!(t.read(TIMA), 0x77);
    assert_eq!(t.read(TMA), 0x77);
}

#[test]
fn writes_after_reload_cycle_act_normally() {
    let mut t = Timer::new();
    into_reload_cycle(&mut t);
    t.tick();
    t.write(TIMA, 0x10);
    assert_eq!(t.read(TIMA), 0x10);
    t.write(TMA, 0x55);
    assert_eq!(t.read(TIMA), 0x10);
}
