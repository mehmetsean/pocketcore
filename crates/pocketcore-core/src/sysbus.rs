use crate::apu::Apu;
use crate::bus::Bus;
use crate::cartridge::Cartridge;
use crate::cgb::Cgb;
use crate::hdma::Hdma;
use crate::ppu::Ppu;
use crate::timer::Timer;

mod snap;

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
    /// CGB state.
    pub cgb: Cgb,
    hdma: Hdma,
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
    half: bool,
}

impl SysBus {
    /// Empty.
    pub fn new() -> SysBus {
        SysBus {
            mem: vec![0; 0x10000],
            timer: Timer::new(),
            ppu: Ppu::new(),
            apu: Apu::new(),
            cgb: Cgb::new(false),
            hdma: Hdma::new(),
            cart: None,
            iflag: 0,
            ie: 0,
            dma_reg: 0xFF,
            dma_src: 0,
            dma_pos: 0,
            dma_delay: 0,
            dma_run: false,
            half: false,
        }
    }

    /// With cartridge.
    pub fn with_cartridge(cart: Cartridge) -> SysBus {
        let mut bus = SysBus::new();
        bus.cgb = Cgb::new(cart.header().cgb);
        bus.cart = Some(cart);
        bus
    }

    fn peek(&self, addr: u16) -> u8 {
        if let Some(b) = self.cgb.read_mem(addr) {
            return b;
        }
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
        if self.cgb.double {
            self.half = !self.half;
            if self.half {
                return;
            }
        }
        self.apu.tick(self.seq_bit());
        self.iflag |= self.ppu.tick();
        if self.ppu.take_line_due() {
            let vram = &self.mem[0x8000..0xA000];
            let oam = &self.mem[0xFE00..0xFEA0];
            if self.cgb.enabled {
                let c = &self.cgb;
                self.ppu
                    .render_line_cgb(vram, c.vram1(), oam, &c.bg, &c.obj);
                if self.hdma.waiting() {
                    self.hdma_block();
                }
            } else {
                self.ppu.render_line(vram, oam);
            }
        }
    }

    fn hdma_block(&mut self) -> bool {
        let Some((src, dst)) = self.hdma.take_block() else {
            return false;
        };
        for i in 0..16 {
            let b = self.peek(src.wrapping_add(i));
            if !self.cgb.write_mem(dst + i, b) {
                self.mem[(dst + i) as usize] = b;
            }
        }
        true
    }

    fn hdma_general(&mut self) {
        let mut blocks = 0;
        while self.hdma_block() {
            blocks += 1;
        }
        let per = if self.cgb.double { 16 } else { 8 };
        for _ in 0..blocks * per {
            self.tick();
        }
    }

