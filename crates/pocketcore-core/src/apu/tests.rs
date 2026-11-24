use super::noise::Noise;
use super::parts::{Envelope, Length};
use super::square::Square;
use super::*;
use proptest::prelude::*;

fn fall(a: &mut Apu) {
    a.tick(true);
    a.tick(false);
}

fn on() -> Apu {
    let mut a = Apu::new();
    a.write(0xFF26, 0x80);
    a
}

#[test]
fn duty_patterns_follow_the_four_tables() {
    let want = [
        [0, 0, 0, 0, 0, 0, 0, 1],
        [1, 0, 0, 0, 0, 0, 0, 1],
        [1, 0, 0, 0, 0, 1, 1, 1],
        [0, 1, 1, 1, 1, 1, 1, 0],
    ];
    for (duty, row) in want.iter().enumerate() {
        let mut s = Square::new(false);
        s.duty = duty as u8;
        s.freq = 2047;
        s.env.set(0x10);
        s.trigger();
        let mut got = Vec::new();
        for _ in 0..8 {
            got.push(s.out());
            for _ in 0..4 {
                s.tick();
            }
        }
        assert_eq!(&got, row);
    }
}

#[test]
fn duty_high_steps_are_1_2_4_and_6_of_8() {
    let mut highs = Vec::new();
    for duty in 0..4 {
        let mut s = Square::new(false);
        s.duty = duty;
        s.freq = 2047;
        s.env.set(0x10);
        s.trigger();
        let mut n = 0;
        for _ in 0..8 {
            n += s.out() as u32;
            for _ in 0..4 {
                s.tick();
            }
        }
        highs.push(n);
    }
    assert_eq!(highs, vec![1, 2, 4, 6]);
}

#[test]
fn square_period_is_4_t_cycles_per_step_at_2047_and_8192_at_0() {
    let mut s = Square::new(false);
    s.duty = 3;
    s.freq = 0;
    s.env.set(0x10);
    s.trigger();
    for _ in 0..8191 {
        s.tick();
    }
    assert_eq!(s.out(), 0);
    s.tick();
    assert_eq!(s.out(), 1);
}

#[test]
fn length_counter_expires_on_the_third_sequencer_step() {
    let mut a = on();
    a.write(0xFF17, 0xF0);
    a.write(0xFF16, 0x3E);
    a.write(0xFF19, 0xC0);
    assert_eq!(a.read(0xFF26), 0xF2);
    fall(&mut a);
    fall(&mut a);
    assert_eq!(a.read(0xFF26), 0xF2);
    fall(&mut a);
    assert_eq!(a.read(0xFF26), 0xF0);
}

#[test]
fn length_does_nothing_when_not_enabled() {
    let mut a = on();
    a.write(0xFF17, 0xF0);
    a.write(0xFF16, 0x3E);
    a.write(0xFF19, 0x80);
    for _ in 0..8 {
        fall(&mut a);
    }
    assert_eq!(a.read(0xFF26), 0xF2);
}

#[test]
fn length_unit_counts_down_and_reports_zero_once() {
    let mut l = Length {
        counter: 2,
        enabled: true,
    };
    assert!(!l.clock());
    assert!(l.clock());
    assert!(!l.clock());
    assert_eq!(l.counter, 0);
    l.trigger(64);
    assert_eq!(l.counter, 64);
    l.trigger(256);
    assert_eq!(l.counter, 64);
}

#[test]
fn wave_length_register_counts_from_256() {
    let mut a = on();
    a.write(0xFF1A, 0x80);
    a.write(0xFF1B, 0xFF);
    a.write(0xFF1E, 0xC0);
    assert_eq!(a.read(0xFF26) & 4, 4);
    fall(&mut a);
    assert_eq!(a.read(0xFF26) & 4, 0);
}

#[test]
fn retrigger_after_expiry_reloads_the_full_count() {
    let mut a = on();
    a.write(0xFF21, 0xF0);
    a.write(0xFF20, 0x3F);
    a.write(0xFF23, 0xC0);
    fall(&mut a);
    assert_eq!(a.read(0xFF26) & 8, 0);
    a.write(0xFF23, 0xC0);
    assert_eq!(a.read(0xFF26) & 8, 8);
    for _ in 0..7 {
        fall(&mut a);
    }
    assert_eq!(a.read(0xFF26) & 8, 8);
}

