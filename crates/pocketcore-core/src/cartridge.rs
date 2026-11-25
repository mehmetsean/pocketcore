use crate::rtc::{Rtc, RTC_BYTES};
use crate::snapshot::{Loaded, Reader, SnapshotError, Writer};
use std::fmt;

const HEADER_END: usize = 0x150;
const BANK: usize = 0x4000;
const RAM_BANK: usize = 0x2000;

/// Cart errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CartError {
    /// Short image.
    TooShort(usize),
    /// Bad checksum.
    BadChecksum {
        /// Stored checksum.
        stored: u8,
        /// Computed checksum.
        computed: u8,
    },
    /// ROM size.
    BadRomSize(u8),
    /// RAM size.
    BadRamSize(u8),
    /// Length mismatch.
    RomLength {
        /// Declared length.
        expected: usize,
        /// Found length.
        found: usize,
    },
    /// Unsupported type.
    Unsupported(u8),
    /// Save length.
    SaveLength {
        /// RAM size.
        expected: usize,
        /// Found length.
        found: usize,
    },
}

impl fmt::Display for CartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CartError::TooShort(n) => write!(f, "image has {n} bytes, header needs 336"),
            CartError::BadChecksum { stored, computed } => {
                write!(f, "header checksum {stored:#04x}, computed {computed:#04x}")
            }
            CartError::BadRomSize(c) => write!(f, "unknown ROM size code {c:#04x}"),
            CartError::BadRamSize(c) => write!(f, "unknown RAM size code {c:#04x}"),
            CartError::RomLength { expected, found } => {
                write!(f, "header declares {expected} bytes, image has {found}")
            }
            CartError::Unsupported(t) => write!(f, "cartridge type {t:#04x} is not supported"),
            CartError::SaveLength { expected, found } => {
                write!(f, "save has {found} bytes, cartridge RAM has {expected}")
            }
        }
    }
}

impl std::error::Error for CartError {}

/// Mapper kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapper {
    /// No mapper.
    RomOnly,
    /// MBC1.
    Mbc1,
    /// MBC3.
    Mbc3,
    /// MBC5.
    Mbc5,
}

/// Parsed header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Title text.
    pub title: String,
    /// Type byte.
    pub kind: u8,
    /// ROM bytes.
    pub rom_size: usize,
    /// RAM bytes.
    pub ram_size: usize,
    /// CGB flag.
    pub cgb: bool,
}

/// Cartridge state.
#[derive(Debug, Clone)]
pub struct Cartridge {
    header: Header,
    mapper: Mapper,
    battery: bool,
    rom: Vec<u8>,
    ram: Vec<u8>,
    ram_on: bool,
    bank_low: u8,
    bank_high: u8,
    mode: bool,
    rom_bank: u16,
    ram_bank: u8,
    rtc: Option<Rtc>,
}

fn checksum(rom: &[u8]) -> u8 {
    let mut x: u8 = 0;
    for b in &rom[0x134..=0x14C] {
        x = x.wrapping_sub(*b).wrapping_sub(1);
    }
    x
}

fn rom_size(code: u8) -> Result<usize, CartError> {
    if code <= 8 {
        Ok(0x8000 << code)
    } else {
        Err(CartError::BadRomSize(code))
    }
}

fn ram_size(code: u8) -> Result<usize, CartError> {
    match code {
        0 => Ok(0),
        2 => Ok(0x2000),
        3 => Ok(0x8000),
        4 => Ok(0x20000),
        5 => Ok(0x10000),
        _ => Err(CartError::BadRamSize(code)),
    }
}

