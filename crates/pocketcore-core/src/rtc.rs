//! MBC3 clock.

use crate::snapshot::{Loaded, Reader, SnapshotError, Writer};
/// Bytes added to a save.
pub const RTC_BYTES: usize = 18;

const DAY: u64 = 86_400;
const SPAN: u64 = 512 * DAY;
const MAX_TIME: u64 = 253_402_300_799;

#[derive(Debug, Clone)]
pub(crate) struct Rtc {
    total: u64,
    halt: bool,
    carry: bool,
    last: u64,
    now: u64,
    latched: [u8; 5],
    armed: bool,
    synced: bool,
    loaded: bool,
}

fn regs(total: u64, halt: bool, carry: bool) -> [u8; 5] {
    let day = total / DAY;
    let high = (day >> 8) as u8 & 1 | (halt as u8) << 6 | (carry as u8) << 7;
    [
        (total % 60) as u8,
        (total / 60 % 60) as u8,
        (total / 3600 % 24) as u8,
        day as u8,
        high,
    ]
}

fn total_of(r: &[u8; 5]) -> u64 {
    let day = (r[3] as u64) | ((r[4] as u64 & 1) << 8);
    day * DAY + (r[2] as u64 % 24) * 3600 + (r[1] as u64 % 60) * 60 + r[0] as u64 % 60
}

impl Rtc {
    pub(crate) fn new() -> Rtc {
        Rtc {
            total: 0,
            halt: false,
            carry: false,
            last: 0,
            now: 0,
            latched: [0; 5],
            armed: false,
            synced: false,
            loaded: false,
        }
    }

    pub(crate) fn set_time(&mut self, now: u64) {
        if now > MAX_TIME {
            return;
        }
        if !self.synced {
            self.synced = true;
            self.last = if self.loaded { self.last.min(now) } else { now };
        }
        self.now = now;
    }

    fn update(&mut self) {
        let elapsed = self.now.saturating_sub(self.last);
        self.last = self.last.max(self.now);
        if self.halt {
            return;
        }
        let sum = self.total.saturating_add(elapsed);
        if sum >= SPAN {
            self.carry = true;
        }
        self.total = sum % SPAN;
    }

    pub(crate) fn latch(&mut self, value: u8) {
        if self.armed && value == 1 {
            self.update();
            self.latched = regs(self.total, self.halt, self.carry);
        }
        self.armed = value == 0;
    }

    pub(crate) fn read(&self, reg: u8) -> u8 {
        match reg {
            0x08..=0x0C => self.latched[(reg - 8) as usize],
            _ => 0xFF,
        }
    }

    pub(crate) fn write(&mut self, reg: u8, value: u8) {
        if !(0x08..=0x0C).contains(&reg) {
            return;
        }
        self.update();
        let mut r = regs(self.total, self.halt, self.carry);
        r[(reg - 8) as usize] = value;
        self.halt = r[4] & 0x40 != 0;
        self.carry = r[4] & 0x80 != 0;
        self.total = total_of(&r);
    }

    pub(crate) fn to_bytes(&self) -> [u8; RTC_BYTES] {
        let mut out = [0; RTC_BYTES];
        out[..5].copy_from_slice(&regs(self.total, self.halt, self.carry));
        out[5..10].copy_from_slice(&self.latched);
        out[10..].copy_from_slice(&self.last.to_le_bytes());
        out
    }

    pub(crate) fn load_bytes(&mut self, data: &[u8; RTC_BYTES]) {
        let mut live = [0u8; 5];
        live.copy_from_slice(&data[..5]);
        self.total = total_of(&live);
        self.halt = live[4] & 0x40 != 0;
        self.carry = live[4] & 0x80 != 0;
        self.latched.copy_from_slice(&data[5..10]);
        let mut t = [0u8; 8];
        t.copy_from_slice(&data[10..]);
        self.last = u64::from_le_bytes(t);
        self.armed = false;
        self.synced = false;
        self.loaded = true;
    }
}