    fn seq_bit(&self) -> bool {
        if self.cgb.double {
            self.timer.div_bit_fast()
        } else {
            self.timer.div_bit()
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
            0xFF4D | 0xFF4F | 0xFF68..=0xFF6B | 0xFF70 if self.cgb.enabled => {
                self.cgb.read_io(addr).unwrap_or(0xFF)
            }
            0xFF51..=0xFF55 if self.cgb.enabled => self.hdma.read(addr),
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
            0xFF4D | 0xFF4F | 0xFF68..=0xFF6B | 0xFF70 if self.cgb.enabled => {
                self.cgb.write_io(addr, value);
            }
            0xFF51..=0xFF55 if self.cgb.enabled => {
                if self.hdma.write(addr, value) {
                    self.hdma_general();
                }
            }
            0xFF04..=0xFF07 => {
                self.timer.write(addr, value);
                self.apu.watch_div(self.seq_bit());
            }
            0xFF10..=0xFF3F => self.apu.write(addr, value),
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => {
                self.iflag |= self.ppu.write(addr, value);
            }
            0xFF0F => self.iflag = value & 0x1F,
            0xFFFF => self.ie = value,
            0x8000..=0x9FFF | 0xD000..=0xDFFF if self.cgb.write_mem(addr, value) => {}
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

    fn speed_switch(&mut self) -> bool {
        let changed = self.cgb.switch_speed();
        if changed {
            self.half = false;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{Reader, Writer};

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

    fn cgb_cart(flag: u8, program: &[u8]) -> Cartridge {
        let mut rom = vec![0u8; 0x8000];
        rom[0x143] = flag;
        rom[0x100..0x100 + program.len()].copy_from_slice(program);
        let sum = rom[0x134..=0x14C].iter().fold(0u32, |a, b| a + *b as u32);
        rom[0x14D] = ((256 * 64 - 25 - sum) % 256) as u8;
        Cartridge::parse(&rom).unwrap()
    }

    fn cgb_bus() -> SysBus {
        SysBus::with_cartridge(cgb_cart(0x80, &[]))
    }

    #[test]
    fn header_flag_turns_cgb_mode_on() {
        assert!(cgb_bus().cgb.enabled);
        assert!(SysBus::with_cartridge(cgb_cart(0xC0, &[])).cgb.enabled);
        assert!(!SysBus::with_cartridge(cgb_cart(0x00, &[])).cgb.enabled);
        assert!(!SysBus::new().cgb.enabled);
    }

    #[test]
    fn cgb_registers_are_flat_memory_in_dmg_mode() {
        let mut b = SysBus::with_cartridge(cgb_cart(0x00, &[]));
        b.write(0xFF4F, 1);
        b.write(0xFF70, 3);
        b.write(0xFF69, 0x55);
        assert_eq!(b.read(0xFF4F), 1);
        assert_eq!(b.read(0xFF70), 3);
        assert_eq!(b.read(0xFF4D), 0);
        b.write(0x8000, 0x11);
        b.write(0xD000, 0x22);
        assert_eq!(b.mem[0x8000], 0x11);
        assert_eq!(b.mem[0xD000], 0x22);
    }

    #[test]
    fn vram_bank_switch_keeps_both_banks() {
        let mut b = cgb_bus();
        b.write(0x8000, 0xAA);
        b.write(0xFF4F, 1);
        assert_eq!(b.read(0x8000), 0);
        b.write(0x8000, 0xBB);
        assert_eq!(b.read(0x8000), 0xBB);
        assert_eq!(b.read(0xFF4F), 0xFF);
        b.write(0xFF4F, 0);
        assert_eq!(b.read(0x8000), 0xAA);
        assert_eq!(b.mem[0x8000], 0xAA);
        assert_eq!(b.cgb.vram1()[0], 0xBB);
    }

    #[test]
    fn wram_bank_0_maps_to_1_and_c000_never_banks() {
        let mut b = cgb_bus();
        b.write(0xC000, 0x10);
        b.write(0xFF70, 1);
        b.write(0xD000, 0x21);
        b.write(0xFF70, 2);
        b.write(0xD000, 0x32);
        assert_eq!(b.read(0xC000), 0x10);
        b.write(0xFF70, 0);
        assert_eq!(b.read(0xD000), 0x21);
        b.write(0xFF70, 2);
        assert_eq!(b.read(0xD000), 0x32);
        b.write(0xFF70, 7);
        assert_eq!(b.read(0xD000), 0);
        assert_eq!(b.read(0xC000), 0x10);
    }

    #[test]
    fn dma_reads_the_selected_vram_bank() {
        let mut b = cgb_bus();
        b.write(0xFF4F, 1);
        b.write(0x8000, 0x5A);
        b.write(0xFF46, 0x80);
        for _ in 0..170 {
            b.idle();
        }
        assert_eq!(b.mem[0xFE00], 0x5A);
    }

    #[test]
    fn palette_registers_work_through_the_bus() {
        let mut b = cgb_bus();
        b.write(0xFF68, 0x82);
        b.write(0xFF69, 0x1F);
        b.write(0xFF69, 0x00);
        assert_eq!(b.read(0xFF68), 0xC4);
        b.write(0xFF6A, 0x80);
        b.write(0xFF6B, 0x7F);
        assert_eq!(b.read(0xFF6A), 0xC1);
        assert_eq!(b.cgb.bg.color(0, 1), 0x001F);
        assert_eq!(b.cgb.obj.color(0, 0), 0x007F);
    }

    #[test]
    fn cgb_frame_uses_attributes_and_palettes() {
        let mut b = cgb_bus();
        b.mem[0x8010] = 0xFF;
        b.mem[0x9800] = 1;
        b.write(0xFF4F, 1);
        b.write(0x9800, 0x02);
        b.write(0xFF4F, 0);
        b.write(0xFF68, 0x92);
        b.write(0xFF69, 0x1F);
        b.write(0xFF69, 0x00);
        b.write(0xFF40, 0x91);
        for _ in 0..crate::ppu::DOTS_PER_FRAME / 4 {
            b.idle();
        }
        let rgb = b.ppu.framebuffer_rgb();
        assert_eq!(&rgb[0..3], &[255, 0, 0]);
        assert_eq!(&rgb[24..27], &[0, 0, 0]);
    }

    fn run_cart(flag: u8, program: &[u8], steps: usize) -> (crate::cpu::Cpu, SysBus) {
        let mut bus = SysBus::with_cartridge(cgb_cart(flag, program));
        let mut cpu = crate::cpu::Cpu::new();
        cpu.regs.pc = 0x100;
        for _ in 0..steps {
            cpu.step(&mut bus);
        }
        (cpu, bus)
    }

    #[test]
    fn stop_with_the_switch_armed_changes_speed_and_does_not_halt() {
        let (cpu, mut bus) = run_cart(0x80, &[0x3E, 0x01, 0xE0, 0x4D, 0x10, 0x00, 0x3C], 3);
        assert!(!cpu.halted);
        assert!(bus.cgb.double);
        assert_eq!(cpu.regs.pc, 0x106);
        assert_eq!(bus.read(0xFF4D), 0xFE);
    }

    #[test]
    fn stop_without_the_armed_bit_halts_and_keeps_speed() {
        let (cpu, mut bus) = run_cart(0x80, &[0x10, 0x00], 1);
        assert!(cpu.halted);
        assert!(!bus.cgb.double);
        assert_eq!(bus.read(0xFF4D), 0x7E);
    }

    #[test]
    fn stop_in_dmg_mode_halts_and_ignores_the_armed_bit() {
        let (cpu, mut bus) = run_cart(0x00, &[0x3E, 0x01, 0xE0, 0x4D, 0x10, 0x00], 3);
        assert!(cpu.halted);
        assert!(!bus.cgb.double);
        assert_eq!(bus.read(0xFF4D), 1);
    }

    #[test]
    fn wram_banks_2_and_7_do_not_overlap() {
        let mut b = cgb_bus();
        for (bank, v) in [(2u8, 0x22u8), (7, 0x77)] {
            b.write(0xFF70, bank);
            b.write(0xD000, v);
            b.write(0xDFFF, v ^ 0xFF);
        }
        b.write(0xFF70, 2);
        assert_eq!(b.read(0xD000), 0x22);
        assert_eq!(b.read(0xDFFF), 0xDD);
        b.write(0xFF70, 7);
        assert_eq!(b.read(0xD000), 0x77);
        assert_eq!(b.read(0xDFFF), 0x88);
    }

    #[test]
    fn dma_reads_a_banked_wram_source() {
        let mut b = cgb_bus();
        b.write(0xFF70, 3);
        b.write(0xD000, 0x66);
        b.write(0xD09F, 0x99);
        b.write(0xFF46, 0xD0);
        for _ in 0..170 {
            b.idle();
        }
        assert_eq!(b.mem[0xFE00], 0x66);
        assert_eq!(b.mem[0xFE9F], 0x99);
    }

    #[test]
    fn palette_index_63_wraps_through_the_bus() {
        let mut b = cgb_bus();
        b.write(0xFF68, 0xBF);
        b.write(0xFF69, 0x12);
        assert_eq!(b.read(0xFF68), 0xC0);
        b.write(0xFF68, 0x3F);
        assert_eq!(b.read(0xFF69), 0x12);
        b.write(0xFF6A, 0xBF);
        b.write(0xFF6B, 0x34);
        assert_eq!(b.read(0xFF6A), 0xC0);
    }

    fn lcd_on(double: bool) -> SysBus {
        let mut b = cgb_bus();
        if double {
            b.write(0xFF4D, 1);
            assert!(b.speed_switch());
        }
        b.write(0xFF40, 0x80);
        b
    }

    #[test]
    fn vblank_comes_after_144_lines_and_takes_twice_the_cycles_at_double_speed() {
        let normal = 144 * 456 / 4;
        for (double, want) in [(false, normal), (true, 2 * normal)] {
            let mut b = lcd_on(double);
            let mut cycles: i32 = 0;
            while b.ppu.frames() == 0 {
                b.idle();
                cycles += 1;
                assert!(cycles < 100_000);
            }
            assert!(
                (cycles - want).abs() <= 2,
                "double {double} cycles {cycles}"
            );
        }
    }

    #[test]
    fn the_timer_counts_the_same_in_cpu_cycles_at_both_speeds() {
        for double in [false, true] {
            let mut b = lcd_on(double);
            let start = b.timer.read(0xFF04);
            for _ in 0..64 * 3 {
                b.idle();
            }
            assert_eq!(b.timer.read(0xFF04), start.wrapping_add(3));
        }
    }

    #[test]
    fn audio_sample_rate_is_per_real_second_at_double_speed() {
        let mut b = lcd_on(true);
        b.apu.set_sample_rate(8000).unwrap();
        for _ in 0..crate::apu::CPU_HZ / 4 / 8 * 2 {
            b.idle();
        }
        assert_eq!(b.apu.drain_samples().len(), 2 * 1000);
    }

    #[test]
    fn frame_sequencer_keeps_its_real_time_rate_at_double_speed() {
        let mut b = lcd_on(true);
        setup_length(&mut b);
        let mut cycles: i32 = 0;
        while b.read(0xFF26) & 2 != 0 {
            cycles += 1;
            assert!(cycles < 100_000);
        }
        assert!((cycles - 4096).abs() <= 8, "cycles {cycles}");
    }

    fn line_cycles(b: &mut SysBus) -> i32 {
        let ly = |b: &SysBus| b.ppu.read(0xFF44);
        let start = ly(b);
        while ly(b) == start {
            b.idle();
        }
        let next = ly(b);
        let mut n = 0;
        while ly(b) == next {
            b.idle();
            n += 1;
            assert!(n < 1000);
        }
        n
    }

    #[test]
    fn line_length_follows_a_mid_run_speed_switch() {
        let mut b = lcd_on(false);
        for _ in 0..1001 {
            b.idle();
        }
        assert_eq!(line_cycles(&mut b), 114);
        b.write(0xFF4D, 1);
        assert!(b.speed_switch());
        assert_eq!(line_cycles(&mut b), 228);
        b.write(0xFF4D, 1);
        assert!(b.speed_switch());
        assert_eq!(line_cycles(&mut b), 114);
    }

    #[test]
    fn a_speed_switch_restarts_the_half_step() {
        let mut b = lcd_on(true);
        b.write(0xFF4D, 1);
        b.half = true;
        assert!(b.speed_switch());
        assert!(!b.half);
        b.write(0xFF4D, 1);
        assert!(b.speed_switch());
        assert!(b.cgb.double);
        let dot = b.ppu.dot();
        b.idle();
        assert_eq!(b.ppu.dot(), dot);
        b.idle();
        assert_eq!(b.ppu.dot(), dot + 4);
    }

    #[test]
    fn bus_fields_survive_a_round_trip() {
        let mut a = SysBus::new();
        a.half = true;
        a.hdma.write(0xFF55, 0x85);
        a.iflag = 0x15;
        a.ie = 0x0A;
        a.dma_reg = 0xC1;
        a.dma_delay = 1;
        a.dma_src = 0xC100;
        a.dma_pos = 99;
        a.dma_run = true;
        let mut w = Writer(Vec::new());
        a.save(&mut w);
        let mut b = SysBus::new();
        assert_eq!(b.load(&mut Reader::new(&w.0)), Ok(()));
        assert!(b.half);
        assert_eq!(b.hdma.read(0xFF55), 0x05);
        assert_eq!(
            (b.iflag, b.ie, b.dma_reg, b.dma_delay),
            (0x15, 0x0A, 0xC1, 1)
        );
        assert_eq!((b.dma_src, b.dma_pos, b.dma_run), (0xC100, 99, true));
        let fresh = SysBus::new();
        assert!(!fresh.half && !fresh.dma_run);
        assert_eq!(fresh.hdma.read(0xFF55), 0xFF);
    }
}
