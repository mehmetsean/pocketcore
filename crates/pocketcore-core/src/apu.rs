use crate::snapshot::{Loaded, Reader, SnapshotError, Writer};
use std::fmt;

mod noise;
mod parts;
mod square;
mod wave;

use noise::Noise;
use square::Square;
use wave::Wave;

/// Clock rate.
pub const CPU_HZ: u32 = 4_194_304;
/// Lowest rate.
pub const MIN_RATE: u32 = 8_000;
/// Highest rate.
pub const MAX_RATE: u32 = 192_000;
/// Buffer limit.
pub const MAX_FRAMES: usize = 1 << 16;
/// Sample peak.
pub const MAX_SAMPLE: i16 = 30_720;

const READ_MASK: [u8; 22] = [
    0x80, 0x3F, 0x00, 0xFF, 0xBF, 0xFF, 0x3F, 0x00, 0xFF, 0xBF, 0x7F, 0xFF, 0x9F, 0xFF, 0xBF, 0xFF,
    0xFF, 0x00, 0x00, 0xBF, 0x00, 0x00,
];

/// Bad rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateError(pub u32);

impl fmt::Display for RateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "sample rate {} is not 0 or in {} to {}",
            self.0, MIN_RATE, MAX_RATE
        )
    }
}

impl std::error::Error for RateError {}

/// Sound unit.
#[derive(Clone, Debug)]
pub struct Apu {
    power: bool,
    regs: [u8; 22],
    ch1: Square,
    ch2: Square,
    ch3: Wave,
    ch4: Noise,
    step: u8,
    div_high: bool,
    rate: u32,
    acc: u32,
    buf: Vec<i16>,
    dropped: u64,
}

impl Default for Apu {
    fn default() -> Apu {
        Apu::new()
    }
}

impl Apu {
    /// Powered off.
    pub fn new() -> Apu {
        Apu {
            power: false,
            regs: [0; 22],
            ch1: Square::new(true),
            ch2: Square::new(false),
            ch3: Wave::default(),
            ch4: Noise::default(),
            step: 0,
            div_high: false,
            rate: 0,
            acc: 0,
            buf: Vec::new(),
            dropped: 0,
        }
    }

    /// Set rate.
    pub fn set_sample_rate(&mut self, hz: u32) -> Result<(), RateError> {
        if hz != 0 && !(MIN_RATE..=MAX_RATE).contains(&hz) {
            return Err(RateError(hz));
        }
        self.rate = hz;
        self.acc = 0;
        Ok(())
    }

    /// Current rate.
    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    /// Take samples.
    pub fn drain_samples(&mut self) -> Vec<i16> {
        std::mem::take(&mut self.buf)
    }

    /// Dropped frames.
    pub fn dropped_frames(&self) -> u64 {
        self.dropped
    }

