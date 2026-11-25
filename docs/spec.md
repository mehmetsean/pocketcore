# pocketcore spec (v0.1)

Status: spec items 0 to 13 are built. Item 14 is partly done: the notices and the self-test results are in, and a run of public test ROMs is planned. Planned items are marked in each section, and limits are in the README under Honest limits.

Crate name: pocketcore. Fallback name: dotmatrixcore. A name is free when `cargo search <name>` lists no crate with that exact name. Record the run date and result in the PR description, not here.

## Problem
A from-scratch emulator of the 1989 DMG handheld and its CGB successor is a bounded way to practice low-level work: timing, memory maps, graphics and tests against a public standard, because public test ROMs give a pass or fail anyone can run. Other free emulators already exist for players, so pocketcore does not compete on features. It aims to be readable, typed, tested without ROMs in the repo, and measured. Planned check: open `docs/results.md` and rerun `scripts/run_suites.sh` against your own copy of the test ROMs.

## Users
- Reader: an engineer who reads the README first, then one module in depth.
- Secondary: a developer who wants a small, documented core to study.
- Commercial use needs a paid license, see LICENSE.

## Stack choice
Rust, edition 2021, stable toolchain. Core is a library crate with no I/O, no threads and no global state (std only, `no_std` friendly where cheap), so the same core serves tests, a CLI and a web build; a Mac app is planned. Swift core was not chosen: macOS CI runners cost more minutes than Linux runners. A small first spike ran a hand-written program headless to confirm the plan; the real CPU base replaced it.

## MVP scope (in this order)
1. Headless core crate `pocketcore-core`: SM83 CPU (all 245 base and 256 CB opcodes, interrupts, HALT, the HALT bug, EI delay), memory bus with OAM DMA, timers (DIV, TIMA, falling-edge behavior), post-boot register state set directly (no boot ROM, no logo bitmap).
2. Cartridge: header parse, ROM only, MBC1, MBC3 (with RTC), MBC5, battery RAM save and load as plain bytes.
3. PPU (DMG): modes 0 to 3, line timing, background, window, sprites with the 10 per line limit, STAT interrupts, framebuffer of 160x144 shade indices.
4. APU: four channels, frame sequencer, sample buffer out (no audio device in core).
5. CGB: double speed, VRAM and WRAM banking, color palettes, HDMA, BG attributes, sprite priority.
6. Thin frontends: `pocketcore-cli` (headless runner, test ROM reporter, benchmark) and the web demo (`pocketcore-web` and `site/`, a wasm canvas) are built. A desktop frontend (small native window with audio) is planned as the Mac app in v0.2. Web came first, since the demo runs in any browser and `scripts/web_check.mjs` can check it.
7. Extras after the core passes its suites: save states, rewind and fast forward are built as library calls (ADR 18); the web demo has a debugger view with registers, a tile viewer and frame time (ADR 19); a disassembly panel and a memory view are planned.

## Non-goals
No boot ROM, no Nintendo logo data, no commercial ROMs anywhere (repo, CI, demo, screenshots). No ROM downloading, library or index features. No Super Game Boy, no GBA, no link cable over a network, no JIT, no netplay, no cheats database. No iOS or App Store work in v0.1. No console names or logos in the product name, icon or art. Not cycle-exact at the sub-dot level of every undocumented behavior; failing cases are listed in results.md.

## Design options and choice
- Timing model: (a) step CPU, then catch up other units by the cycles used; (b) tick every component each M-cycle from the bus on each memory access. Chosen (b): the bus advances timers, PPU and DMA at each access, which is what mem_timing and the Mooneye tests need. Cost is speed, measured in the benchmark.
- PPU: (a) scanline renderer; (b) dot-stepped state machine with a pixel FIFO. Start with (a) timed by dots, and move to (b) only if cgb-acid2 or Mooneye PPU tests need it. ADR records the result.
- Opcode dispatch: match on opcode with small inlined helpers, versus table of function pointers, versus generated code. Chosen for now: match. A comparison with a function table is planned and not done.
- Errors: typed `Result` for cartridge parsing and save loading; a property test runs random memory images through the CPU and the web crate has its own no-panic tests (see ADR 19); neither is a proof for every input.
- API: `GameBoy::new(rom: &[u8]) -> Result<GameBoy, CartError>`, `step_frame()` and `set_buttons()` are planned; the `GameBoy` type is not built, and the web crate wraps the core in its own `Web` struct (ADR 19). Built: `framebuffer()` and `apu.drain_samples()` on `SysBus`, `save_ram()`, `snapshot(&Cpu, &SysBus)`, `restore(&mut Cpu, &mut SysBus, &[u8])`, `run_frames`, `fast_forward` and `RewindBuffer` (ADR 18). Public items are documented and `#![deny(missing_docs)]`.