#[test]
fn envelope_down_steps_one_per_period() {
    let mut e = Envelope::default();
    e.set(0xF2);
    e.trigger();
    let mut seen = Vec::new();
    for _ in 0..6 {
        e.clock();
        seen.push(e.volume);
    }
    assert_eq!(seen, vec![15, 14, 14, 13, 13, 12]);
}

#[test]
fn envelope_up_steps_and_stops_at_15() {
    let mut e = Envelope::default();
    e.set(0xE9);
    e.trigger();
    let mut seen = Vec::new();
    for _ in 0..3 {
        e.clock();
        seen.push(e.volume);
    }
    assert_eq!(seen, vec![15, 15, 15]);
    e.set(0x39);
    e.trigger();
    e.clock();
    e.clock();
    assert_eq!(e.volume, 5);
}

#[test]
fn envelope_down_stops_at_0_and_period_0_holds() {
    let mut e = Envelope::default();
    e.set(0x11);
    e.trigger();
    e.clock();
    e.clock();
    e.clock();
    assert_eq!(e.volume, 0);
    e.set(0x80);
    e.trigger();
    for _ in 0..20 {
        e.clock();
    }
    assert_eq!(e.volume, 8);
}

#[test]
fn envelope_runs_on_sequencer_step_7_only() {
    let mut a = on();
    a.write(0xFF25, 0x11);
    a.write(0xFF24, 0x77);
    a.write(0xFF11, 0x80);
    a.write(0xFF12, 0xF1);
    a.write(0xFF14, 0x80);
    assert_eq!(a.mix(), (7680, 7680));
    for _ in 0..7 {
        fall(&mut a);
    }
    assert_eq!(a.mix(), (7680, 7680));
    fall(&mut a);
    assert_eq!(a.mix(), (7168, 7168));
}

#[test]
fn sweep_overflow_at_trigger_disables_the_channel() {
    let mut a = on();
    a.write(0xFF12, 0xF0);
    a.write(0xFF10, 0x11);
    a.write(0xFF13, 0x78);
    a.write(0xFF14, 0x85);
    assert_eq!(a.read(0xFF26) & 1, 0);
}

#[test]
fn sweep_overflow_on_a_clock_disables_the_channel() {
    let mut a = on();
    a.write(0xFF12, 0xF0);
    a.write(0xFF10, 0x11);
    a.write(0xFF13, 0x00);
    a.write(0xFF14, 0x84);
    assert_eq!(a.read(0xFF26) & 1, 1);
    fall(&mut a);
    fall(&mut a);
    assert_eq!(a.read(0xFF26) & 1, 1);
    fall(&mut a);
    assert_eq!(a.read(0xFF26) & 1, 0);
}

#[test]
fn sweep_updates_the_frequency_up_and_down() {
    let mut s = Square::new(true);
    s.env.set(0xF0);
    s.freq = 1024;
    s.sweep_period = 1;
    s.sweep_shift = 1;
    s.trigger();
    s.clock_sweep();
    assert_eq!(s.freq, 1536);
    let mut d = Square::new(true);
    d.env.set(0xF0);
    d.freq = 1024;
    d.sweep_period = 2;
    d.sweep_shift = 2;
    d.sweep_negate = true;
    d.trigger();
    d.clock_sweep();
    assert_eq!(d.freq, 1024);
    d.clock_sweep();
    assert_eq!(d.freq, 768);
    assert!(d.on);
}

#[test]
fn sweep_with_period_0_and_shift_0_never_changes_the_frequency() {
    let mut s = Square::new(true);
    s.env.set(0xF0);
    s.freq = 1000;
    s.trigger();
    for _ in 0..30 {
        s.clock_sweep();
    }
    assert_eq!(s.freq, 1000);
    assert!(s.on);
}

#[test]
fn channel_two_has_no_sweep() {
    let mut s = Square::new(false);
    s.env.set(0xF0);
    s.freq = 2000;
    s.sweep_period = 1;
    s.sweep_shift = 1;
    s.trigger();
    s.clock_sweep();
    assert!(s.on);
    assert_eq!(s.freq, 2000);
}

#[test]
fn lfsr_seven_bit_mode_sequence() {
    let mut n = Noise::default();
    n.narrow = true;
    n.env.set(0xF0);
    n.trigger();
    assert_eq!(n.lfsr, 0x7FFF);
    let mut seen = Vec::new();
    for _ in 0..8 {
        n.clock_lfsr();
        seen.push(n.lfsr);
    }
    assert_eq!(
        seen,
        vec![0x3FBF, 0x1F9F, 0x0F8F, 0x0787, 0x0383, 0x0181, 0x40C0, 0x2020]
    );
}

