//! Browser wrapper.
#![forbid(unsafe_code)]
use crate::demo;
use pocketcore_core::{
    CartError, Cartridge, Cpu, RewindBuffer, SnapshotError, SysBus, FRAME_DOTS, HEIGHT, MAX_SPEED,
    WIDTH,
};

/// Max ROM.
pub const ROM_CAP: usize = 8 * 1024 * 1024;
/// Screen bytes.
pub const FB_LEN: usize = WIDTH * HEIGHT * 4;
/// Tile width.
pub const TILE_W: usize = 128;
/// Tile height.
pub const TILE_H: usize = 192;
/// Tile bytes.
pub const TILES_LEN: usize = TILE_W * TILE_H * 4;
/// Register slots.
pub const REGS_LEN: usize = 14;

const REWIND_EVERY: u32 = 6;
const REWIND_SLOTS: usize = 60;
const SHADES: [[u8; 3]; 4] = [
    [232, 240, 216],
    [168, 192, 144],
    [88, 120, 80],
    [32, 56, 32],
];

/// Status codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Status {
    /// Fine.
    Ok = 0,
    /// Too short.
    TooShort = 1,
    /// Header checksum.
    BadChecksum = 2,
    /// ROM code.
    BadRomSize = 3,
    /// RAM code.
    BadRamSize = 4,
    /// Length mismatch.
    RomLength = 5,
    /// Cartridge type.
    Unsupported = 6,
    /// Too large.
    TooLarge = 7,
    /// Nothing loaded.
    NoMachine = 8,
    /// No rewind.
    NoRewind = 9,
    /// Cart error.
    Cart = 10,
    /// Bad demo.
    BadDemo = 11,
    /// Bad snapshot.
    BadSnapshot = 12,
}

impl From<CartError> for Status {
    fn from(e: CartError) -> Status {
        match e {
            CartError::TooShort(_) => Status::TooShort,
            CartError::BadChecksum { .. } => Status::BadChecksum,
            CartError::BadRomSize(_) => Status::BadRomSize,
            CartError::BadRamSize(_) => Status::BadRamSize,
            CartError::RomLength { .. } => Status::RomLength,
            CartError::Unsupported(_) => Status::Unsupported,
            CartError::SaveLength { .. } => Status::Cart,
        }
    }
}

struct Running {
    cpu: Cpu,
    bus: SysBus,
    rewind: RewindBuffer,
}

/// Browser state.
pub struct Web {
    running: Option<Running>,
    rom: Vec<u8>,
    fb: Vec<u8>,
    tiles: Vec<u8>,
    regs: Vec<u32>,
    buttons: u8,
}

impl Default for Web {
    fn default() -> Self {
        Web::new()
    }
}

/// Joypad value.
pub fn joypad(select: u8, buttons: u8) -> u8 {
    let mut low = 0x0F;
    if select & 0x10 == 0 {
        low &= !(buttons & 0x0F);
    }
    if select & 0x20 == 0 {
        low &= !(buttons >> 4);
    }
    0xC0 | (select & 0x30) | low
}

fn run_dots(r: &mut Running, buttons: u8) {
    let mut done: u64 = 0;
    while done < FRAME_DOTS {
        let start = r.cpu.m_cycles;
        let rate = pocketcore_core::cycle_dots(&r.bus);
        r.cpu.step(&mut r.bus);
        done += (r.cpu.m_cycles - start) * rate;
        r.bus.mem[0xFF00] = joypad(r.bus.mem[0xFF00], buttons);
    }
    r.rewind.on_frame(&r.cpu, &r.bus);
}

impl Web {
    /// Empty state.
    pub fn new() -> Web {
        Web {
            running: None,
            rom: vec![0; ROM_CAP],
            fb: vec![0; FB_LEN],
            tiles: vec![0; TILES_LEN],
            regs: vec![0; REGS_LEN],
            buttons: 0,
        }
    }

    /// ROM input.
    pub fn rom(&self) -> &[u8] {
        &self.rom
    }

    /// ROM mutable.
    pub fn rom_mut(&mut self) -> &mut [u8] {
        &mut self.rom
    }

    /// Screen RGBA.
    pub fn fb(&self) -> &[u8] {
        &self.fb
    }

    /// Tile RGBA.
    pub fn tiles(&self) -> &[u8] {
        &self.tiles
    }

    /// Register slots.
    pub fn regs(&self) -> &[u32] {
        &self.regs
    }

    /// Load ROM.
    pub fn load(&mut self, len: usize) -> Status {
        if len > ROM_CAP {
            return Status::TooLarge;
        }
        let cart = match Cartridge::parse(&self.rom[..len]) {
            Ok(c) => c,
            Err(e) => return e.into(),
        };
        let mut bus = SysBus::with_cartridge(cart);
        let _ = bus.ppu.write(0xFF40, 0x91);
        let _ = bus.ppu.write(0xFF47, 0xFC);
        let mut cpu = Cpu::new();
        cpu.regs.a = 0x01;
        cpu.regs.f = 0xB0;
        cpu.regs.c = 0x13;
        cpu.regs.e = 0xD8;
        cpu.regs.h = 0x01;
        cpu.regs.l = 0x4D;
        cpu.regs.sp = 0xFFFE;
        cpu.regs.pc = 0x0100;
        let rewind = RewindBuffer::new(REWIND_EVERY, REWIND_SLOTS);
        self.running = Some(Running { cpu, bus, rewind });
        self.refresh();
        Status::Ok
    }

    /// Load demo.
    pub fn load_demo(&mut self) -> Status {
        self.load_source(demo::SOURCE)
    }