## Complexity
Per M-cycle cost is O(1) for CPU, bus, timers and DMA, O(1) amortized for PPU dot work, O(1) per audio sample. A frame is 70,224 dots (17,556 M-cycles). Rewind stores one snapshot per N frames in a ring buffer, memory O(B x S) for B buffered snapshots of size S. S is 121,713 bytes for a DMG machine with no cartridge (`docs/benchmark.md`); there is no delta compression. Snapshot and restore are O(S).

## Benchmark
`cargo bench` (a plain std timer, ADR 14) and `scripts/bench.sh`, reporting median of 5 runs on the machine named in the output:
- Baseline N1: a deliberately naive interpreter in `crates/pocketcore-cli/benches/naive.rs` (one `Vec<u8>` memory, no bus ticking, CPU only, table of boxed closures). It shows the cost of exact timing. The benchmark does not measure a dispatch gain.
- Metrics: CPU-only instructions per second on a fixed synthetic program (hand-assembled in the bench file, no ROM) and full-system frames per second on that program with the PPU on are measured. Snapshot time, restore time and snapshot size are measured; rewind memory per 10 seconds is computed from the snapshot size.
- Result goes to docs/benchmark.md with CPU model, rustc version and command. No timing limits in CI; CI only checks that the bench builds. README quotes only numbers produced by the script.

## Test plan (ROM-free repo)
Policy: no ROM, boot ROM or test ROM bytes are committed. No test ROM is bundled. Each suite's license is checked and recorded in THIRD_PARTY_NOTICES.md before any of its ROMs are named as supported. THIRD_PARTY_NOTICES.md lists them as external, user-supplied.
- Hand-written instruction vectors: JSON-like Rust tables of (initial state, bytes, expected registers, flags, memory writes, cycles) for every opcode, written by hand from the public Pan Docs behavior. Not copied from any third-party vector set.
- Property tests (proptest): no panic for any 64 KB random memory image run for 10,000 steps; INC then DEC restores a register and the right flags; ADD then SUB round trip on A; PUSH then POP round trip; DAA matches a slow reference for all A, flag inputs; snapshot then restore then run equals running straight through (determinism); same seed bytes give identical framebuffer hashes; cartridge bank wrap-around for every MBC and ROM size; save RAM round trip; PPU never writes outside the 160x144 buffer; timer falling-edge model equals a naive bit-level model.
- Unit tests: header checksum and size validation (reject bad input with typed errors), MBC1 mode switch, MBC3 RTC latch, MBC5 9-bit bank, interrupt priority, HALT bug, OAM DMA bus blocking, STAT blocking quirk, CGB palette auto-increment.
- Hand-assembled mini ROMs built in test code (a few bytes in a Rust array, not a file) for end-to-end checks such as a loop that writes a tile and expects a framebuffer hash.
- Local-only suite runner: `scripts/run_suites.sh /path/to/your/test-roms` runs the Blargg and Mooneye ROMs the user supplies, using the serial output or the Mooneye register signature, and prints a pass table in `docs/results.md` format. The acid2 ROMs need a picture comparison and are planned. A missing folder returns the file exit code; `--skip-missing` skips with exit 0. CI does not run it. Pinned file hashes in `scripts/suites.sha256` are planned to let anyone confirm they have the same ROMs; the file has no hashes yet, and the hash list is planned to contain no ROM data.
- Regression: golden framebuffer hashes exist for a few hand-built pictures, golden audio hashes are planned; every fixed bug adds a case. A cargo-fuzz target for cartridge parse exists and has not been run yet. A CPU step target and a short CI run are planned.
- CI runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `scripts/selftest_suite.sh` and `cargo bench -p pocketcore-cli --no-run`. `cargo doc` with warnings denied is run locally. The wasm build runs in CI on the public runner, and on the private self-hosted runner only when `WASM_TOOLCHAIN_BIN` is set there. `cargo doc` in CI, cargo-deny for licenses and the browser check in CI are planned; the browser check runs locally (`scripts/web_check.mjs`).

