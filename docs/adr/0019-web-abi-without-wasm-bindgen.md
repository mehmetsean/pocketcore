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
- Calls: `pc_load(len)`, `pc_load_demo()`, `pc_frames(n)`, `pc_rewind(steps)`, `pc_buttons(mask)` and the pointer getters. Every call that can fail returns a status number (`Status` in `web.rs`): each `CartError` kind has its own code, plus too large, nothing loaded, nothing to rewind, snapshot refused and a broken demo source. The page maps numbers to text.
- State lives in a `thread_local` `RefCell`, so the crate has no `unsafe` code. The only `unsafe` is in a test that reads the pointers back.
- The logic lives in a safe `Web` struct that tests call directly. The exports are one-line wrappers.
- The core has no joypad register. The web crate rewrites address 0xFF00 after every instruction from the select bits the program wrote and the held buttons, with its own frame loop instead of `run_frames`. A joypad interrupt and STOP wake are therefore not built.
- Rewind uses `RewindBuffer` with one snapshot every 6 frames and 60 kept. The page calls `pc_rewind(1)` once per tick while the Rewind toggle is on.
- The demo ROM is built inside the crate from `demo/demo.txt` (hex bytes with notes), by the same function the test calls, so no binary ROM file is stored.

## Consequences
Tests in `crates/pocketcore-web/tests` call the `Web` struct and the exports: status codes for every cartridge error, the demo state and pixels after 40 frames (hand-derived values next to a hash pin), the joypad rows, rewind steps and a never-panics property test over random bytes and random code behind a valid header. A panic inside the wasm build would trap the page, so the property test is the guard. The contract is not type checked on the JavaScript side: `scripts/web_check.mjs` drives the real page against the real build.
