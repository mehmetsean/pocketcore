#![deny(missing_docs)]
//! Browser build of the core. Plain C style exports, fixed buffers, no panics on input.

pub mod demo;
pub mod web;

use std::cell::RefCell;
use web::Web;

thread_local! {
    static WEB: RefCell<Web> = RefCell::new(Web::new());
}

fn with<R>(f: impl FnOnce(&mut Web) -> R) -> R {
    WEB.with(|w| f(&mut w.borrow_mut()))
}

/// ROM input buffer.
#[no_mangle]
pub extern "C" fn pc_rom_ptr() -> *const u8 {
    with(|w| w.rom.as_ptr())
}

/// ROM input size.
#[no_mangle]
pub extern "C" fn pc_rom_cap() -> u32 {
    web::ROM_CAP as u32
}

/// Screen RGBA.
#[no_mangle]
pub extern "C" fn pc_fb_ptr() -> *const u8 {
    with(|w| w.fb.as_ptr())
}

/// Tile sheet RGBA.
#[no_mangle]
pub extern "C" fn pc_tiles_ptr() -> *const u8 {
    with(|w| w.tiles.as_ptr())
}

/// Register slots, u32 each.
#[no_mangle]
pub extern "C" fn pc_regs_ptr() -> *const u32 {
    with(|w| w.regs.as_ptr())
}

/// Load the input buffer.
#[no_mangle]
pub extern "C" fn pc_load(len: u32) -> i32 {
    with(|w| w.load(len as usize) as i32)
}

/// Load the demo.
#[no_mangle]
pub extern "C" fn pc_load_demo() -> i32 {
    with(|w| w.load_demo() as i32)
}

/// Set buttons.
#[no_mangle]
pub extern "C" fn pc_buttons(mask: u32) {
    with(|w| w.set_buttons(mask as u8));
}

/// Run frames.
#[no_mangle]
pub extern "C" fn pc_frames(n: u32) -> i32 {
    with(|w| w.frames(n) as i32)
}

/// Rewind steps.
#[no_mangle]
pub extern "C" fn pc_rewind(steps: u32) -> i32 {
    with(|w| w.rewind(steps as usize) as i32)
}