#[test]
fn lfsr_seven_bit_mode_repeats_after_127_clocks() {
    let mut n = Noise::default();
    n.narrow = true;
    let mut first = 0;
    for i in 1..=300 {
        n.clock_lfsr();
        if n.lfsr & 0x7F == 0x7F {
            first = i;
            break;
        }
    }
    assert_eq!(first, 127);
}

#[test]
fn lfsr_fifteen_bit_mode_shifts_in_ones_first() {
    let mut n = Noise::default();
    let mut seen = Vec::new();
    for _ in 0..4 {
        n.clock_lfsr();
        seen.push(n.lfsr);
    }
    assert_eq!(seen, vec![0x3FFF, 0x1FFF, 0x0FFF, 0x07FF]);
}

#[test]
fn noise_output_is_inverted_bit_zero() {
    let mut n = Noise::default();
    n.env.set(0xA0);
    n.trigger();
    assert_eq!(n.out(), 0);
    n.lfsr = 0x7FFE;
    assert_eq!(n.out(), 10);
}

#[test]
fn noise_timer_uses_divisor_shifted_left() {
    let mut n = Noise::default();
    n.env.set(0xF0);
    n.divisor = 2;
    n.shift = 1;
    n.trigger();
    for _ in 0..63 {
        n.tick();
    }
    assert_eq!(n.lfsr, 0x7FFF);
    n.tick();
    assert_eq!(n.lfsr, 0x3FFF);
}

#[test]
fn noise_shift_14_and_15_never_clock() {
    let mut n = Noise::default();
    n.env.set(0xF0);
    n.shift = 14;
    n.trigger();
    for _ in 0..200_000 {
        n.tick();
    }
    assert_eq!(n.lfsr, 0x7FFF);
}

#[test]
fn wave_nibbles_and_volume_codes() {
    let mut a = on();
    a.write(0xFF30, 0xAB);
    a.write(0xFF1A, 0x80);
    let want = [(0u8, 0u8, 0u8), (1, 10, 11), (2, 5, 5), (3, 2, 2)];
    for (code, hi, lo) in want {
        a.write(0xFF1C, code << 5);
        a.write(0xFF1E, 0x80);
        assert_eq!(a.ch3.out(), hi);
        a.ch3.pos = 1;
        assert_eq!(a.ch3.out(), lo);
        a.ch3.pos = 0;
    }
}

#[test]
fn wave_position_moves_every_two_t_cycles_at_2047() {
    let mut a = on();
    a.write(0xFF30, 0xAB);
    a.write(0xFF1A, 0x80);
    a.write(0xFF1C, 0x20);
    a.write(0xFF1D, 0xFF);
    a.write(0xFF1E, 0x87);
    a.ch3.tick();
    assert_eq!(a.ch3.pos, 0);
    a.ch3.tick();
    assert_eq!(a.ch3.pos, 1);
    assert_eq!(a.ch3.out(), 11);
}

#[test]
fn wave_position_wraps_after_32_samples() {
    let mut a = on();
    a.write(0xFF1A, 0x80);
    a.write(0xFF1D, 0xFF);
    a.write(0xFF1E, 0x87);
    for _ in 0..64 {
        a.ch3.tick();
    }
    assert_eq!(a.ch3.pos, 0);
}

#[test]
fn trigger_with_dac_off_does_not_start_a_channel() {
    let mut a = on();
    a.write(0xFF12, 0x00);
    a.write(0xFF14, 0x80);
    a.write(0xFF1A, 0x00);
    a.write(0xFF1E, 0x80);
    a.write(0xFF21, 0x07);
    a.write(0xFF23, 0x80);
    assert_eq!(a.read(0xFF26), 0xF0);
}

#[test]
fn clearing_a_dac_stops_a_running_channel() {
    let mut a = on();
    a.write(0xFF12, 0xF0);
    a.write(0xFF14, 0x80);
    a.write(0xFF17, 0xF0);
    a.write(0xFF19, 0x80);
    a.write(0xFF1A, 0x80);
    a.write(0xFF1E, 0x80);
    a.write(0xFF21, 0xF0);
    a.write(0xFF23, 0x80);
    assert_eq!(a.read(0xFF26), 0xFF);
    a.write(0xFF12, 0x07);
    a.write(0xFF17, 0x00);
    a.write(0xFF1A, 0x00);
    a.write(0xFF21, 0x00);
    assert_eq!(a.read(0xFF26), 0xF0);
}