## Demo plan
Static page in `site/`, wasm build of the core with a canvas, keyboard and touch controls. It has no ROM: it ships a tiny hand-assembled homebrew-style program written for this repo (under 0x300 bytes, source in `demo/`, all rights reserved, bytes built from text by a function in the web crate) showing sprites, scrolling and a palette cycle (a tone is planned). A file picker reads a file the user picks; it never leaves the browser (the page has a CSP that limits connections to its own origin, and the browser check reads it). Panels: registers, tile viewer and frame time are built; disassembly is planned. Banner: "Demo program is original. Load only ROMs you own." Labels on every control, keyboard operable, works on a phone. `scripts/web_check.mjs` prints RESULT: PASS at desktop and phone sizes. Two PNG screenshots of the demo program are under docs/screenshots, cleaned with png_meta.py.

## Build order (one feature each, under about 800 lines)
0. Scaffold: Cargo workspace, LICENSE, README stub, CI, spec, design doc, ADRs 1 to 3, spike running a hand-written program headless.
1. Registers, flags, bus trait, and the load, store and ALU opcodes with the vector harness.
2. Control flow, stack, CB-prefixed opcodes, DAA, rest of the vector tables; all 501 opcodes covered by a coverage test.
3. Interrupts, HALT, EI delay, timers with the falling-edge model, bus-driven cycle ticking.
4. Cartridge header, ROM only, MBC1, battery RAM; typed errors; fuzz target.
5. MBC3 with RTC and MBC5; save RAM round trip.
6. PPU part 1: modes, line timing, STAT, background and window to a framebuffer; OAM DMA.
7. PPU part 2: sprites, priority, per-line limits, mini-ROM golden hashes.
8. Headless CLI, test ROM runner script, results table, benchmark baseline N1 and bench report.
9. APU: channels 1 to 4, frame sequencer, sample output.
10. CGB part 1: double speed, banking, color palettes, BG attributes.
11. CGB part 2: HDMA, sprite rules, CGB-mode results.
12. Snapshot, restore, rewind ring buffer, fast forward; determinism property test.
13. Web frontend and demo page with debugger panels, browser check, screenshots.
14. Docs, THIRD_PARTY_NOTICES.md, results.md, release v0.1.0. Done: notices, results.md with a self-test run of the runner, release. Waiting: a run of public test ROMs from a folder the owner supplies after checking their licenses. (Mac app is a separate spec.)

## ADR list
These are the initial decisions. The numbers are not the file numbers in `docs/adr/`.

1. Rust core as a library crate with no I/O; frontends are separate crates.
2. Bus-driven ticking at every memory access over catch-up stepping.
3. No boot ROM: set post-boot state directly; no logo data.
4. Scanline PPU timed by dots first; FIFO only if tests demand it.
5. Match-based opcode dispatch; a comparison with a function table is planned.
6. ROM-free repo: hand-written vectors and mini ROMs; suites run from a user folder, and pinned hashes are planned.
7. Typed errors for input; random-input tests look for panics, they do not rule them out.
8. Deterministic core: no clock, no randomness, no threads inside it.
9. Snapshot format versioned and little-endian, plain bytes, no serde dependency in core (repo ADR 18).
10. Web frontend first (repo ADR 19); native Mac app deferred.

## License
All rights reserved by Mehmet Tuzunkan. LICENSE is an exact copy of prompts/LICENSE_TEMPLATE.txt with the creation year. Cargo metadata: `license = "LicenseRef-Proprietary"` (Cargo has no `license-files` key, and setting `license-file` as well makes cargo warn), `publish = false` until Mehmet decides on crates.io. README License section with the standard text and the LinkedIn link. No GPL or other copyleft code copied or linked; reference only public documentation (Pan Docs and similar) and note it in THIRD_PARTY_NOTICES.md with each dependency's own license. cargo-deny is planned to block copyleft dependencies. Outside code contributions are not accepted; bug reports by issue are fine.

## Liability
README and demo footer: "Not affiliated with or endorsed by Nintendo. Trademarks belong to their owners. No ROMs, boot ROMs or firmware are included or downloaded; use only software you own or that is freely licensed. Provided as is, no warranty." Technical docs say "DMG and CGB hardware". No console names, logos, logo bitmaps or boot code in the name, icon, art or store text. Test ROM licenses recorded in THIRD_PARTY_NOTICES.md; unverified ones stay external.

## Honest limits
Does not pass every Mooneye test; the results table is planned to show each pass and fail with the reason once public test ROMs are run. It has not been compared with other emulators for accuracy. Audio accuracy is approximate in v0.1. Speed numbers come from one machine.