impl Rtc {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.u64(self.total);
        w.u64(self.last);
        w.u64(self.now);
        w.bytes(&self.latched);
        for f in [self.halt, self.carry, self.armed, self.synced, self.loaded] {
            w.bool(f);
        }
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.total = r.u64()?;
        self.last = r.u64()?;
        self.now = r.u64()?;
        if self.total >= SPAN || self.last > MAX_TIME || self.now > MAX_TIME {
            return Err(SnapshotError::Invalid("clock time"));
        }
        r.fill(&mut self.latched)?;
        self.halt = r.bool()?;
        self.carry = r.bool()?;
        self.armed = r.bool()?;
        self.synced = r.bool()?;
        self.loaded = r.bool()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock() -> Rtc {
        let mut rtc = Rtc::new();
        rtc.set_time(0);
        rtc
    }

    const BASE: u64 = 1_700_000_000;

    fn latched_at(rtc: &mut Rtc, now: u64) -> [u8; 5] {
        rtc.set_time(now);
        rtc.latch(0);
        rtc.latch(1);
        rtc.latched
    }

    #[test]
    fn hand_derived_fields() {
        let mut rtc = clock();
        let t = 2 * DAY + 3 * 3600 + 4 * 60 + 5;
        assert_eq!(latched_at(&mut rtc, t), [5, 4, 3, 2, 0]);
    }

    #[test]
    fn latch_needs_zero_then_one() {
        let mut rtc = clock();
        rtc.set_time(10);
        rtc.latch(1);
        assert_eq!(rtc.latched[0], 0);
        rtc.latch(0);
        rtc.latch(0);
        rtc.latch(1);
        assert_eq!(rtc.latched[0], 10);
        rtc.set_time(20);
        rtc.latch(1);
        assert_eq!(rtc.latched[0], 10);
    }

    #[test]
    fn day_counter_carry_after_512_days() {
        let mut rtc = clock();
        assert_eq!(latched_at(&mut rtc, 511 * DAY), [0, 0, 0, 255, 1]);
        assert_eq!(latched_at(&mut rtc, 512 * DAY + 7), [7, 0, 0, 0, 0x80]);
        assert_eq!(latched_at(&mut rtc, 600 * DAY), [0, 0, 0, 88, 0x80]);
    }

    #[test]
    fn halt_stops_time() {
        let mut rtc = clock();
        rtc.write(0x0C, 0x40);
        assert_eq!(latched_at(&mut rtc, 500), [0, 0, 0, 0, 0x40]);
        rtc.write(0x0C, 0);
        assert_eq!(latched_at(&mut rtc, 530), [30, 0, 0, 0, 0]);
    }

    #[test]
    fn writes_set_fields_and_clear_carry() {
        let mut rtc = clock();
        rtc.set_time(0);
        rtc.write(0x08, 59);
        rtc.write(0x09, 1);
        rtc.write(0x0A, 2);
        rtc.write(0x0B, 3);
        assert_eq!(latched_at(&mut rtc, 1), [0, 2, 2, 3, 0]);
        rtc.write(0x0C, 0x80);
        assert_eq!(latched_at(&mut rtc, 1)[4], 0x80);
        rtc.write(0x0C, 0);
        assert_eq!(latched_at(&mut rtc, 1)[4], 0);
    }

    #[test]
    fn time_going_back_adds_nothing() {
        let mut rtc = clock();
        assert_eq!(latched_at(&mut rtc, 50)[0], 50);
        assert_eq!(latched_at(&mut rtc, 10)[0], 50);
        assert_eq!(latched_at(&mut rtc, 60)[..2], [0, 1]);
    }

    #[test]
    fn bytes_round_trip_and_catch_up() {
        let mut rtc = clock();
        latched_at(&mut rtc, 90);
        let bytes = rtc.to_bytes();
        assert_eq!(bytes[..5], [30, 1, 0, 0, 0]);
        let mut other = clock();
        other.load_bytes(&bytes);
        assert_eq!(other.to_bytes(), bytes);
        assert_eq!(latched_at(&mut other, 150)[..2], [30, 2]);
    }

