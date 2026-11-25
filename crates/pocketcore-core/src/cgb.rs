use crate::snapshot::{Loaded, Reader, Writer};
/// Palette RAM.
#[derive(Clone, Debug)]
pub struct ColorRam {
    data: [u8; 64],
    spec: u8,
}

impl Default for ColorRam {
    fn default() -> Self {
        ColorRam::new()
    }
}

impl ColorRam {
    /// Zeroed.
    pub fn new() -> ColorRam {
        ColorRam {
            data: [0; 64],
            spec: 0,
        }
    }

    /// Index read.
    pub fn read_spec(&self) -> u8 {
        self.spec | 0x40
    }

    /// Index write.
    pub fn write_spec(&mut self, v: u8) {
        self.spec = v & 0xBF;
    }

    /// Data read.
    pub fn read_data(&self) -> u8 {
        self.data[(self.spec & 0x3F) as usize]
    }

    /// Data write.
    pub fn write_data(&mut self, v: u8) {
        let i = self.spec & 0x3F;
        self.data[i as usize] = v;
        if self.spec & 0x80 != 0 {
            self.spec = 0x80 | ((i + 1) & 0x3F);
        }
    }

    /// Color value.
    pub fn color(&self, pal: u8, id: u8) -> u16 {
        let at = ((pal & 7) * 8 + (id & 3) * 2) as usize;
        (self.data[at] as u16 | (self.data[at + 1] as u16) << 8) & 0x7FFF
    }
}

/// RGB expand.
pub fn rgb888(c: u16) -> [u8; 3] {
    let ch = |v: u16| ((v << 3) | (v >> 2)) as u8;
    [ch(c & 31), ch((c >> 5) & 31), ch((c >> 10) & 31)]
}

/// CGB state.
#[derive(Clone, Debug)]
pub struct Cgb {
    /// CGB flag.
    pub enabled: bool,
    /// Double speed.
    pub double: bool,
    /// Armed.
    pub armed: bool,
    vbk: u8,
    svbk: u8,
    vram1: Vec<u8>,
    wram: Vec<u8>,
    /// BG palettes.
    pub bg: ColorRam,
    /// OBJ palettes.
    pub obj: ColorRam,
}

impl Default for Cgb {
    fn default() -> Self {
        Cgb::new(false)
    }
}

impl Cgb {
    /// New.
    pub fn new(enabled: bool) -> Cgb {
        Cgb {
            enabled,
            double: false,
            armed: false,
            vbk: 0,
            svbk: 0,
            vram1: vec![0; 0x2000],
            wram: vec![0; 6 * 0x1000],
            bg: ColorRam::new(),
            obj: ColorRam::new(),
        }
    }

    /// VRAM bank.
    pub fn vram1(&self) -> &[u8] {
        &self.vram1
    }

    /// WRAM bank.
    pub fn wram_bank(&self) -> usize {
        (self.svbk as usize).max(1)
    }

    /// Speed switch.
    pub fn switch_speed(&mut self) -> bool {
        if !(self.enabled && self.armed) {
            return false;
        }
        self.double = !self.double;
        self.armed = false;
        true
    }

    /// Register read.
    pub fn read_io(&self, addr: u16) -> Option<u8> {
        match addr {
            0xFF4D => Some((self.double as u8) << 7 | 0x7E | self.armed as u8),
            0xFF4F => Some(0xFE | self.vbk),
            0xFF68 => Some(self.bg.read_spec()),
            0xFF69 => Some(self.bg.read_data()),
            0xFF6A => Some(self.obj.read_spec()),
            0xFF6B => Some(self.obj.read_data()),
            0xFF70 => Some(0xF8 | self.svbk),
            _ => None,
        }
    }

    /// Register write.
    pub fn write_io(&mut self, addr: u16, v: u8) -> bool {
        match addr {
            0xFF4D => self.armed = v & 1 != 0,
            0xFF4F => self.vbk = v & 1,
            0xFF68 => self.bg.write_spec(v),
            0xFF69 => self.bg.write_data(v),
            0xFF6A => self.obj.write_spec(v),
            0xFF6B => self.obj.write_data(v),
            0xFF70 => self.svbk = v & 7,
            _ => return false,
        }
        true
    }

    fn slot(&self, addr: u16) -> Option<(bool, usize)> {
        match addr {
            0x8000..=0x9FFF if self.vbk == 1 => Some((true, addr as usize - 0x8000)),
            0xD000..=0xDFFF if self.wram_bank() >= 2 => {
                let at = (self.wram_bank() - 2) * 0x1000 + addr as usize - 0xD000;
                Some((false, at))
            }
            _ => None,
        }
    }

    /// Banked read.
    pub fn read_mem(&self, addr: u16) -> Option<u8> {
        if !self.enabled {
            return None;
        }
        self.slot(addr)
            .map(|(v, at)| if v { self.vram1[at] } else { self.wram[at] })
    }

    /// Banked write.
    pub fn write_mem(&mut self, addr: u16, value: u8) -> bool {
        if !self.enabled {
            return false;
        }
        match self.slot(addr) {
            Some((true, at)) => self.vram1[at] = value,
            Some((false, at)) => self.wram[at] = value,
            None => return false,
        }
        true
    }
}

impl ColorRam {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.bytes(&self.data);
        w.u8(self.spec);
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        r.fill(&mut self.data)?;
        self.spec = r.u8()?;
        Ok(())
    }
}

impl Cgb {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.bool(self.enabled);
        w.bool(self.double);
        w.bool(self.armed);
        w.bytes(&[self.vbk, self.svbk]);
        w.bytes(&self.vram1);
        w.bytes(&self.wram);
        self.bg.save(w);
        self.obj.save(w);
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.enabled = r.bool()?;
        self.double = r.bool()?;
        self.armed = r.bool()?;
        self.vbk = r.u8_max(1, "vram bank")?;
        self.svbk = r.u8_max(7, "wram bank")?;
        r.fill(&mut self.vram1)?;
        r.fill(&mut self.wram)?;
        self.bg.load(r)?;
        self.obj.load(r)
    }
}

#[cfg(test)]
mod tests;