#[test]
fn nr52_reads_power_and_channel_bits() {
    let mut a = Apu::new();
    assert_eq!(a.read(0xFF26), 0x70);
    a.write(0xFF26, 0x80);
    assert_eq!(a.read(0xFF26), 0xF0);
    a.write(0xFF12, 0xF0);
    a.write(0xFF14, 0x80);
    assert_eq!(a.read(0xFF26), 0xF1);
    a.write(0xFF26, 0x7F);
    assert_eq!(a.read(0xFF26), 0x70);
}

#[test]
fn nr52_low_bits_are_read_only() {
    let mut a = on();
    a.write(0xFF26, 0xFF);
    assert_eq!(a.read(0xFF26), 0xF0);
}

#[test]
fn read_masks_with_all_registers_zero() {
    let a = on();
    let want = [
        0x80, 0x3F, 0x00, 0xFF, 0xBF, 0xFF, 0x3F, 0x00, 0xFF, 0xBF, 0x7F, 0xFF, 0x9F, 0xFF, 0xBF,
        0xFF, 0xFF, 0x00, 0x00, 0xBF, 0x00, 0x00, 0xF0,
    ];
    for (i, w) in want.iter().enumerate() {
        assert_eq!(a.read(0xFF10 + i as u16), *w, "addr {:#06x}", 0xFF10 + i);
    }
    for addr in 0xFF27..=0xFF2F {
        assert_eq!(a.read(addr), 0xFF);
    }
}

#[test]
fn read_masks_keep_written_bits() {
    let mut a = on();
    a.write(0xFF11, 0x80);
    a.write(0xFF14, 0x40);
    a.write(0xFF1C, 0x40);
    a.write(0xFF24, 0x5A);
    assert_eq!(a.read(0xFF11), 0xBF);
    assert_eq!(a.read(0xFF14), 0xFF);
    assert_eq!(a.read(0xFF1C), 0xDF);
    assert_eq!(a.read(0xFF24), 0x5A);
}

#[test]
fn power_off_clears_registers_and_channels() {
    let mut a = on();
    a.write(0xFF24, 0x77);
    a.write(0xFF25, 0xF3);
    a.write(0xFF11, 0xBF);
    a.write(0xFF12, 0xF3);
    a.write(0xFF14, 0x80);
    assert_eq!(a.read(0xFF26), 0xF1);
    a.write(0xFF26, 0x00);
    assert_eq!(a.read(0xFF24), 0x00);
    assert_eq!(a.read(0xFF26), 0x70);
    a.write(0xFF26, 0x80);
    assert_eq!(a.read(0xFF24), 0x00);
    assert_eq!(a.read(0xFF25), 0x00);
    assert_eq!(a.read(0xFF11), 0x3F);
    assert_eq!(a.read(0xFF12), 0x00);
    assert_eq!(a.read(0xFF26), 0xF0);
}

#[test]
fn writes_while_off_are_ignored_but_wave_ram_is_not() {
    let mut a = Apu::new();
    a.write(0xFF24, 0x77);
    a.write(0xFF12, 0xF0);
    a.write(0xFF30, 0x12);
    a.write(0xFF26, 0x80);
    assert_eq!(a.read(0xFF24), 0x00);
    assert_eq!(a.read(0xFF12), 0x00);
    assert_eq!(a.read(0xFF30), 0x12);
}

#[test]
fn wave_ram_survives_power_off() {
    let mut a = on();
    a.write(0xFF3F, 0x9C);
    a.write(0xFF26, 0x00);
    a.write(0xFF26, 0x80);
    assert_eq!(a.read(0xFF3F), 0x9C);
}

#[test]
fn power_on_restarts_the_sequencer_at_step_0() {
    let mut a = on();
    a.write(0xFF17, 0xF0);
    a.write(0xFF16, 0x3F);
    a.write(0xFF19, 0xC0);
    fall(&mut a);
    fall(&mut a);
    fall(&mut a);
    a.write(0xFF26, 0x00);
    a.write(0xFF26, 0x80);
    a.write(0xFF17, 0xF0);
    a.write(0xFF16, 0x3E);
    a.write(0xFF19, 0xC0);
    fall(&mut a);
    fall(&mut a);
    assert_eq!(a.read(0xFF26) & 2, 2);
    fall(&mut a);
    assert_eq!(a.read(0xFF26) & 2, 0);
}

