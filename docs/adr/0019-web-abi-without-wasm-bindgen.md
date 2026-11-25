# ADR 19: Web interface with plain exports, no wasm-bindgen

Status: accepted

## Context
The demo page runs the core as WebAssembly. The core is a Rust library with no I/O (ADR 1), so a small crate has to wrap it for the browser. The page is plain JavaScript with no build step and no runtime npm packages.

## Options
- wasm-bindgen with a generated JavaScript glue file: typed calls, strings and arrays pass easily. It adds a build tool and a dependency, and a generated file that has to be kept in step with the Rust version.
- Plain `extern "C"` exports with a fixed memory layout: no tool, no generated code, no dependency besides the core. The cost is a hand-written contract: the page reads buffers through pointer getters, and errors travel as numbers.

## Decision
The second option is used, in the crate `pocketcore-web` (`cdylib` and `rlib`).
- Buffers are allocated once and never resized, so a pointer stays valid until the page reloads: the ROM input (8 MiB), the screen as RGBA (160x144x4), the tile sheet as RGBA (128x192x4) and 14 register slots of u32. The page makes a new typed array over `memory.buffer` on every read, because the memory can grow.
- Calls: `pc_load(len)`, `pc_load_demo()`, `pc_frames(n)`, `pc_rewind(steps)`, `pc_buttons(mask)` and the pointer getters. Every call that can fail returns a status number (`Status` in `web.rs`): each `CartError` kind that a load can raise has its own code, plus too large, nothing loaded, nothing to rewind, a catch-all cartridge code (only the save length error maps there, which a load cannot raise) and a broken demo source. A refused snapshot on rewind is reported as nothing to rewind: the snapshots come from the same machine, so the refusal cannot be reached from this crate. The page maps numbers to text.
- State lives in a `thread_local` `RefCell`. `web.rs` and its fields are private behind accessors, and `web.rs` has `#![forbid(unsafe_code)]`. The exports in `lib.rs` use `#[no_mangle]`, which the `unsafe_code` lint counts, so the forbid sits on the module and not on the crate. The only `unsafe` blocks are in a test that reads the pointers back.
- The logic lives in a safe `Web` struct that tests call directly. The exports are one-line wrappers.
- The core has no joypad register. The web crate rewrites address 0xFF00 after every instruction from the select bits the program wrote and the held buttons, with its own frame loop instead of `run_frames`. A joypad interrupt and STOP wake are therefore not built.
- Rewind uses `RewindBuffer` with one snapshot every 6 frames and 60 kept. The page calls `pc_rewind(1)` once per tick while the Rewind toggle is on, so a tick goes back about 6 frames and a full buffer (360 frames, about 6 seconds of play) runs out in about 1 second; `scripts/web_check.mjs` measures the frames and the time. `pc_frames(0)` runs 1 frame and any count above `MAX_SPEED` (16) runs 16. The frame register slot holds the low 32 bits of the frame counter, so it wraps after 4,294,967,296 frames (`frame_slot` is unit tested at the wrap).
- The demo ROM is built inside the crate from `demo/demo.txt` (hex bytes with notes), by the same function the test calls, so no binary ROM file is stored.

## Consequences
Tests in `crates/pocketcore-web/tests` call the `Web` struct and the exports: status codes for every cartridge error, the demo state and pixels after 40 frames (hand-derived values next to a hash pin), the joypad rows, rewind steps and a no-panic property test with random bytes, random header fields (type, ROM and RAM size codes, CGB byte, length), ROM only, MBC1, MBC3 and MBC5 types with random code, random buttons per frame and a rewind and frames cycle. It covers 32 KiB ROMs and a few frames per case, not every input, so the crate does not claim it never panics. A panic inside the wasm build would trap the page; the page catches the trap, shows a message and stops its loop, and `scripts/web_check.mjs` loads a module that traps in a frame run and in a rewind to check this. The contract is not type checked on the JavaScript side: `scripts/web_check.mjs` drives the real page against the real build.
