//! Machine wrapper for the browser.
use crate::demo;
use pocketcore_core::{
    CartError, Cartridge, Cpu, RewindBuffer, SysBus, FRAME_DOTS, HEIGHT, MAX_SPEED, WIDTH,
};

/// Largest ROM taken.
pub const ROM_CAP: usize = 8 * 1024 * 1024;
/// RGBA bytes of the screen.
pub const FB_LEN: usize = WIDTH * HEIGHT * 4;
/// Tile sheet width.
pub const TILE_W: usize = 128;
/// Tile sheet height.
pub const TILE_H: usize = 192;
/// RGBA bytes of the tile sheet.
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
    /// Image too short.
    TooShort = 1,
    /// Header checksum.
    BadChecksum = 2,
    /// ROM size code.
    BadRomSize = 3,
    /// RAM size code.
    BadRamSize = 4,
    /// Length mismatch.
    RomLength = 5,
    /// Cartridge type.
    Unsupported = 6,
    /// Over the cap.
    TooLarge = 7,
    /// Nothing loaded.
    NoMachine = 8,
    /// Nothing to go back to.
    NoRewind = 9,
    /// Snapshot refused.
    BadSnapshot = 10,
    /// Other cartridge error.
    Cart = 11,
    /// Demo source bad.
    BadDemo = 12,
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
            _ => Status::Cart,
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
    /// ROM input.
    pub rom: Vec<u8>,
    /// Screen RGBA.
    pub fb: Vec<u8>,
    /// Tile sheet RGBA.
    pub tiles: Vec<u8>,
    /// Register slots.
    pub regs: Vec<u32>,
    buttons: u8,
}

impl Default for Web {
    fn default() -> Self {
        Web::new()
    }
}

/// Joypad register value.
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

    /// Load the first len bytes of the input.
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

    /// Load the demo.
    pub fn load_demo(&mut self) -> Status {
        match demo::build(demo::SOURCE) {
            Ok(rom) => {
                self.rom[..rom.len()].copy_from_slice(&rom);
                self.load(rom.len())
            }
            Err(_) => Status::BadDemo,
        }
    }

    /// Button bits: right, left, up, down, A, B, select, start.
    pub fn set_buttons(&mut self, mask: u8) {
        self.buttons = mask;
    }

    /// Run frames, capped at the speed limit.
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

    /// Go back by saved steps.
    pub fn rewind(&mut self, steps: usize) -> Status {
        let Some(r) = self.running.as_mut() else {
            return Status::NoMachine;
        };
        let result = r.rewind.rewind(&mut r.cpu, &mut r.bus, steps);
        match result {
            Ok(true) => {
                self.refresh();
                Status::Ok
            }
            Ok(false) => Status::NoRewind,
            Err(_) => Status::BadSnapshot,
        }
    }

    /// Finished frames, 0 when idle.
    pub fn frame_count(&self) -> u64 {
        self.running.as_ref().map_or(0, |r| r.bus.ppu.frames())
    }

    /// Snapshots held.
    pub fn rewind_len(&self) -> usize {
        self.running.as_ref().map_or(0, |r| r.rewind.len())
    }

    /// Read a byte without side effects.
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
        self.regs[13] = r.bus.ppu.frames() as u32;
    }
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
    for i in 0..WIDTH * HEIGHT {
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
