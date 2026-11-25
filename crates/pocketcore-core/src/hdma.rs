use crate::snapshot::{Loaded, Reader, Writer};
/// HDMA registers.
#[derive(Clone, Debug)]
pub struct Hdma {
    src: u16,
    dst: u16,
    left: u8,
    run: bool,
    hblank: bool,
}

impl Default for Hdma {
    fn default() -> Self {
        Hdma::new()
    }
}

impl Hdma {
    /// Idle.
    pub fn new() -> Hdma {
        Hdma {
            src: 0,
            dst: 0,
            left: 0x7F,
            run: false,
            hblank: false,
        }
    }

    /// Register read.
    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF55 if self.run && self.hblank => self.left,
            0xFF55 => 0x80 | self.left,
            _ => 0xFF,
        }
    }

    /// Register write, true when a general transfer starts.
    pub fn write(&mut self, addr: u16, v: u8) -> bool {
        match addr {
            0xFF51 => self.src = (self.src & 0x00FF) | (v as u16) << 8,
            0xFF52 => self.src = (self.src & 0xFF00) | (v & 0xF0) as u16,
            0xFF53 => self.dst = (self.dst & 0x00FF) | ((v & 0x1F) as u16) << 8,
            0xFF54 => self.dst = (self.dst & 0xFF00) | (v & 0xF0) as u16,
            0xFF55 => return self.start(v),
            _ => {}
        }
        false
    }

    fn start(&mut self, v: u8) -> bool {
        if self.run && self.hblank && v & 0x80 == 0 {
            self.run = false;
            return false;
        }
        self.left = v & 0x7F;
        self.hblank = v & 0x80 != 0;
        self.run = true;
        !self.hblank
    }

    /// Waiting for HBlank.
    pub fn waiting(&self) -> bool {
        self.run && self.hblank
    }

    /// Next 16 byte block, source and VRAM address.
    pub fn take_block(&mut self) -> Option<(u16, u16)> {
        if !self.run {
            return None;
        }
        let block = (self.src, 0x8000 | self.dst);
        self.src = self.src.wrapping_add(16);
        self.dst = (self.dst + 16) & 0x1FF0;
        if self.left == 0 {
            self.run = false;
            self.left = 0x7F;
        } else {
            self.left -= 1;
        }
        Some(block)
    }
}

impl Hdma {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.u16(self.src);
        w.u16(self.dst);
        w.u8(self.left);
        w.bool(self.run);
        w.bool(self.hblank);
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        self.src = r.u16()?;
        self.dst = r.u16_max(0x1FF0, "hdma destination")?;
        self.left = r.u8_max(0x7F, "hdma length")?;
        self.run = r.bool()?;
        self.hblank = r.bool()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