#[test]
fn sequencer_stops_while_off() {
    let mut a = on();
    a.write(0xFF17, 0xF0);
    a.write(0xFF16, 0x3F);
    a.write(0xFF19, 0xC0);
    a.write(0xFF26, 0x00);
    for _ in 0..3 {
        fall(&mut a);
    }
    assert_eq!(a.step, 0);
}

#[test]
fn mixer_pans_and_scales_by_master_volume() {
    let mut a = on();
    a.write(0xFF11, 0x80);
    a.write(0xFF12, 0xF0);
    a.write(0xFF14, 0x80);
    a.write(0xFF24, 0x30);
    a.write(0xFF25, 0x10);
    assert_eq!(a.mix(), (4 * 15 * 64, 0));
    a.write(0xFF24, 0x07);
    a.write(0xFF25, 0x01);
    assert_eq!(a.mix(), (0, 8 * 15 * 64));
}

#[test]
fn mixer_adds_channels_and_is_silent_when_off() {
    let mut a = on();
    a.write(0xFF11, 0x80);
    a.write(0xFF12, 0xF0);
    a.write(0xFF14, 0x80);
    a.write(0xFF16, 0x80);
    a.write(0xFF17, 0x50);
    a.write(0xFF19, 0x80);
    a.write(0xFF24, 0x77);
    a.write(0xFF25, 0x33);
    assert_eq!(a.mix(), (20 * 8 * 64, 20 * 8 * 64));
    a.write(0xFF26, 0x00);
    assert_eq!(a.mix(), (0, 0));
}

#[test]
fn all_four_channels_at_volume_15_reach_the_peak() {
    let mut a = on();
    a.write(0xFF11, 0x80);
    a.write(0xFF12, 0xF0);
    a.write(0xFF14, 0x80);
    a.write(0xFF16, 0x80);
    a.write(0xFF17, 0xF0);
    a.write(0xFF19, 0x80);
    a.write(0xFF30, 0xF0);
    a.write(0xFF1A, 0x80);
    a.write(0xFF1C, 0x20);
    a.write(0xFF1E, 0x80);
    a.write(0xFF21, 0xF0);
    a.write(0xFF23, 0x80);
    a.ch4.lfsr = 0x7FFE;
    a.write(0xFF24, 0x77);
    a.write(0xFF25, 0xFF);
    assert_eq!(a.mix(), (30_720, 30_720));
    assert_eq!(MAX_SAMPLE, 30_720);
}

fn run(a: &mut Apu, cycles: u32) {
    for _ in 0..cycles {
        a.tick(false);
    }
}

#[test]
fn one_second_of_cycles_gives_rate_frames() {
    let mut a = Apu::new();
    a.set_sample_rate(8000).unwrap();
    run(&mut a, CPU_HZ / 4);
    let s = a.drain_samples();
    assert_eq!(s.len(), 16_000);
    assert!(a.drain_samples().is_empty());
}

#[test]
fn rate_0_makes_no_samples() {
    let mut a = Apu::new();
    run(&mut a, 10_000);
    assert!(a.drain_samples().is_empty());
    assert_eq!(a.sample_rate(), 0);
}

#[test]
fn bad_rates_are_rejected_and_keep_the_old_rate() {
    let mut a = Apu::new();
    a.set_sample_rate(44_100).unwrap();
    assert_eq!(a.set_sample_rate(7_999), Err(RateError(7_999)));
    assert_eq!(a.set_sample_rate(192_001), Err(RateError(192_001)));
    assert_eq!(a.sample_rate(), 44_100);
    assert!(a.set_sample_rate(8_000).is_ok());
    assert!(a.set_sample_rate(192_000).is_ok());
    assert!(a.set_sample_rate(0).is_ok());
    assert_eq!(
        RateError(5).to_string(),
        "sample rate 5 is not 0 or in 8000 to 192000"
    );
}

#[test]
fn full_buffer_drops_frames_and_counts_them() {
    let mut a = Apu::new();
    a.set_sample_rate(192_000).unwrap();
    run(&mut a, 400_000);
    assert_eq!(a.buf.len(), MAX_FRAMES * 2);
    assert_eq!(a.dropped_frames(), 73_242 - MAX_FRAMES as u64);
    assert_eq!(a.drain_samples().len(), MAX_FRAMES * 2);
}