    /// Read register.
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF10..=0xFF25 => {
                let i = addr as usize - 0xFF10;
                self.regs[i] | READ_MASK[i]
            }
            0xFF26 => {
                let mut v = 0x70 | (self.power as u8) << 7;
                v |= self.ch1.on as u8;
                v |= (self.ch2.on as u8) << 1;
                v |= (self.ch3.on as u8) << 2;
                v |= (self.ch4.on as u8) << 3;
                v
            }
            0xFF30..=0xFF3F => self.ch3.ram[addr as usize - 0xFF30],
            _ => 0xFF,
        }
    }

    /// Write register.
    pub fn write(&mut self, addr: u16, v: u8) {
        if (0xFF30..=0xFF3F).contains(&addr) {
            self.ch3.ram[addr as usize - 0xFF30] = v;
            return;
        }
        if addr == 0xFF26 {
            self.set_power(v & 0x80 != 0);
            return;
        }
        if !self.power || !(0xFF10..=0xFF25).contains(&addr) {
            return;
        }
        self.regs[addr as usize - 0xFF10] = v;
        self.apply(addr, v);
    }

    fn set_power(&mut self, on: bool) {
        if on == self.power {
            return;
        }
        if !on {
            let ram = self.ch3.ram;
            self.regs = [0; 22];
            self.ch1 = Square::new(true);
            self.ch2 = Square::new(false);
            self.ch3 = Wave::default();
            self.ch3.ram = ram;
            self.ch4 = Noise::default();
        }
        self.step = 0;
        self.power = on;
    }

    fn square(c: &mut Square, base: u16, addr: u16, v: u8) {
        match addr - base {
            0 => {
                c.duty = v >> 6;
                c.len.counter = 64 - (v & 63) as u16;
            }
            1 => {
                c.env.set(v);
                if !c.env.dac() {
                    c.on = false;
                }
            }
            2 => c.freq = (c.freq & 0x700) | v as u16,
            _ => {
                c.freq = (c.freq & 0xFF) | ((v as u16 & 7) << 8);
                c.len.enabled = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    c.trigger();
                }
            }
        }
    }

    fn apply(&mut self, addr: u16, v: u8) {
        match addr {
            0xFF10 => {
                self.ch1.sweep_period = (v >> 4) & 7;
                self.ch1.sweep_negate = v & 8 != 0;
                self.ch1.sweep_shift = v & 7;
            }
            0xFF11..=0xFF14 => Apu::square(&mut self.ch1, 0xFF11, addr, v),
            0xFF16..=0xFF19 => Apu::square(&mut self.ch2, 0xFF16, addr, v),
            0xFF1A => {
                self.ch3.dac = v & 0x80 != 0;
                if !self.ch3.dac {
                    self.ch3.on = false;
                }
            }
            0xFF1B => self.ch3.len.counter = 256 - v as u16,
            0xFF1C => self.ch3.code = (v >> 5) & 3,
            0xFF1D => self.ch3.freq = (self.ch3.freq & 0x700) | v as u16,
            0xFF1E => {
                self.ch3.freq = (self.ch3.freq & 0xFF) | ((v as u16 & 7) << 8);
                self.ch3.len.enabled = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.ch3.trigger();
                }
            }
            0xFF20 => self.ch4.len.counter = 64 - (v & 63) as u16,
            0xFF21 => {
                self.ch4.env.set(v);
                if !self.ch4.env.dac() {
                    self.ch4.on = false;
                }
            }
            0xFF22 => {
                self.ch4.shift = v >> 4;
                self.ch4.narrow = v & 8 != 0;
                self.ch4.divisor = v & 7;
            }
            0xFF23 => {
                self.ch4.len.enabled = v & 0x40 != 0;
                if v & 0x80 != 0 {
                    self.ch4.trigger();
                }
            }
            _ => {}
        }
    }

    /// Feed DIV.
    pub fn watch_div(&mut self, bit: bool) {
        if self.div_high && !bit && self.power {
            self.sequencer_step();
        }
        self.div_high = bit;
    }

    fn sequencer_step(&mut self) {
        let s = self.step;
        if s & 1 == 0 {
            self.ch1.clock_length();
            self.ch2.clock_length();
            self.ch3.clock_length();
            self.ch4.clock_length();
        }
        if s == 2 || s == 6 {
            self.ch1.clock_sweep();
        }
        if s == 7 {
            self.ch1.env.clock();
            self.ch2.env.clock();
            self.ch4.env.clock();
        }
        self.step = (s + 1) & 7;
    }

    /// One M-cycle.
    pub fn tick(&mut self, div_bit: bool) {
        self.watch_div(div_bit);
        for _ in 0..4 {
            if self.power {
                self.ch1.tick();
                self.ch2.tick();
                self.ch3.tick();
                self.ch4.tick();
            }
            if self.rate != 0 {
                self.acc += self.rate;
                if self.acc >= CPU_HZ {
                    self.acc -= CPU_HZ;
                    self.push_frame();
                }
            }
        }
    }

    fn push_frame(&mut self) {
        if self.buf.len() >= MAX_FRAMES * 2 {
            self.dropped += 1;
            return;
        }
        let (l, r) = self.mix();
        self.buf.push(l);
        self.buf.push(r);
    }

    fn mix(&self) -> (i16, i16) {
        if !self.power {
            return (0, 0);
        }
        let outs = [
            self.ch1.out() as i32,
            self.ch2.out() as i32,
            self.ch3.out() as i32,
            self.ch4.out() as i32,
        ];
        let nr50 = self.regs[0x14] as i32;
        let nr51 = self.regs[0x15];
        let side = |shift: u8, vol: i32| {
            let mut sum = 0;
            for (i, o) in outs.iter().enumerate() {
                if nr51 >> (shift + i as u8) & 1 == 1 {
                    sum += o;
                }
            }
            (sum * (vol + 1) * 64) as i16
        };
        (side(4, (nr50 >> 4) & 7), side(0, nr50 & 7))
    }
}

impl Apu {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.bool(self.power);
        w.bytes(&self.regs);
        self.ch1.save(w);
        self.ch2.save(w);
        self.ch3.save(w);
        self.ch4.save(w);
        w.u8(self.step);
        w.bool(self.div_high);
        w.u32(self.rate);
        w.u32(self.acc);
        w.u64(self.dropped);
        w.u32(self.buf.len() as u32);
        for s in &self.buf {
            w.bytes(&s.to_le_bytes());
        }
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.power = r.bool()?;
        r.fill(&mut self.regs)?;
        self.ch1.load(r)?;
        self.ch2.load(r)?;
        self.ch3.load(r)?;
        self.ch4.load(r)?;
        self.step = r.u8_max(7, "sequencer step")?;
        self.div_high = r.bool()?;
        self.rate = r.u32()?;
        if self.rate != 0 && !(MIN_RATE..=MAX_RATE).contains(&self.rate) {
            return Err(SnapshotError::Invalid("sample rate"));
        }
        self.acc = r.u32()?;
        if self.acc >= CPU_HZ {
            return Err(SnapshotError::Invalid("sample accumulator"));
        }
        self.dropped = r.count("dropped count")?;
        let n = r.u32()? as usize;
        if n > MAX_FRAMES * 2 {
            return Err(SnapshotError::Invalid("sample count"));
        }
        let raw = r.take(n * 2)?;
        self.buf = (0..n)
            .map(|i| i16::from_le_bytes([raw[2 * i], raw[2 * i + 1]]))
            .collect();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
