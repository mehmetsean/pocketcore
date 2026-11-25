# Design

## Problem
Show low-level skill with a readable, typed, tested emulator core for DMG and CGB hardware, without any ROM in the repo. Full detail is in `docs/spec.md`.

## Constraints
- No ROMs, boot ROMs or firmware in the repo.
- Core has no I/O, no threads, no clock, no randomness.
- All rights reserved license, no copyleft code.

## Options
See `docs/spec.md`: timing model, PPU model and opcode dispatch each list options. ADRs 1 to 3 record the first decisions.

## Chosen design
Workspace with three crates:
- `pocketcore-core`: library, `#![deny(missing_docs)]`.
- `pocketcore-cli`: `src/main.rs` is a thin wrapper; the logic is in the library part (`args`, `machine`, `suite`) so tests can call it. It uses only the standard library. Exit codes: 0 ok, 2 usage, 3 file, 4 bad ROM, 5 bad save.
- `pocketcore-web`: browser build, plain `extern "C"` exports and fixed buffers (ADR 19). The page is in `site/`.

The first commit contained a spike: a six opcode `Cpu` on a flat 64 KB memory, with a test that ran a 9 byte program. A later commit replaced it with the register based CPU described below.

## Spike complexity
Spike step is O(1). Real costs are in the spec.

## CPU base
`Bus` trait with `read`, `write` and `idle`, each one M-cycle. `Cpu::step(&mut bus)` returns M-cycles used. `RamBus` is flat memory for tests. Vectors in `tests/vectors.rs` check registers, memory writes and cycles for chosen opcodes. A sweep covers all LD r,r opcodes. Control flow, stack, CB and DAA are covered in later sections.

## Control flow, CB, DAA
Vectors in `tests/control.rs`, `tests/accum.rs` and `tests/cb.rs` check registers, memory writes and cycles for jumps, calls, stack operations, rotates, DAA and CB opcodes. `tests/common` holds the shared vector harness. Sweeps: all 256 CB opcodes run without halting (`tests/coverage.rs`), shifts and rotates match a bit model for all 256 values, and DAA matches `daa_reference`, a second model in `tests/accum.rs`, for all 256 A values and 8 flag combinations. `tests/coverage.rs` lists the opcodes still missing: the 11 unused bytes.

## Interrupts, HALT, timers
Problem: the CPU needs IME, interrupt dispatch, HALT and timers, and the timers must advance at every bus access.

Design:
- `Bus` gets two default methods: `pending()` (IE and IF, low 5 bits) and `clear_if(bit)`. `RamBus` reads them from 0xFFFF and 0xFF0F. A bus with no interrupts keeps the defaults.
- `Cpu` gets `ime`, `halted`, `locked`, a two step EI delay and a HALT bug flag. `step` checks halt, then dispatch, then runs one opcode. EI sets a delay of 2 and the delay ends after the next instruction. DI clears it. RETI sets IME at once.
- Dispatch costs 5 M-cycles: 2 idle, then a push (1 idle and 2 writes). Lowest set bit wins. Vectors are 0x40, 0x48, 0x50, 0x58, 0x60.
- HALT with IME off and an interrupt pending does not halt, and the next opcode fetch does not advance PC (the HALT bug). Otherwise the CPU idles one M-cycle per step until an interrupt is pending. STOP reads its second byte and then acts as HALT.
- `Timer` keeps a 16 bit system counter that grows by 4 per M-cycle. DIV is the high byte. The timer input is the TAC enable bit AND one counter bit (9, 3, 5 or 7). TIMA counts on each falling edge of that input, so writing DIV or TAC can also count. On overflow TIMA reads 0 for one M-cycle, then TMA loads and the interrupt flag is set.
- `SysBus` is flat memory plus `Timer`, IE and IF. Each read, write and idle does its access and then ticks the timer once (ADR 0002). The timer sees the access before the tick.

Options: catch-up stepping after each instruction was rejected (ADR 0002). A per T-cycle timer was rejected: it needs four ticks per M-cycle for the same edges on bits 3 and up.

Tests: `tests/interrupts.rs` (EI delay, RETI, priority, vectors, HALT, HALT bug, STOP, lock), `tests/timer.rs` (rates, edges, reload, seeded comparison with a bit-level model), `tests/coverage.rs` (all 245 base opcodes run, the 11 unused ones lock) and more hand-written DAA vectors.

Complexity: step, dispatch and timer tick are O(1).

## PPU timing
This covers the timing half of the PPU part 1 item (item 6) in docs/spec.md. Background and window drawing is the other half.

Problem: interrupts and later rendering need line and mode timing, driven by the bus.