    #[test]
    fn unknown_register_is_ignored() {
        let mut rtc = clock();
        rtc.write(0x07, 5);
        assert_eq!(rtc.read(0x07), 0xFF);
        assert_eq!(rtc.read(0x0D), 0xFF);
    }

    #[test]
    fn first_time_on_a_new_clock_adds_nothing() {
        let mut rtc = Rtc::new();
        assert_eq!(latched_at(&mut rtc, BASE), [0, 0, 0, 0, 0]);
        assert_eq!(latched_at(&mut rtc, BASE + 90)[..2], [30, 1]);
    }

    #[test]
    fn loaded_save_latched_without_time_adds_nothing() {
        let mut rtc = Rtc::new();
        let mut bytes = [0u8; RTC_BYTES];
        bytes[0] = 5;
        bytes[10..].copy_from_slice(&BASE.to_le_bytes());
        rtc.load_bytes(&bytes);
        rtc.latch(0);
        rtc.latch(1);
        assert_eq!(rtc.latched, [5, 0, 0, 0, 0]);
    }

    #[test]
    fn save_after_time_passed_without_latch_keeps_old_state() {
        let mut rtc = Rtc::new();
        latched_at(&mut rtc, BASE);
        rtc.set_time(BASE + 100);
        let bytes = rtc.to_bytes();
        assert_eq!(bytes[..5], [0, 0, 0, 0, 0]);
        assert_eq!(bytes[10..], BASE.to_le_bytes());
        let mut other = Rtc::new();
        other.load_bytes(&bytes);
        assert_eq!(latched_at(&mut other, BASE + 100)[..2], [40, 1]);
    }

    #[test]
    fn huge_time_is_ignored() {
        let mut rtc = Rtc::new();
        rtc.set_time(u64::MAX);
        assert_eq!(latched_at(&mut rtc, BASE)[0], 0);
        rtc.set_time(u64::MAX);
        assert_eq!(latched_at(&mut rtc, BASE + 5)[0], 5);
    }

    #[test]
    fn save_with_last_in_the_far_future_is_clamped() {
        let mut rtc = Rtc::new();
        let mut bytes = [0u8; RTC_BYTES];
        bytes[10..].copy_from_slice(&u64::MAX.to_le_bytes());
        rtc.load_bytes(&bytes);
        assert_eq!(latched_at(&mut rtc, BASE)[0], 0);
        assert_eq!(latched_at(&mut rtc, BASE + 7)[0], 7);
        assert_eq!(rtc.to_bytes()[10..], (BASE + 7).to_le_bytes());
    }

    #[test]
    fn modulo_on_out_of_range_writes() {
        let mut rtc = clock();
        rtc.write(0x08, 60);
        rtc.write(0x0A, 24);
        assert_eq!(latched_at(&mut rtc, 0)[..3], [0, 0, 0]);
        rtc.write(0x08, 61);
        rtc.write(0x0A, 25);
        assert_eq!(latched_at(&mut rtc, 0)[..3], [1, 0, 1]);
    }

    #[test]
    fn every_field_survives_a_round_trip() {
        let a = Rtc {
            total: 90_061,
            halt: true,
            carry: true,
            last: BASE,
            now: BASE + 5,
            latched: [1, 2, 3, 4, 5],
            armed: true,
            synced: true,
            loaded: true,
        };
        let mut w = Writer(Vec::new());
        a.save(&mut w);
        let mut b = Rtc::new();
        assert_eq!(b.load(&mut Reader::new(&w.0)), Ok(()));
        assert_eq!((b.total, b.last, b.now), (90_061, BASE, BASE + 5));
        assert_eq!(b.latched, [1, 2, 3, 4, 5]);
        assert!(b.halt && b.carry && b.armed && b.synced && b.loaded);
        let fresh = Rtc::new();
        assert!(!fresh.halt && !fresh.carry && !fresh.armed && !fresh.loaded);
    }
}