#[test]
fn samples_are_left_right_pairs() {
    let mut a = on();
    a.write(0xFF11, 0x80);
    a.write(0xFF12, 0xF0);
    a.write(0xFF14, 0x80);
    a.write(0xFF24, 0x77);
    a.write(0xFF25, 0x10);
    a.set_sample_rate(8000).unwrap();
    run(&mut a, 600);
    let s = a.drain_samples();
    assert_eq!(s, vec![7680, 0, 7680, 0, 7680, 0, 7680, 0]);
}

#[test]
fn changing_the_rate_keeps_buffered_samples() {
    let mut a = Apu::new();
    a.set_sample_rate(8000).unwrap();
    run(&mut a, CPU_HZ / 4 / 8);
    a.set_sample_rate(16_000).unwrap();
    assert_eq!(a.sample_rate(), 16_000);
    run(&mut a, CPU_HZ / 4 / 8);
    assert_eq!(a.drain_samples().len(), 2 * 1000 + 2 * 2000);
}

#[test]
fn rate_set_to_0_keeps_buffered_samples_and_stops_new_ones() {
    let mut a = Apu::new();
    a.set_sample_rate(8000).unwrap();
    run(&mut a, CPU_HZ / 4 / 8);
    a.set_sample_rate(0).unwrap();
    run(&mut a, CPU_HZ / 4 / 8);
    assert_eq!(a.sample_rate(), 0);
    assert_eq!(a.drain_samples().len(), 2 * 1000);
    a.set_sample_rate(8000).unwrap();
    run(&mut a, CPU_HZ / 4 / 8);
    assert_eq!(a.drain_samples().len(), 2 * 1000);
}

#[test]
fn sweep_negate_through_trigger_with_shift_keeps_the_channel_on() {
    let mut s = Square::new(true);
    s.env.set(0xF0);
    s.freq = 2000;
    s.sweep_period = 1;
    s.sweep_shift = 1;
    s.sweep_negate = true;
    s.trigger();
    assert!(s.on);
    assert_eq!(s.freq, 2000);
    s.clock_sweep();
    assert_eq!(s.freq, 1000);
    assert!(s.on);
    let mut up = Square::new(true);
    up.env.set(0xF0);
    up.freq = 2000;
    up.sweep_period = 1;
    up.sweep_shift = 1;
    up.trigger();
    assert!(!up.on);
}

#[test]
fn sweep_shift_0_with_a_period_checks_overflow_but_never_writes() {
    let mut s = Square::new(true);
    s.env.set(0xF0);
    s.freq = 1000;
    s.sweep_period = 1;
    s.trigger();
    assert!(s.on);
    s.clock_sweep();
    assert_eq!(s.freq, 1000);
    assert!(s.on);
    let mut o = Square::new(true);
    o.env.set(0xF0);
    o.freq = 1100;
    o.sweep_period = 1;
    o.trigger();
    assert!(o.on);
    o.clock_sweep();
    assert_eq!(o.freq, 1100);
    assert!(!o.on);
}

#[test]
fn noise_trigger_after_power_off_and_on_starts_from_a_fresh_register() {
    let mut a = on();
    a.write(0xFF21, 0xF0);
    a.write(0xFF22, 0x08);
    a.write(0xFF23, 0x80);
    for _ in 0..8 {
        a.ch4.tick();
    }
    assert_eq!(a.ch4.lfsr, 0x3FBF);
    a.write(0xFF26, 0x00);
    a.write(0xFF26, 0x80);
    assert_eq!(a.read(0xFF22), 0x00);
    assert_eq!(a.read(0xFF26) & 8, 0);
    a.write(0xFF21, 0xF0);
    a.write(0xFF23, 0x80);
    assert_eq!(a.read(0xFF26) & 8, 8);
    assert_eq!(a.ch4.lfsr, 0x7FFF);
    assert!(!a.ch4.narrow);
    assert_eq!(a.ch4.out(), 0);
}

#[test]
fn wave_trigger_with_code_0_turns_on_but_is_silent() {
    let mut a = on();
    for addr in 0xFF30..=0xFF3F {
        a.write(addr, 0xFF);
    }
    a.write(0xFF1A, 0x80);
    a.write(0xFF1C, 0x00);
    a.write(0xFF1E, 0x80);
    assert_eq!(a.read(0xFF26) & 4, 4);
    assert_eq!(a.ch3.out(), 0);
    a.write(0xFF25, 0x44);
    a.write(0xFF24, 0x77);
    assert_eq!(a.mix(), (0, 0));
}