Design (ADR 4):
- `Ppu` keeps a dot counter and LY. The mode comes from the dot and LY, so there is no separate state to keep in sync. Registers LCDC, STAT, SCY, SCX, LY, LYC, BGP, OBP0, OBP1, WY and WX are stored; LY is read-only and STAT bits 0 to 2 are read-only. STAT bit 7 reads 1.
- `tick_dot` moves one dot and returns IF bits (bit 0 VBlank, bit 1 STAT). `tick` runs 4 dots for one M-cycle. `SysBus` calls it after each access and maps FF40 to FF45 and FF47 to FF4B. FF46 starts OAM DMA (ADR 6) and FF4D and up stay plain memory. After each tick the bus draws a due line from VRAM with `render_line` (ADR 5); `framebuffer` returns 160x144 shade indices.
- The STAT line is recomputed after each dot and after each register write, and fires only on a rising edge.
- `frames()` counts finished frames (one per VBlank) for later use.
- The PPU starts with the LCD off; no post-boot register state is set yet.

Options: see ADR 4.

Tests: `crates/pocketcore-core/tests/ppu.rs` (mode boundaries at fixed dots, frame length, VBlank once per frame, LYC and STAT, rising edge, LCD off and on, STAT masks, naive model over 3 frames, seeded random pauses, bus wiring) and unit tests in `crates/pocketcore-core/src/ppu.rs`. A proptest property in the same unit tests checks that render_line never panics and writes only its own row of the 160x144 buffer. `tests/dma.rs` runs an HRAM routine during DMA.

Complexity: O(1) per dot.

Open items:
- STAT write bug (DMG) is not implemented.
- Move the seeded pseudo-random loops in tests/ppu.rs to proptest.
- LY reads 153 for all of line 153. Hardware is believed to read 0 from about dot 4; not checked yet.
- STAT bit 5 or LYC=0 enabled before LCD on fires at once. Hardware is believed to differ; this is pinned by a test, not checked on hardware.
- The first line after LCD on and the mode 2 STAT quirk at line 144 are simplified (see ADR 4).

## PPU sprites
This covers the sprite half of the PPU part 2 item (item 7) in docs/spec.md. One mini-ROM golden hash covers a CGB sprite scene; more are planned.

Problem: draw OBJ on each line for DMG, with the 10 per line limit and the priority rules.

Design (ADR 7): `render_line(vram, oam)` draws the background and window, then up to 10 sprites for the line, sorted by X then OAM index. Details and trade-offs are in the ADR.

Tests: `crates/pocketcore-core/src/ppu/sprite_tests.rs` has hand-made vectors for position, enable bit, transparency, palettes, flips, 8x16, BG priority, priority order, the 10 limit and edge clipping, plus a golden hash of a hand-built frame (FNV-1a over the 23,040 shade bytes, with the hash function itself checked against known values). The hash is a regression pin only: it proves the frame did not change, not that it is right. The pixels of that frame are also asserted by hand in `hand_derived_pixels_of_hand_built_frame`, worked out from the rules on paper: the overlap of sprites 0 and 1 (lines 8 to 11), the BG priority sprite 2 (lines 12 to 15, over background color 0 so nothing is hidden), the X flip sprite 1, the Y flip sprite 3 clipped at the bottom (only transparent rows of its flipped tile are visible, so lines 139 to 143 stay 0), the OBP1 sprite 1 and the X flip sprite 4 (lines 70 to 73), plus the two background rows. Sprite property tests (proptest) check that LCDC bit 1 off equals a background only row, that pixels outside sprite spans match a sprites off render, that an 11th sprite on a line changes nothing, and that Y flip applied to a reversed tile returns the original. The proptest in `ppu.rs` now also feeds random OAM and palettes and checks that only the row for LY changes.

Complexity: O(1) per visible line.

Open items:
- Sprite fetch penalties on mode 3 length are not modeled.
- The 10 per line limit and priority are not yet checked against a public test ROM.

## CGB part 1
Problem: run cartridges that set the CGB flag with double speed, banked memory, color palettes and BG attributes, and keep DMG output unchanged.

Design (ADR 16):
- `Cgb` in `cgb.rs` holds the speed flags, VBK, SVBK, VRAM bank 1, WRAM banks 2 to 7 and two `ColorRam` palettes. `SysBus` owns it and routes FF4D, FF4F, FF68 to FF6B and FF70 to it only when the header flag is set. In DMG mode those addresses stay plain memory.
- Bank 0 of VRAM and WRAM banks 0 and 1 stay in the flat `mem`, so DMG paths and OAM DMA read the same bytes as before.
- `Bus::speed_switch` is called by STOP. At double speed `SysBus::tick` still ticks DMA and the timer every M-cycle but ticks the PPU and APU every second one. The APU frame sequencer reads timer bit 13 instead of bit 12.
- `Ppu::render_line_cgb` draws into `framebuffer_rgb` (3 bytes per pixel). `framebuffer` is not written in CGB mode.

