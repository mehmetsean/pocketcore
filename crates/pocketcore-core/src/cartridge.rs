use std::fmt;

const HEADER_END: usize = 0x150;
const BANK: usize = 0x4000;
const RAM_BANK: usize = 0x2000;

/// Cartridge errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CartError {
    /// Image shorter than the header.
    TooShort(usize),
    /// Header checksum differs.
    BadChecksum {
        /// Value at 0x14D.
        stored: u8,
        /// Value computed from the header.
        computed: u8,
    },
    /// Unknown ROM size code.
    BadRomSize(u8),
    /// Unknown RAM size code.
    BadRamSize(u8),
    /// Image length differs from the header.
    RomLength {
        /// Length the header declares.
        expected: usize,
        /// Length given.
        found: usize,
    },
    /// Type not supported yet.
    Unsupported(u8),
    /// Save data has the wrong length.
    SaveLength {
        /// RAM size of the cartridge.
        expected: usize,
        /// Length given.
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

/// Cartridge mapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapper {
    /// No mapper.
    RomOnly,
    /// MBC1.
    Mbc1,
}

/// Parsed header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Title text.
    pub title: String,
    /// Type byte at 0x147.
    pub kind: u8,
    /// ROM bytes.
    pub rom_size: usize,
    /// RAM bytes.
    pub ram_size: usize,
}

/// Cartridge with ROM, RAM and mapper state.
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
    /// Parse an image.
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
        let (mapper, has_ram, battery) = match kind {
            0x00 => (Mapper::RomOnly, false, false),
            0x01 => (Mapper::Mbc1, false, false),
            0x02 => (Mapper::Mbc1, true, false),
            0x03 => (Mapper::Mbc1, true, true),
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
            },
            mapper,
            battery,
            rom: rom.to_vec(),
            ram: vec![0; ram_len],
            ram_on: false,
            bank_low: 1,
            bank_high: 0,
            mode: false,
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

    /// True if RAM is battery backed.
    pub fn has_battery(&self) -> bool {
        self.battery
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
        let bank = if self.mode {
            self.bank_high as usize
        } else {
            0
        };
        let banks = self.ram.len().div_ceil(RAM_BANK);
        Some((bank % banks) * RAM_BANK + (addr as usize & (RAM_BANK - 1)))
    }

    /// Read 0x0000 to 0x7FFF or 0xA000 to 0xBFFF.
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
                };
                self.rom[self.rom_index(bank, addr)]
            }
            0xA000..=0xBFFF => match self.ram_index(addr) {
                Some(i) => self.ram[i],
                None => 0xFF,
            },
            _ => 0xFF,
        }
    }

    /// Write 0x0000 to 0x7FFF or 0xA000 to 0xBFFF.
    pub fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x7FFF if self.mapper == Mapper::RomOnly => {}
            0x0000..=0x1FFF => self.ram_on = value & 0x0F == 0x0A,
            0x2000..=0x3FFF => {
                let low = value & 0x1F;
                self.bank_low = if low == 0 { 1 } else { low };
            }
            0x4000..=0x5FFF => self.bank_high = value & 0x03,
            0x6000..=0x7FFF => self.mode = value & 1 == 1,
            0xA000..=0xBFFF => {
                if let Some(i) = self.ram_index(addr) {
                    self.ram[i] = value;
                }
            }
            _ => {}
        }
    }

    /// Copy of cartridge RAM.
    pub fn save_ram(&self) -> Vec<u8> {
        self.ram.clone()
    }

    /// Replace cartridge RAM.
    pub fn load_ram(&mut self, data: &[u8]) -> Result<(), CartError> {
        if data.len() != self.ram.len() {
            return Err(CartError::SaveLength {
                expected: self.ram.len(),
                found: data.len(),
            });
        }
        self.ram.copy_from_slice(data);
        Ok(())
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

    fn tag(rom: &mut [u8]) {
        for bank in 0..rom.len() / BANK {
            if bank != 0 {
                rom[bank * BANK] = (bank & 0xFF) as u8;
                rom[bank * BANK + 1] = (bank >> 8) as u8;
            }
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
            Cartridge::parse(&build(0x13, 0, 0)).unwrap_err(),
            CartError::Unsupported(0x13)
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
        let e = CartError::BadRomSize(9);
        assert_eq!(e.to_string(), "unknown ROM size code 0x09");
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
            prop_assert_eq!(tagged(&c, 0x4000), wanted);
            c.write(0x6000, 1);
            let low_wanted = (((high & 3) as usize) * 32) % (2usize << code);
            let got = if low_wanted == 0 { 0 } else { tagged(&c, 0x0000) };
            prop_assert_eq!(got, low_wanted);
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