    /// Load source.
    pub fn load_source(&mut self, source: &str) -> Status {
        match demo::build(source) {
            Ok(rom) => {
                self.rom[..rom.len()].copy_from_slice(&rom);
                self.load(rom.len())
            }
            Err(_) => Status::BadDemo,
        }
    }

    /// Button bits.
    pub fn set_buttons(&mut self, mask: u8) {
        self.buttons = mask;
    }

    /// Run frames.
    pub fn frames(&mut self, n: u32) -> Status {
        let buttons = self.buttons;
        let Some(r) = self.running.as_mut() else {
            return Status::NoMachine;
        };
        for _ in 0..n.clamp(1, MAX_SPEED) {
            run_dots(r, buttons);
        }
        self.refresh();
        Status::Ok
    }

    /// Rewind steps.
    pub fn rewind(&mut self, steps: usize) -> Status {
        let Some(r) = self.running.as_mut() else {
            return Status::NoMachine;
        };
        let status = rewind_status(r.rewind.rewind(&mut r.cpu, &mut r.bus, steps));
        if status == Status::Ok {
            self.refresh();
        }
        status
    }

    /// Frame count.
    pub fn frame_count(&self) -> u64 {
        self.running.as_ref().map_or(0, |r| r.bus.ppu.frames())
    }

    /// Snapshots held.
    pub fn rewind_len(&self) -> usize {
        self.running.as_ref().map_or(0, |r| r.rewind.len())
    }

    /// Peek byte.
    pub fn peek(&self, addr: u16) -> Option<u8> {
        let r = self.running.as_ref()?;
        match addr {
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => Some(r.bus.ppu.read(addr)),
            _ => Some(r.bus.mem[addr as usize]),
        }
    }

    fn refresh(&mut self) {
        let Some(r) = self.running.as_ref() else {
            return;
        };
        draw_screen(&r.bus, &mut self.fb);
        draw_tiles(&r.bus, &mut self.tiles);
        let g = &r.cpu.regs;
        let values = [g.a, g.f, g.b, g.c, g.d, g.e, g.h, g.l];
        for (slot, v) in self.regs.iter_mut().zip(values) {
            *slot = v as u32;
        }
        self.regs[8] = g.sp as u32;
        self.regs[9] = g.pc as u32;
        self.regs[10] = r.cpu.ime as u32;
        self.regs[11] = r.cpu.halted as u32;
        self.regs[12] = r.cpu.locked as u32;
        self.regs[13] = frame_slot(r.bus.ppu.frames());
    }
}

/// Rewind result.
pub fn rewind_status(result: Result<bool, SnapshotError>) -> Status {
    match result {
        Ok(true) => Status::Ok,
        Ok(false) => Status::NoRewind,
        Err(_) => Status::BadSnapshot,
    }
}

/// Low bits.
pub fn frame_slot(frames: u64) -> u32 {
    (frames & 0xFFFF_FFFF) as u32
}

fn put(out: &mut [u8], at: usize, rgb: [u8; 3]) {
    out[at] = rgb[0];
    out[at + 1] = rgb[1];
    out[at + 2] = rgb[2];
    out[at + 3] = 255;
}

fn draw_screen(bus: &SysBus, out: &mut [u8]) {
    let color = bus.ppu.framebuffer_rgb();
    let shades = bus.ppu.framebuffer();
    let pixels = (WIDTH * HEIGHT).min(shades.len()).min(out.len() / 4);
    for i in 0..pixels {
        let rgb = if bus.cgb.enabled && color.len() >= (i + 1) * 3 {
            [color[i * 3], color[i * 3 + 1], color[i * 3 + 2]]
        } else {
            SHADES[(shades[i] & 3) as usize]
        };
        put(out, i * 4, rgb);
    }
}

fn draw_tiles(bus: &SysBus, out: &mut [u8]) {
    let bgp = bus.ppu.read(0xFF47);
    for tile in 0..384usize {
        for row in 0..8usize {
            let lo = bus.mem[0x8000 + tile * 16 + row * 2];
            let hi = bus.mem[0x8000 + tile * 16 + row * 2 + 1];
            for px in 0..8usize {
                let bit = 7 - px;
                let id = ((hi >> bit) & 1) << 1 | ((lo >> bit) & 1);
                let shade = (bgp >> (id * 2)) & 3;
                let x = (tile % 16) * 8 + px;
                let y = (tile / 16) * 8 + row;
                put(out, (y * TILE_W + x) * 4, SHADES[shade as usize]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_buffer_matches_screen_size() {
        let bus = SysBus::new();
        assert_eq!(bus.ppu.framebuffer().len(), WIDTH * HEIGHT);
    }

    #[test]
    fn short_output_buffer_is_safe() {
        let bus = SysBus::new();
        let mut out = vec![0u8; 40];
        draw_screen(&bus, &mut out);
        assert!(out.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn rewind_results_map_to_statuses() {
        assert_eq!(rewind_status(Ok(true)), Status::Ok);
        assert_eq!(rewind_status(Ok(false)), Status::NoRewind);
        assert_eq!(
            rewind_status(Err(SnapshotError::BadMagic)),
            Status::BadSnapshot
        );
    }

    #[test]
    fn frame_slot_wraps_at_32_bits() {
        assert_eq!(frame_slot(5), 5);
        assert_eq!(frame_slot(u32::MAX as u64), u32::MAX);
        assert_eq!(frame_slot(u32::MAX as u64 + 1), 0);
        assert_eq!(frame_slot(u32::MAX as u64 + 8), 7);
    }

    #[test]
    fn refused_save_length_is_a_cart_status() {
        let e = CartError::SaveLength {
            expected: 1,
            found: 2,
        };
        assert_eq!(Status::from(e), Status::Cart);
    }
}