#[test]
fn written_pattern_reads_back_with_the_pan_docs_masks() {
    let mut a = on();
    for i in 0..22u16 {
        if i != 0x0F {
            a.write(0xFF10 + i, 0x5A);
        }
    }
    let want = [
        0xDA, 0x7F, 0x5A, 0xFF, 0xFF, 0xFF, 0x7F, 0x5A, 0xFF, 0xFF, 0x7F, 0xFF, 0xDF, 0xFF, 0xFF,
        0xFF, 0xFF, 0x5A, 0x5A, 0xFF, 0x5A, 0x5A,
    ];
    for (i, w) in want.iter().enumerate() {
        assert_eq!(a.read(0xFF10 + i as u16), *w, "addr {:#06x}", 0xFF10 + i);
    }
}

fn unreadable(offset: u16) -> u8 {
    match offset {
        0x00 => 0x80,
        0x01 | 0x06 => 0x3F,
        0x02 | 0x07 | 0x11 | 0x12 | 0x14 | 0x15 => 0x00,
        0x04 | 0x09 | 0x0E | 0x13 => 0xBF,
        0x0A => 0x7F,
        0x0C => 0x9F,
        _ => 0xFF,
    }
}

proptest! {
    #[test]
    fn writes_and_ticks_never_panic_and_samples_stay_in_range(
        ops in proptest::collection::vec((any::<u16>(), any::<u8>(), 0u16..300, any::<bool>()), 0..120),
        rate in 8_000u32..=192_000,
    ) {
        let mut a = Apu::new();
        a.set_sample_rate(rate).unwrap();
        a.write(0xFF26, 0x80);
        for (addr, v, n, bit) in ops {
            a.write(0xFF10 + addr % 0x30, v);
            a.write(addr, v);
            for i in 0..n {
                a.tick(bit ^ (i % 2 == 0));
            }
            let _ = a.read(addr);
        }
        for s in a.drain_samples() {
            prop_assert!((0..=MAX_SAMPLE).contains(&s));
        }
    }

    #[test]
    fn running_the_same_writes_twice_gives_identical_output_and_the_expected_count(
        ops in proptest::collection::vec((0u16..0x30, any::<u8>(), 0u16..400), 0..80),
    ) {
        let play = |ops: &[(u16, u8, u16)]| {
            let mut a = Apu::new();
            a.set_sample_rate(48_000).unwrap();
            a.write(0xFF26, 0x80);
            for (off, v, n) in ops {
                a.write(0xFF10 + off, *v);
                for i in 0..*n {
                    a.tick(i % 7 < 3);
                }
            }
            let regs: Vec<u8> = (0xFF10..=0xFF3F).map(|x| a.read(x)).collect();
            (a.drain_samples(), regs)
        };
        let first = play(&ops);
        let cycles: u64 = ops.iter().map(|o| o.2 as u64 * 4).sum();
        prop_assert_eq!(first.0.len() as u64, 2 * (cycles * 48_000 / CPU_HZ as u64));
        prop_assert_eq!(first, play(&ops));
    }

    #[test]
    fn unreadable_bits_read_as_one_and_running_channels_have_a_dac(
        ops in proptest::collection::vec((any::<u16>(), any::<u8>()), 0..200),
    ) {
        let mut a = Apu::new();
        a.write(0xFF26, 0x80);
        for (addr, v) in ops {
            a.write(0xFF10 + addr % 0x30, v);
            a.tick(false);
        }
        for i in 0..22u16 {
            let m = unreadable(i);
            prop_assert_eq!(a.read(0xFF10 + i) & m, m);
        }
        let st = a.read(0xFF26);
        prop_assert_eq!(st & 0x70, 0x70);
        if st & 1 != 0 { prop_assert!(a.read(0xFF12) & 0xF8 != 0); }
        if st & 2 != 0 { prop_assert!(a.read(0xFF17) & 0xF8 != 0); }
        if st & 4 != 0 { prop_assert!(a.read(0xFF1A) & 0x80 != 0); }
        if st & 8 != 0 { prop_assert!(a.read(0xFF21) & 0xF8 != 0); }
    }
}
