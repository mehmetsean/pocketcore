use super::SysBus;
use crate::snapshot::{Loaded, Reader, SnapshotError, Writer};

impl SysBus {
    pub(crate) fn save(&self, w: &mut Writer) {
        w.bytes(&self.mem);
        self.timer.save(w);
        self.ppu.save(w);
        self.apu.save(w);
        self.cgb.save(w);
        self.hdma.save(w);
        w.bytes(&[self.iflag, self.ie, self.dma_reg, self.dma_delay]);
        w.u16(self.dma_src);
        w.u16(self.dma_pos);
        w.bool(self.dma_run);
        w.bool(self.half);
        if let Some(c) = &self.cart {
            c.save(w);
        }
    }

    pub(crate) fn load(&mut self, r: &mut Reader) -> Loaded {
        r.fill(&mut self.mem)?;
        self.timer.load(r)?;
        self.ppu.load(r)?;
        self.apu.load(r)?;
        self.cgb.load(r)?;
        self.hdma.load(r)?;
        self.iflag = r.u8()?;
        self.ie = r.u8()?;
        self.dma_reg = r.u8()?;
        self.dma_delay = r.u8_max(1, "dma delay")?;
        self.dma_src = r.u16()?;
        if self.dma_src & 0xFF != 0 || self.dma_src > 0xDF00 {
            return Err(SnapshotError::Invalid("dma source"));
        }
        self.dma_pos = r.u16_max(160, "dma position")?;
        self.dma_run = r.bool()?;
        if self.dma_run && self.dma_pos == 160 {
            return Err(SnapshotError::Invalid("dma position"));
        }
        self.half = r.bool()?;
        match self.cart.as_mut() {
            Some(c) => c.load(r),
            None => Ok(()),
        }
    }
}