impl Cartridge {
    /// Parse image.
    pub fn parse(rom: &[u8]) -> Result<Cartridge, CartError> {
        if rom.len() < HEADER_END {
            return Err(CartError::TooShort(rom.len()));
        }
        let computed = checksum(rom);
        if computed != rom[0x14D] {
            return Err(CartError::BadChecksum {
                stored: rom[0x14D],
                computed,
            });
        }
        let kind = rom[0x147];
        let (mapper, has_ram, battery, timer) = match kind {
            0x00 => (Mapper::RomOnly, false, false, false),
            0x01 => (Mapper::Mbc1, false, false, false),
            0x02 => (Mapper::Mbc1, true, false, false),
            0x03 => (Mapper::Mbc1, true, true, false),
            0x0F => (Mapper::Mbc3, false, true, true),
            0x10 => (Mapper::Mbc3, true, true, true),
            0x11 => (Mapper::Mbc3, false, false, false),
            0x12 => (Mapper::Mbc3, true, false, false),
            0x13 => (Mapper::Mbc3, true, true, false),
            0x19 => (Mapper::Mbc5, false, false, false),
            0x1A => (Mapper::Mbc5, true, false, false),
            0x1B => (Mapper::Mbc5, true, true, false),
            _ => return Err(CartError::Unsupported(kind)),
        };
        let rom_len = rom_size(rom[0x148])?;
        let ram_len = ram_size(rom[0x149])?;
        if rom.len() != rom_len {
            return Err(CartError::RomLength {
                expected: rom_len,
                found: rom.len(),
            });
        }
        let ram_len = if has_ram { ram_len } else { 0 };
        let name: Vec<u8> = rom[0x134..0x144]
            .iter()
            .copied()
            .take_while(|b| *b != 0)
            .filter(|b| (0x20..0x7F).contains(b))
            .collect();
        Ok(Cartridge {
            header: Header {
                title: String::from_utf8_lossy(&name).into_owned(),
                kind,
                rom_size: rom_len,
                ram_size: ram_len,
                cgb: matches!(rom[0x143], 0x80 | 0xC0),
            },
            mapper,
            battery,
            rom: rom.to_vec(),
            ram: vec![0; ram_len],
            ram_on: false,
            bank_low: 1,
            bank_high: 0,
            mode: false,
            rom_bank: 1,
            ram_bank: 0,
            rtc: if timer { Some(Rtc::new()) } else { None },
        })
    }

    /// Header data.
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// Mapper kind.
    pub fn mapper(&self) -> Mapper {
        self.mapper
    }

    /// Has battery.
    pub fn has_battery(&self) -> bool {
        self.battery
    }

    /// Set time.
    pub fn set_time(&mut self, unix_seconds: u64) {
        if let Some(rtc) = self.rtc.as_mut() {
            rtc.set_time(unix_seconds);
        }
    }

    /// Has clock.
    pub fn has_rtc(&self) -> bool {
        self.rtc.is_some()
    }

    fn rom_banks(&self) -> usize {
        self.rom.len() / BANK
    }

    fn rom_index(&self, bank: usize, addr: u16) -> usize {
        (bank % self.rom_banks()) * BANK + (addr as usize & (BANK - 1))
    }

    fn ram_index(&self, addr: u16) -> Option<usize> {
        if !self.ram_on || self.ram.is_empty() {
            return None;
        }
        let bank = match self.mapper {
            Mapper::Mbc1 if self.mode => self.bank_high as usize,
            Mapper::Mbc3 if self.ram_bank > 3 => return None,
            Mapper::Mbc3 | Mapper::Mbc5 => self.ram_bank as usize,
            _ => 0,
        };
        let banks = self.ram.len().div_ceil(RAM_BANK);
        Some((bank % banks) * RAM_BANK + (addr as usize & (RAM_BANK - 1)))
    }

