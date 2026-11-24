use crate::apu::Apu;
use crate::bus::Bus;
use crate::cartridge::Cartridge;
use crate::ppu::Ppu;
use crate::timer::Timer;

/// System bus.
pub struct SysBus {
    /// Bytes.
    pub mem: Vec<u8>,
    /// Timer.
    pub timer: Timer,
    /// PPU.
    pub ppu: Ppu,
    /// APU.
    pub apu: Apu,
    /// Cartridge.
    pub cart: Option<Cartridge>,
    /// Interrupt flags.
    pub iflag: u8,
    /// Interrupt enable.
    pub ie: u8,
    dma_reg: u8,
    dma_src: u16,
    dma_pos: u16,
    dma_delay: u8,
    dma_run: bool,
}

impl SysBus {
    /// Empty.
    pub fn new() -> SysBus {
        SysBus {
            mem: vec![0; 0x10000],
            timer: Timer::new(),
            ppu: Ppu::new(),
            apu: Apu::new(),
            cart: None,
            iflag: 0,
            ie: 0,
            dma_reg: 0xFF,
            dma_src: 0,
            dma_pos: 0,
            dma_delay: 0,
            dma_run: false,
        }
    }

    /// With cartridge.
    pub fn with_cartridge(cart: Cartridge) -> SysBus {
        let mut bus = SysBus::new();
        bus.cart = Some(cart);
        bus
    }

    fn peek(&self, addr: u16) -> u8 {
        match (&self.cart, addr) {
            (Some(c), 0x0000..=0x7FFF | 0xA000..=0xBFFF) => c.read(addr),
            _ => self.mem[addr as usize],
        }
    }

    /// True while DMA is copying and blocks the bus.
    pub fn dma_active(&self) -> bool {
        self.dma_run && self.dma_delay == 0
    }

    fn blocked(&self, addr: u16) -> bool {
        self.dma_active() && !(0xFF80..=0xFFFE).contains(&addr)
    }

    fn dma_tick(&mut self) {
        if !self.dma_run {
            return;
        }
        if self.dma_delay > 0 {
            self.dma_delay -= 1;
            return;
        }
        let b = self.peek(self.dma_src + self.dma_pos);
        self.mem[0xFE00 + self.dma_pos as usize] = b;
        self.dma_pos += 1;
        if self.dma_pos == 160 {
            self.dma_run = false;
        }
    }

    fn tick(&mut self) {
        self.dma_tick();
        if self.timer.tick() {
            self.iflag |= 0x04;
        }
        self.apu.tick(self.timer.div_bit());
        self.iflag |= self.ppu.tick();
        if self.ppu.take_line_due() {
            self.ppu
                .render_line(&self.mem[0x8000..0xA000], &self.mem[0xFE00..0xFEA0]);
        }
    }
}

impl Default for SysBus {
    fn default() -> Self {
        SysBus::new()
    }
}

impl Bus for SysBus {
    fn read(&mut self, addr: u16) -> u8 {
        let v = match addr {
            0xFF46 => self.dma_reg,
            _ if self.blocked(addr) => 0xFF,
            0xFF04..=0xFF07 => self.timer.read(addr),
            0xFF10..=0xFF3F => self.apu.read(addr),
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => self.ppu.read(addr),
            0xFF0F => self.iflag | 0xE0,
            0xFFFF => self.ie,
            _ => self.peek(addr),
        };
        self.tick();
        v
    }

    fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0xFF46 => {
                self.dma_reg = value;
                let hi = if value >= 0xE0 { value - 0x20 } else { value };
                self.dma_src = (hi as u16) << 8;
                self.dma_pos = 0;
                self.dma_delay = 1;
                self.dma_run = true;
            }
            _ if self.blocked(addr) => {}
            0xFF04..=0xFF07 => {
                self.timer.write(addr, value);
                self.apu.watch_div(self.timer.div_bit());
            }
            0xFF10..=0xFF3F => self.apu.write(addr, value),
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => {
                self.iflag |= self.ppu.write(addr, value);
            }
            0xFF0F => self.iflag = value & 0x1F,
            0xFFFF => self.ie = value,
            0x0000..=0x7FFF | 0xA000..=0xBFFF if self.cart.is_some() => {
                if let Some(c) = self.cart.as_mut() {
                    c.write(addr, value);
                }
            }
            _ => self.mem[addr as usize] = value,
        }
        self.tick();
    }

    fn idle(&mut self) {
        self.tick();
    }

    fn pending(&mut self) -> u8 {
        self.ie & self.iflag & 0x1F
    }

    fn clear_if(&mut self, bit: u8) {
        self.iflag &= !(1 << bit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_is_drawn_from_vram_through_the_bus() {
        let mut b = SysBus::new();
        b.mem[0x8010] = 0xFF;
        b.mem[0x8011] = 0xFF;
        b.mem[0x9800] = 1;
        b.write(0xFF47, 0xE4);
        b.write(0xFF40, 0x91);
        for _ in 0..crate::ppu::DOTS_PER_FRAME / 4 {
            b.idle();
        }
        let fb = b.ppu.framebuffer();
        assert_eq!(fb[0], 3);
        assert_eq!(fb[7], 3);
        assert_eq!(fb[8], 0);
        assert_eq!(fb[8 * 160], 0);
        assert_eq!(fb[160 * 144 - 1], 0);
    }

    #[test]
    fn sprite_is_drawn_from_oam_through_the_bus() {
        let mut b = SysBus::new();
        b.mem[0x8010] = 0xFF;
        b.mem[0xFE00] = 16;
        b.mem[0xFE01] = 8;
        b.mem[0xFE02] = 1;
        b.write(0xFF48, 0xE4);
        b.write(0xFF40, 0x82);
        for _ in 0..crate::ppu::DOTS_PER_FRAME / 4 {
            b.idle();
        }
        let fb = b.ppu.framebuffer();
        assert_eq!(fb[0], 1);
        assert_eq!(fb[7], 1);
        assert_eq!(fb[8], 0);
    }

    fn fill(b: &mut SysBus, at: usize) {
        for i in 0..160 {
            b.mem[at + i] = i as u8 + 1;
        }
    }

    #[test]
    fn dma_copies_160_bytes_to_oam() {
        let mut b = SysBus::new();
        fill(&mut b, 0xC000);
        b.write(0xFF46, 0xC0);
        for _ in 0..170 {
            b.idle();
        }
        assert!(!b.dma_active());
        assert_eq!(b.mem[0xFE00], 1);
        assert_eq!(b.mem[0xFE9F], 160);
        assert_eq!(b.mem[0xFEA0], 0);
        assert_eq!(b.read(0xFF46), 0xC0);
    }

    #[test]
    fn dma_copies_one_byte_per_cycle_after_the_write() {
        let mut b = SysBus::new();
        fill(&mut b, 0xC000);
        b.write(0xFF46, 0xC0);
        assert_eq!(b.mem[0xFE00], 0);
        b.idle();
        assert_eq!(b.mem[0xFE00], 1);
        assert_eq!(b.mem[0xFE01], 0);
        for _ in 0..158 {
            b.idle();
        }
        assert!(b.dma_active());
        assert_eq!(b.mem[0xFE9F], 0);
        b.idle();
        assert!(!b.dma_active());
        assert_eq!(b.mem[0xFE9F], 160);
    }

    #[test]
    fn dma_blocks_all_but_hram() {
        let mut b = SysBus::new();
        fill(&mut b, 0xC000);
        b.mem[0xC100] = 0x42;
        b.mem[0xFF80] = 0x55;
        b.write(0xFF46, 0xC0);
        b.idle();
        assert_eq!(b.read(0xC100), 0xFF);
        assert_eq!(b.read(0xFF80), 0x55);
        b.write(0xC100, 0x99);
        b.write(0xFF81, 0x66);
        assert_eq!(b.mem[0xC100], 0x42);
        assert_eq!(b.mem[0xFF81], 0x66);
        for _ in 0..170 {
            b.idle();
        }
        assert_eq!(b.read(0xC100), 0x42);
    }

    #[test]
    fn dma_source_above_df_mirrors_wram() {
        let mut b = SysBus::new();
        fill(&mut b, 0xDE00);
        b.write(0xFF46, 0xFE);
        for _ in 0..170 {
            b.idle();
        }
        assert_eq!(b.mem[0xFE00], 1);
        assert_eq!(b.mem[0xFE9F], 160);
    }

    #[test]
    fn dma_restart_starts_over() {
        let mut b = SysBus::new();
        fill(&mut b, 0xC000);
        fill(&mut b, 0xD000);
        for i in 0..160 {
            b.mem[0xD000 + i] = b.mem[0xD000 + i].wrapping_add(100);
        }
        b.write(0xFF46, 0xC0);
        for _ in 0..50 {
            b.idle();
        }
        b.write(0xFF46, 0xD0);
        for _ in 0..170 {
            b.idle();
        }
        assert_eq!(b.mem[0xFE00], 101);
        assert_eq!(b.mem[0xFE9F], 4);
    }

    fn mbc1_ram_cart() -> Cartridge {
        let mut rom = vec![0u8; 0x10000];
        rom[0x147] = 2;
        rom[0x148] = 1;
        rom[0x149] = 2;
        rom[0x14D] = 0xE2;
        rom[0x0000] = 0x10;
        rom[0x4000] = 0x21;
        rom[0x8000] = 0x32;
        rom[0xC000] = 0x43;
        Cartridge::parse(&rom).unwrap()
    }

    #[test]
    fn cartridge_rom_and_banks_are_mapped() {
        let mut b = SysBus::with_cartridge(mbc1_ram_cart());
        assert_eq!(b.read(0x0000), 0x10);
        assert_eq!(b.read(0x4000), 0x21);
        b.write(0x2000, 2);
        assert_eq!(b.read(0x4000), 0x32);
        b.write(0x2000, 3);
        assert_eq!(b.read(0x4000), 0x43);
        assert_eq!(b.mem[0x4000], 0);
    }

    #[test]
    fn cartridge_ram_goes_through_the_enable_gate() {
        let mut b = SysBus::with_cartridge(mbc1_ram_cart());
        b.write(0xA000, 0x5A);
        assert_eq!(b.read(0xA000), 0xFF);
        b.write(0x0000, 0x0A);
        b.write(0xA000, 0x5A);
        assert_eq!(b.read(0xA000), 0x5A);
        assert_eq!(b.mem[0xA000], 0);
        assert_eq!(b.cart.as_ref().unwrap().save_ram()[0], 0x5A);
    }

    #[test]
    fn work_ram_still_uses_flat_memory_with_a_cartridge() {
        let mut b = SysBus::with_cartridge(mbc1_ram_cart());
        b.write(0xC000, 0x77);
        b.write(0xFF80, 0x88);
        assert_eq!(b.read(0xC000), 0x77);
        assert_eq!(b.read(0xFF80), 0x88);
    }

    #[test]
    fn echo_ram_is_not_mirrored() {
        let mut b = SysBus::with_cartridge(mbc1_ram_cart());
        b.write(0xE000, 0x66);
        assert_eq!(b.read(0xE000), 0x66);
        assert_eq!(b.read(0xC000), 0x00);
    }

    #[test]
    fn dma_reads_the_cartridge() {
        let mut b = SysBus::with_cartridge(mbc1_ram_cart());
        b.write(0xFF46, 0x40);
        for _ in 0..170 {
            b.idle();
        }
        assert_eq!(b.mem[0xFE00], 0x21);
    }

    #[test]
    fn no_cartridge_keeps_flat_rom_area() {
        let mut b = SysBus::new();
        b.write(0x0000, 0x12);
        b.write(0xA000, 0x34);
        assert_eq!(b.read(0x0000), 0x12);
        assert_eq!(b.read(0xA000), 0x34);
    }

    fn setup_length(b: &mut SysBus) {
        b.write(0xFF26, 0x80);
        b.write(0xFF17, 0xF0);
        b.write(0xFF16, 0x3F);
        b.write(0xFF19, 0xC0);
    }

    #[test]
    fn apu_registers_are_reachable_on_the_bus() {
        let mut b = SysBus::new();
        assert_eq!(b.read(0xFF26), 0x70);
        b.write(0xFF26, 0x80);
        b.write(0xFF24, 0x77);
        b.write(0xFF30, 0xA5);
        b.write(0xFF3F, 0x5A);
        assert_eq!(b.read(0xFF24), 0x77);
        assert_eq!(b.read(0xFF30), 0xA5);
        assert_eq!(b.read(0xFF3F), 0x5A);
        assert_eq!(b.read(0xFF2F), 0xFF);
        assert_eq!(b.mem[0xFF24], 0);
        assert_eq!(b.mem[0xFF30], 0);
    }

    #[test]
    fn dma_blocks_apu_registers() {
        let mut b = SysBus::new();
        b.write(0xFF26, 0x80);
        b.write(0xFF46, 0xC0);
        b.idle();
        assert_eq!(b.read(0xFF26), 0xFF);
        b.write(0xFF24, 0x77);
        for _ in 0..170 {
            b.idle();
        }
        assert_eq!(b.read(0xFF24), 0x00);
    }

    #[test]
    fn frame_sequencer_steps_when_div_bit_4_falls() {
        let mut b = SysBus::new();
        setup_length(&mut b);
        assert_eq!(b.read(0xFF26) & 2, 2);
        while b.timer.read(0xFF04) != 0x20 {
            b.idle();
        }
        assert_eq!(b.read(0xFF26) & 2, 0);
    }

    #[test]
    fn one_cycle_before_the_falling_edge_the_channel_is_still_on() {
        let mut b = SysBus::new();
        setup_length(&mut b);
        while b.timer.read(0xFF04) != 0x1F {
            b.idle();
        }
        for _ in 0..63 {
            b.idle();
        }
        assert_eq!(b.read(0xFF26) & 2, 2);
    }

    #[test]
    fn writing_div_while_bit_4_is_high_steps_the_sequencer() {
        let mut b = SysBus::new();
        setup_length(&mut b);
        while b.timer.read(0xFF04) != 0x10 {
            b.idle();
        }
        assert_eq!(b.read(0xFF26) & 2, 2);
        b.write(0xFF04, 0);
        assert_eq!(b.read(0xFF26) & 2, 0);
    }

    #[test]
    fn writing_div_while_bit_4_is_low_does_not_step() {
        let mut b = SysBus::new();
        setup_length(&mut b);
        for _ in 0..100 {
            b.idle();
        }
        b.write(0xFF04, 0);
        assert_eq!(b.read(0xFF26) & 2, 2);
    }

    #[test]
    fn div_write_with_bit_4_high_steps_once_then_waits_a_full_period() {
        let mut b = SysBus::new();
        b.write(0xFF26, 0x80);
        b.write(0xFF17, 0xF0);
        b.write(0xFF16, 0x3E);
        b.write(0xFF19, 0xC0);
        while b.timer.read(0xFF04) != 0x10 {
            b.idle();
        }
        b.write(0xFF04, 0);
        assert_eq!(b.apu.read(0xFF26) & 2, 2);
        for _ in 0..4094 {
            b.idle();
        }
        assert_eq!(b.apu.read(0xFF26) & 2, 2);
        b.idle();
        assert_eq!(b.apu.read(0xFF26) & 2, 0);
    }

    #[test]
    fn div_write_while_the_apu_is_off_does_not_step() {
        let mut b = SysBus::new();
        while b.timer.read(0xFF04) != 0x10 {
            b.idle();
        }
        b.write(0xFF04, 0);
        setup_length(&mut b);
        while b.timer.read(0xFF04) != 0x1F {
            b.idle();
        }
        for _ in 0..63 {
            b.idle();
        }
        assert_eq!(b.apu.read(0xFF26) & 2, 2);
        b.idle();
        assert_eq!(b.apu.read(0xFF26) & 2, 0);
    }

    #[test]
    fn power_on_while_bit_4_is_high_steps_at_the_next_fall() {
        let mut b = SysBus::new();
        while b.timer.read(0xFF04) != 0x10 {
            b.idle();
        }
        setup_length(&mut b);
        assert_eq!(b.apu.read(0xFF26) & 2, 2);
        while b.timer.read(0xFF04) != 0x1F {
            b.idle();
        }
        for _ in 0..63 {
            b.idle();
        }
        assert_eq!(b.apu.read(0xFF26) & 2, 2);
        b.idle();
        assert_eq!(b.apu.read(0xFF26) & 2, 0);
    }

    #[test]
    fn samples_come_out_at_the_set_rate_from_bus_cycles() {
        let mut b = SysBus::new();
        b.apu.set_sample_rate(8000).unwrap();
        for _ in 0..crate::apu::CPU_HZ / 4 / 8 {
            b.idle();
        }
        assert_eq!(b.apu.drain_samples().len(), 2 * 1000);
    }
}