Tests: `cgb/tests.rs` (palette index and auto-increment with a property test, bank mapping with a model-based property test, RGB conversion values), `ppu/cgb_tests.rs` (attributes, flips, bank bit, priority, OBJ palette, a property test on row isolation and palette colors, an exact test of all 32 channel values, signed tile addressing, sprite X flip, window, sprite clipping and sprite limit cases) and `sysbus.rs` (STOP in both modes, frame length at both speeds, a mid-run speed switch, banks, DMA, sample count, sequencer rate).

Complexity: O(1) per register access, O(160) per line.

The CLI hash covers the RGB buffer when the header selects CGB mode and the shade buffer otherwise. Open items: post-boot values and the speed switch pause.

## CGB part 2
Problem: copy data into VRAM with FF51 to FF55 and finish the CGB sprite rules.

Design (ADR 17):
- `Hdma` in `hdma.rs` holds the five registers and a block counter and returns the next source and VRAM address. `SysBus` copies the 16 bytes. A general transfer copies all blocks at once and ticks 8 M-cycles per block (16 at double speed). An HBlank transfer copies one block each time `take_line_due` fires, after the CGB line is drawn.
- The sprite rules live in `ppu/cgb_line.rs`: tile bank and palette from the OAM flags, lowest OAM index first, LCDC bit 0 as master priority.

Tests: `hdma/tests.rs` (address masks, counts, cancel, wrap, a property test), `tests/hdma.rs` (bus copy against a plain model, stall length, HBlank dot at line 143 and across the VBlank, double speed, LCD off, restart, cancel, VRAM bank source, DMG mode), two new sprite tests in `ppu/cgb_tests.rs` (`a_hidden_lower_index_sprite_still_blocks_a_higher_index_one` for priority order and `tall_sprite_bank_bit_applies_to_both_halves` for the tile bank), and `cgb_sprite_scene_hash_matches_a_hand_built_picture` in the CLI tests.

Complexity: O(16) per block.

## Snapshot and rewind
Problem: save and restore the whole machine, step back in time and run frames faster.

Design (ADR 18): `snapshot(&Cpu, &SysBus)` and `restore` in `snapshot.rs` write and read plain little-endian bytes. Each struct with private fields has a `save` and `load` pair next to its fields. `RewindBuffer` in `rewind.rs` keeps the newest B snapshots, one per N frames, and a failed rewind keeps its entry. `run_frames` and `fast_forward` in `run.rs` count frames in PPU dots, so CGB double speed runs the same number of PPU frames. The ROM is not stored.

Tests: `tests/snapshot.rs` and `rewind/tests.rs`. Complexity: O(S) for snapshot and restore, memory O(B x S).

## Complexity
Step is O(1) per instruction. Run is O(max steps).

## Web demo
Problem: show the core in a browser with no ROM in the repo, and let a visitor run their own ROM without uploading it.

Constraints: no wasm-bindgen and no npm runtime packages, no external requests, keyboard operable, usable at phone width, no console names or logos.

Options: see ADR 19 (plain exports against wasm-bindgen). Audio was left out of the first page: the core fills a sample buffer, but the page does not play it.

Chosen design:
- `crates/pocketcore-web/src/web.rs` owns the machine, the rewind buffer and four fixed buffers (ROM input, screen, tile sheet, registers). `lib.rs` has the exports.
- `demo/demo.txt` is a hand-assembled original program of under 0x300 bytes: it copies five tiles to VRAM, fills the background map, places two sprites, scrolls the background by one pixel per frame, moves sprite 0 by one pixel per frame, rotates the background palette every 32 frames and moves sprite 1 with the d-pad. `demo.rs` turns the text into a 32 KiB ROM and sets the header checksum.
- `site/index.html`, `app.js` and `style.css`: a 160x144 canvas scaled with CSS, run controls (pause, rewind, fast forward as toggle buttons with `aria-pressed`), a file picker that reads the file in the browser, an on-screen pad, keyboard keys while the screen has focus, and panels for registers, the tile viewer (384 tiles of VRAM bank 0, shaded with BGP) and frame time (the average of the last 60 timed runs, per frame). Every network wait (the wasm fetch) has a 10 second limit that ends in a visible message. The loop runs at most 4 frames per animation frame and drops the rest of a long gap. A trap inside the core stops the loop with a message.
- Complexity: one frame is O(dots) in the core plus O(23,040) for the RGBA copy and O(24,576) for the tile sheet.

Tests: `crates/pocketcore-web/tests/demo.rs`, `never_panics.rs`, `doc_links.rs` and `browser_pins.rs`; `scripts/web_check.mjs` (desktop and phone, axe, overflow, the Tab order by name, Enter and Space on the buttons, the demo button and the file input, keys reaching a register, Escape, pause, fast forward and rewind effects, a long file name, a file over 8 MiB, wasm 404, bad module, timeout and trap cases, all requests recorded through the whole flow).

Known gaps: no disassembly panel and no memory view; no audio output; no joypad interrupt (ADR 19); cartridge RAM is not saved in the browser and the MBC3 clock gets no time; the tile viewer shows bank 0 only.