    /// Read.
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => {
                let bank = if self.mapper == Mapper::Mbc1 && self.mode {
                    (self.bank_high as usize) << 5
                } else {
                    0
                };
                self.rom[self.rom_index(bank, addr)]
            }
            0x4000..=0x7FFF => {
                let bank = match self.mapper {
                    Mapper::RomOnly => 1,
                    Mapper::Mbc1 => ((self.bank_high as usize) << 5) | self.bank_low as usize,
                    Mapper::Mbc3 | Mapper::Mbc5 => self.rom_bank as usize,
                };
                self.rom[self.rom_index(bank, addr)]
            }
            0xA000..=0xBFFF => match self.ram_index(addr) {
                Some(i) => self.ram[i],
                None => self.rtc_read(),
            },
            _ => 0xFF,
        }
    }

    fn rtc_selected(&self) -> bool {
        self.mapper == Mapper::Mbc3 && self.ram_on && (8..=0x0C).contains(&self.ram_bank)
    }

    fn rtc_read(&self) -> u8 {
        match (&self.rtc, self.rtc_selected()) {
            (Some(rtc), true) => rtc.read(self.ram_bank),
            _ => 0xFF,
        }
    }

    fn write_mbc1(&mut self, addr: u16, value: u8) {
        match addr {
            0x2000..=0x3FFF => {
                let low = value & 0x1F;
                self.bank_low = if low == 0 { 1 } else { low };
            }
            0x4000..=0x5FFF => self.bank_high = value & 0x03,
            _ => self.mode = value & 1 == 1,
        }
    }

    fn write_mbc3(&mut self, addr: u16, value: u8) {
        match addr {
            0x2000..=0x3FFF => {
                let bank = value & 0x7F;
                self.rom_bank = if bank == 0 { 1 } else { bank as u16 };
            }
            0x4000..=0x5FFF => self.ram_bank = value,
            _ => {
                if let Some(rtc) = self.rtc.as_mut() {
                    rtc.latch(value);
                }
            }
        }
    }

    fn write_mbc5(&mut self, addr: u16, value: u8) {
        match addr {
            0x2000..=0x2FFF => self.rom_bank = (self.rom_bank & 0x100) | value as u16,
            0x3000..=0x3FFF => self.rom_bank = (self.rom_bank & 0xFF) | ((value as u16 & 1) << 8),
            0x4000..=0x5FFF => self.ram_bank = value & 0x0F,
            _ => {}
        }
    }

    /// Write.
    pub fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x7FFF if self.mapper == Mapper::RomOnly => {}
            0x0000..=0x1FFF => self.ram_on = value & 0x0F == 0x0A,
            0x2000..=0x7FFF => match self.mapper {
                Mapper::Mbc3 => self.write_mbc3(addr, value),
                Mapper::Mbc5 => self.write_mbc5(addr, value),
                _ => self.write_mbc1(addr, value),
            },
            0xA000..=0xBFFF => {
                if let Some(i) = self.ram_index(addr) {
                    self.ram[i] = value;
                } else if self.rtc_selected() {
                    let reg = self.ram_bank;
                    if let Some(rtc) = self.rtc.as_mut() {
                        rtc.write(reg, value);
                    }
                }
            }
            _ => {}
        }
    }

    /// Copy RAM.
    pub fn save_ram(&self) -> Vec<u8> {
        let mut out = self.ram.clone();
        if let Some(rtc) = &self.rtc {
            out.extend_from_slice(&rtc.to_bytes());
        }
        out
    }

    /// Load RAM.
    pub fn load_ram(&mut self, data: &[u8]) -> Result<(), CartError> {
        let extra = if self.rtc.is_some() { RTC_BYTES } else { 0 };
        if data.len() != self.ram.len() + extra {
            return Err(CartError::SaveLength {
                expected: self.ram.len() + extra,
                found: data.len(),
            });
        }
        let (ram, clock) = data.split_at(self.ram.len());
        self.ram.copy_from_slice(ram);
        if let Some(rtc) = self.rtc.as_mut() {
            let mut bytes = [0u8; RTC_BYTES];
            bytes.copy_from_slice(clock);
            rtc.load_bytes(&bytes);
        }
        Ok(())
    }
}

impl Cartridge {
    pub(crate) fn rom_id(&self) -> u64 {
        let r = &self.rom;
        self.rom.len() as u64
            | (r[0x14D] as u64) << 32
            | (r[0x14E] as u64) << 40
            | (r[0x14F] as u64) << 48
    }

    pub(crate) fn save(&self, w: &mut Writer) {
        w.u32(self.ram.len() as u32);
        w.bytes(&self.ram);
        w.bool(self.ram_on);
        w.bytes(&[self.bank_low, self.bank_high, self.ram_bank]);
        w.bool(self.mode);
        w.u16(self.rom_bank);
        w.bool(self.rtc.is_some());
        if let Some(rtc) = &self.rtc {
            rtc.save(w);
        }
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        if r.u32()? as usize != self.ram.len() {
            return Err(SnapshotError::Invalid("cartridge ram length"));
        }
        r.fill(&mut self.ram)?;
        self.ram_on = r.bool()?;
        self.bank_low = r.u8()?;
        self.bank_high = r.u8()?;
        self.ram_bank = r.u8()?;
        self.mode = r.bool()?;
        self.rom_bank = r.u16()?;
        if r.bool()? != self.rtc.is_some() {
            return Err(SnapshotError::Invalid("cartridge clock"));
        }
        match self.rtc.as_mut() {
            Some(rtc) => rtc.load(r),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn build(kind: u8, rom_code: u8, ram_code: u8) -> Vec<u8> {
        let mut rom = vec![0u8; 0x8000 << rom_code];
        rom[0x147] = kind;
        rom[0x148] = rom_code;
        rom[0x149] = ram_code;
        for (i, b) in b"TESTCART".iter().enumerate() {
            rom[0x134 + i] = *b;
        }
        fix(&mut rom);
        rom
    }

    fn fix(rom: &mut [u8]) {
        let sum = rom[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
        rom[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
    }

    const MARK0: usize = 0xA5A5;

    fn tag(rom: &mut [u8]) {
        for bank in 0..rom.len() / BANK {
            let v = if bank == 0 { MARK0 } else { bank };
            rom[bank * BANK] = (v & 0xFF) as u8;
            rom[bank * BANK + 1] = (v >> 8) as u8;
        }
    }

    fn tagged(rom: &Cartridge, addr: u16) -> usize {
        rom.read(addr) as usize | (rom.read(addr + 1) as usize) << 8
    }

    #[test]
    fn zero_header_checksum_is_0xe7() {
        let mut rom = vec![0u8; 0x8000];
        assert_eq!(
            Cartridge::parse(&rom).unwrap_err(),
            CartError::BadChecksum {
                stored: 0,
                computed: 0xE7
            }
        );
        rom[0x14D] = 0xE7;
        assert!(Cartridge::parse(&rom).is_ok());
    }

    #[test]
    fn one_title_byte_lowers_checksum_by_that_byte() {
        let mut rom = vec![0u8; 0x8000];
        rom[0x134] = 0x41;
        rom[0x14D] = 0xE7 - 0x41;
        let c = Cartridge::parse(&rom).unwrap();
        assert_eq!(c.header().title, "A");
    }

    #[test]
    fn cgb_flag_is_set_only_for_0x80_and_0xc0() {
        for (byte, want) in [
            (0x00u8, false),
            (0x80, true),
            (0xC0, true),
            (0x40, false),
            (0x81, false),
        ] {
            let mut rom = build(0x00, 0, 0);
            rom[0x143] = byte;
            fix(&mut rom);
            assert_eq!(
                Cartridge::parse(&rom).unwrap().header().cgb,
                want,
                "byte {byte:#x}"
            );
        }
    }

    #[test]
    fn header_fields() {
        let rom = build(0x03, 1, 3);
        let c = Cartridge::parse(&rom).unwrap();
        assert_eq!(c.header().title, "TESTCART");
        assert_eq!(c.header().kind, 3);
        assert_eq!(c.header().rom_size, 0x10000);
        assert_eq!(c.header().ram_size, 0x8000);
        assert_eq!(c.mapper(), Mapper::Mbc1);
        assert!(c.has_battery());
        assert!(!Cartridge::parse(&build(0x02, 0, 2)).unwrap().has_battery());
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(Cartridge::parse(&[]).unwrap_err(), CartError::TooShort(0));
        assert_eq!(
            Cartridge::parse(&[0; 0x14F]).unwrap_err(),
            CartError::TooShort(0x14F)
        );
        let mut rom = build(0, 0, 0);
        rom[0x14D] ^= 1;
        assert!(matches!(
            Cartridge::parse(&rom),
            Err(CartError::BadChecksum { .. })
        ));
        assert_eq!(
            Cartridge::parse(&build(0x20, 0, 0)).unwrap_err(),
            CartError::Unsupported(0x20)
        );
        assert_eq!(
            Cartridge::parse(&build(0, 9, 0)).unwrap_err(),
            CartError::BadRomSize(9)
        );
        assert_eq!(
            Cartridge::parse(&build(2, 0, 1)).unwrap_err(),
            CartError::BadRamSize(1)
        );
        let mut rom = build(0, 1, 0);
        rom.truncate(0x8000);
        assert_eq!(
            Cartridge::parse(&rom).unwrap_err(),
            CartError::RomLength {
                expected: 0x10000,
                found: 0x8000
            }
        );
        let mut rom = build(0, 0, 0);
        rom.push(0);
        assert!(matches!(
            Cartridge::parse(&rom),
            Err(CartError::RomLength { .. })
        ));
    }

    #[test]
    fn errors_have_text() {
        let texts = [
            (
                CartError::TooShort(5),
                format!("image has 5 bytes, header needs {HEADER_END}"),
            ),
            (
                CartError::BadChecksum {
                    stored: 1,
                    computed: 0xE7,
                },
                "header checksum 0x01, computed 0xe7".to_string(),
            ),
            (
                CartError::BadRomSize(9),
                "unknown ROM size code 0x09".to_string(),
            ),
            (
                CartError::BadRamSize(1),
                "unknown RAM size code 0x01".to_string(),
            ),
            (
                CartError::RomLength {
                    expected: 0x8000,
                    found: 7,
                },
                "header declares 32768 bytes, image has 7".to_string(),
            ),
            (
                CartError::Unsupported(0x20),
                "cartridge type 0x20 is not supported".to_string(),
            ),
            (
                CartError::SaveLength {
                    expected: 8192,
                    found: 5,
                },
                "save has 5 bytes, cartridge RAM has 8192".to_string(),
            ),
        ];
        for (e, text) in texts {
            assert_eq!(e.to_string(), text);
        }
    }

    #[test]
    fn title_drops_high_and_control_bytes() {
        let mut rom = build(0, 0, 0);
        rom[0x134..0x13C].copy_from_slice(&[b'A', 0xC3, 0x07, b'B', 0, b'Z', 0, 0]);
        fix(&mut rom);
        let c = Cartridge::parse(&rom).unwrap();
        assert_eq!(c.header().title, "AB");
    }

    #[test]
    fn rom_only_with_ram_code_has_no_ram() {
        let c = Cartridge::parse(&build(0, 0, 3)).unwrap();
        assert_eq!(c.header().ram_size, 0);
        assert!(c.save_ram().is_empty());
        assert_eq!(
            Cartridge::parse(&build(0, 0, 1)).unwrap_err(),
            CartError::BadRamSize(1)
        );
    }

    #[test]
    fn two_bank_rom_mode_one_high_two_maps_low_window_to_bank_zero() {
        let mut rom = build(1, 0, 0);
        tag(&mut rom);
        let mut c = Cartridge::parse(&rom).unwrap();
        c.write(0x6000, 1);
        c.write(0x4000, 2);
        assert_eq!(tagged(&c, 0x0000), MARK0);
        assert_eq!(tagged(&c, 0x4000), 1);
    }

    #[test]
    fn rom_only_reads_and_ignores_writes() {
        let mut rom = build(0, 0, 0);
        rom[0x0000] = 0x11;
        rom[0x7FFF] = 0x22;
        let mut c = Cartridge::parse(&rom).unwrap();
        c.write(0x2000, 5);
        c.write(0x0000, 0x0A);
        c.write(0xA000, 0x99);
        assert_eq!(c.read(0x0000), 0x11);
        assert_eq!(c.read(0x7FFF), 0x22);
        assert_eq!(c.read(0xA000), 0xFF);
        assert!(c.save_ram().is_empty());
    }

    #[test]
    fn bank_zero_maps_to_one() {
        let mut rom = build(1, 2, 0);
        tag(&mut rom);
        let mut c = Cartridge::parse(&rom).unwrap();
        assert_eq!(tagged(&c, 0x4000), 1);
        c.write(0x2000, 0);
        assert_eq!(tagged(&c, 0x4000), 1);
        c.write(0x2000, 3);
        assert_eq!(tagged(&c, 0x4000), 3);
        c.write(0x2000, 0x20);
        assert_eq!(tagged(&c, 0x4000), 1);
    }

    #[test]
    fn upper_bits_pick_banks_0x20_and_up() {
        let mut rom = build(1, 6, 0);
        tag(&mut rom);
        let mut c = Cartridge::parse(&rom).unwrap();
        c.write(0x4000, 1);
        c.write(0x2000, 2);
        assert_eq!(tagged(&c, 0x4000), 0x22);
        c.write(0x2000, 0);
        assert_eq!(tagged(&c, 0x4000), 0x21);
        c.write(0x4000, 0xFF);
        c.write(0x2000, 0x1F);
        assert_eq!(tagged(&c, 0x4000), 0x7F);
    }

    #[test]
    fn mode_switch_moves_the_low_window() {
        let mut rom = build(1, 6, 0);
        tag(&mut rom);
        rom[0] = 0xAB;
        rom[0x20 * BANK] = 0xCD;
        rom[0x40 * BANK] = 0xEF;
        let mut c = Cartridge::parse(&rom).unwrap();
        c.write(0x4000, 2);
        assert_eq!(c.read(0x0000), 0xAB);
        c.write(0x6000, 1);
        assert_eq!(c.read(0x0000), 0xEF);
        c.write(0x4000, 1);
        assert_eq!(c.read(0x0000), 0xCD);
        c.write(0x6000, 0);
        assert_eq!(c.read(0x0000), 0xAB);
    }

    #[test]
    fn ram_is_off_until_enabled() {
        let rom = build(2, 0, 2);
        let mut c = Cartridge::parse(&rom).unwrap();
        c.write(0xA000, 0x55);
        assert_eq!(c.read(0xA000), 0xFF);
        c.write(0x0000, 0x0A);
        assert_eq!(c.read(0xA000), 0x00);
        c.write(0xA000, 0x55);
        assert_eq!(c.read(0xA000), 0x55);
        c.write(0x0000, 0x1A);
        assert_eq!(c.read(0xA000), 0x55);
        c.write(0x0000, 0x0B);
        assert_eq!(c.read(0xA000), 0xFF);
        c.write(0xA000, 0x66);
        c.write(0x0000, 0x0A);
        assert_eq!(c.read(0xA000), 0x55);
    }

    #[test]
    fn mbc1_without_ram_reads_ff() {
        let mut c = Cartridge::parse(&build(1, 0, 0)).unwrap();
        c.write(0x0000, 0x0A);
        assert_eq!(c.read(0xA000), 0xFF);
    }

    #[test]
    fn ram_banks_follow_mode() {
        let mut c = Cartridge::parse(&build(3, 0, 3)).unwrap();
        c.write(0x0000, 0x0A);
        c.write(0xA000, 0x10);
        c.write(0x4000, 2);
        assert_eq!(c.read(0xA000), 0x10);
        c.write(0x6000, 1);
        assert_eq!(c.read(0xA000), 0x00);
        c.write(0xA000, 0x20);
        c.write(0x4000, 0);
        assert_eq!(c.read(0xA000), 0x10);
        let ram = c.save_ram();
        assert_eq!(ram[0], 0x10);
        assert_eq!(ram[2 * 0x2000], 0x20);
    }

    #[test]
    fn small_ram_wraps_to_one_bank() {
        let mut c = Cartridge::parse(&build(2, 0, 2)).unwrap();
        c.write(0x0000, 0x0A);
        c.write(0x6000, 1);
        c.write(0x4000, 3);
        c.write(0xA010, 0x77);
        assert_eq!(c.save_ram()[0x10], 0x77);
    }

    #[test]
    fn save_round_trip() {
        let mut c = Cartridge::parse(&build(3, 0, 2)).unwrap();
        c.write(0x0000, 0x0A);
        c.write(0xA000, 0x12);
        c.write(0xBFFF, 0x34);
        let save = c.save_ram();
        assert_eq!(save.len(), 0x2000);
        let mut d = Cartridge::parse(&build(3, 0, 2)).unwrap();
        d.load_ram(&save).unwrap();
        d.write(0x0000, 0x0A);
        assert_eq!(d.read(0xA000), 0x12);
        assert_eq!(d.read(0xBFFF), 0x34);
        assert_eq!(d.save_ram(), save);
    }

    #[test]
    fn load_ram_rejects_wrong_length() {
        let mut c = Cartridge::parse(&build(3, 0, 2)).unwrap();
        assert_eq!(
            c.load_ram(&[0; 5]).unwrap_err(),
            CartError::SaveLength {
                expected: 0x2000,
                found: 5
            }
        );
        let mut r = Cartridge::parse(&build(0, 0, 0)).unwrap();
        assert!(r.load_ram(&[]).is_ok());
        assert!(r.load_ram(&[1]).is_err());
    }

    #[test]
    fn two_bank_rom_with_low_126_wraps_to_bank_zero() {
        let mut rom = build(1, 0, 0);
        tag(&mut rom);
        let mut c = Cartridge::parse(&rom).unwrap();
        c.write(0x2000, 126);
        c.write(0x4000, 0);
        assert_eq!(tagged(&c, 0x4000), MARK0);
        c.write(0x6000, 1);
        assert_eq!(tagged(&c, 0x0000), MARK0);
    }

    proptest! {
        #[test]
        fn bank_wrap_for_every_rom_size(
            code in 0u8..=8,
            low in any::<u8>(),
            high in any::<u8>(),
        ) {
            let mut rom = build(1, code, 0);
            tag(&mut rom);
            let mut c = Cartridge::parse(&rom).unwrap();
            c.write(0x2000, low);
            c.write(0x4000, high);
            let low5 = (low & 0x1F) as usize;
            let low5 = if low5 == 0 { 1 } else { low5 };
            let wanted = (((high & 3) as usize) * 32 + low5) % (2usize << code);
            let wanted = if wanted == 0 { MARK0 } else { wanted };
            prop_assert_eq!(tagged(&c, 0x4000), wanted);
            c.write(0x6000, 1);
            let low_wanted = (((high & 3) as usize) * 32) % (2usize << code);
            let low_wanted = if low_wanted == 0 { MARK0 } else { low_wanted };
            prop_assert_eq!(tagged(&c, 0x0000), low_wanted);
        }

        #[test]
        fn parse_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..2000)) {
            let _ = Cartridge::parse(&bytes);
        }

        #[test]
        fn parse_never_panics_with_valid_checksum(
            mut bytes in proptest::collection::vec(any::<u8>(), 0x150..0x200)
        ) {
            fix(&mut bytes);
            let _ = Cartridge::parse(&bytes);
        }

        #[test]
        fn save_ram_round_trip(data in proptest::collection::vec(any::<u8>(), 0x2000)) {
            let mut c = Cartridge::parse(&build(3, 0, 2)).unwrap();
            c.load_ram(&data).unwrap();
            prop_assert_eq!(c.save_ram(), data);
        }
    }
}
