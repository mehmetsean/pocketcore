# pocketcore spec (v0.1)

Repository and crate name: pocketcore (crates.io and PyPI availability is not yet checked, and neither is the repo path mehmetsean/pocketcore; do both in PR 0). Fallback name: dotmatrixcore. The name carries no console trademark. Check: `cargo search pocketcore` finds nothing.

## Problem
Hiring managers for systems, embedded and performance roles ask for proof of low-level skill: timing, memory maps, graphics, tests against a public standard. A from-scratch emulator of the 1989 DMG handheld and its CGB successor is a bounded way to show it, because public test ROMs give a pass or fail anyone can run. Free emulators (SameBoy, mGBA, Gambatte, Delta) already serve players, so pocketcore does not compete on features. It competes on being readable, typed, tested without ROMs in the repo, and measured. Check: open `docs/results.md` and rerun `scripts/run_suites.sh` against your own copy of the test ROMs.

## User and buyer
- Reader: a hiring manager or senior engineer who spends two minutes on the repo, then maybe an hour on one module. Wants a short README, a pass table, CI badge, clean module boundaries and honest limits.
- Secondary: a developer who wants a small, documented core to study.
- Payer: none expected. See money path.

## Stack choice
Rust, edition 2021, stable toolchain. Core is a library crate with no I/O, no threads and no global state (std only, `no_std` friendly where cheap), so the same core serves tests, a CLI, a web build and a Mac app. Swift core was rejected: ARC and exclusivity checks in the hot loop, macOS-only CI, weaker systems signal. A 1-day spike in PR 0 runs a hand-written program headless to confirm the plan.

## MVP scope (in this order)
1. Headless core crate `pocketcore-core`: SM83 CPU (all 245 base and 256 CB opcodes, interrupts, HALT, the HALT bug, EI delay), memory bus with OAM DMA, timers (DIV, TIMA, falling-edge behavior), joypad, serial stub, post-boot register state set directly (no boot ROM, no logo bitmap).
2. Cartridge: header parse, ROM only, MBC1, MBC3 (with RTC), MBC5, battery RAM save and load as plain bytes.
3. PPU (DMG): modes 0 to 3, line timing, background, window, sprites with the 10 per line limit, STAT interrupts, framebuffer of 160x144 shade indices.
4. APU: four channels, frame sequencer, sample buffer out (no audio device in core).
5. CGB: double speed, VRAM and WRAM banking, color palettes, HDMA, BG attributes, sprite priority.
6. Thin frontends: `pocketcore-cli` (headless runner, test ROM reporter, benchmark) and one of web (wasm canvas) or desktop (small native window with audio). Web first, since the demo runs in any browser and CI can check it. The Mac app is v0.2.
7. Extras after the core passes its suites: save states, rewind, fast forward, debugger view (registers, disassembly, memory, tile viewer).

## Non-goals
No boot ROM, no Nintendo logo data, no commercial ROMs anywhere (repo, CI, demo, screenshots). No ROM downloading, library or index features. No Super Game Boy, no GBA, no link cable over a network, no JIT, no netplay, no cheats database. No iOS or App Store work in v0.1. No console names or logos in the product name, icon or art. Not cycle-exact at the sub-dot level of every undocumented behavior; failing cases are listed in results.md.

## Design options and choice
- Timing model: (a) step CPU, then catch up other units by the cycles used; (b) tick every component each M-cycle from the bus on each memory access. Chosen (b): the bus advances timers, PPU and DMA at each access, which is what mem_timing and the Mooneye tests need. Cost is speed, measured in the benchmark.
- PPU: (a) scanline renderer; (b) dot-stepped state machine with a pixel FIFO. Start with (a) timed by dots, and move to (b) only if cgb-acid2 or Mooneye PPU tests need it. ADR records the result.
- Opcode dispatch: match on opcode with small inlined helpers, versus table of function pointers, versus generated code. Chosen: match, measured against the table in the benchmark.
- Errors: typed `Result` for cartridge parsing and save loading; the CPU never panics on any byte input (property test).
- API: `GameBoy::new(rom: &[u8]) -> Result<GameBoy, CartError>`, `step_frame()`, `framebuffer()`, `drain_audio()`, `set_buttons()`, `save_ram()`, `snapshot()` and `restore()`. Public items are documented and `#![deny(missing_docs)]`.

## Complexity
Per M-cycle cost is O(1) for CPU, bus, timers and DMA, O(1) amortized for PPU dot work, O(1) per audio sample. A frame is 70,224 dots (17,556 M-cycles). Rewind stores one snapshot per N frames in a ring buffer, memory O(B x S) for B buffered snapshots of size S (about 40 KB each for DMG, compressed with a simple delta). Snapshot and restore are O(S).

## Benchmark
`cargo bench` (criterion) and `scripts/bench.sh`, reporting median of 5 runs on the machine named in the output:
- Baseline N1: a deliberately naive interpreter in `benches/naive.rs` (one `Vec<u8>` memory, no bus ticking, CPU only, table of boxed closures). It shows the cost of exact timing and the gain of the chosen dispatch.
- Metrics: CPU-only instructions per second on a fixed synthetic program (hand-assembled in the bench file, no ROM), full-system frames per second on that program with the PPU on, snapshot and restore time, rewind memory per 10 seconds.
- Result goes to docs/benchmark.md with CPU model, rustc version and command. No timing limits in CI; CI only checks that the bench builds. README quotes only numbers produced by the script.

## Test plan (ROM-free repo)
Policy: no ROM, boot ROM or test ROM bytes are committed. Mooneye is MIT and dmg-acid2 shows MIT on GitHub, but licenses for cgb-acid2 and Blargg ROMs are unverified, so none are bundled. THIRD_PARTY_NOTICES.md lists them as external, user-supplied.
- Hand-written instruction vectors: JSON-like Rust tables of (initial state, bytes, expected registers, flags, memory writes, cycles) for every opcode, written by hand from the public Pan Docs behavior. Not copied from any third-party vector set.
- Property tests (proptest): no panic for any 64 KB random memory image run for 10,000 steps; INC then DEC restores a register and the right flags; ADD then SUB round trip on A; PUSH then POP round trip; DAA matches a slow reference for all A, flag inputs; snapshot then restore then run equals running straight through (determinism); same seed bytes give identical framebuffer hashes; cartridge bank wrap-around for every MBC and ROM size; save RAM round trip; PPU never writes outside the 160x144 buffer; timer falling-edge model equals a naive bit-level model.
- Unit tests: header checksum and size validation (reject bad input with typed errors), MBC1 mode switch, MBC3 RTC latch, MBC5 9-bit bank, interrupt priority, HALT bug, OAM DMA bus blocking, STAT blocking quirk, CGB palette auto-increment.
- Hand-assembled mini ROMs built in test code (a few bytes in a Rust array, not a file) for end-to-end checks such as a loop that writes a tile and expects a framebuffer hash.
- Local-only suite runner: `scripts/run_suites.sh /path/to/your/test-roms` runs Blargg, Mooneye and the acid2 ROMs the user supplies, using the serial output or the Mooneye register signature, and writes a pass table to `docs/results.md` format. Skips cleanly when the folder is missing. Ignored by CI unless a maintainer sets the path. Pinned file hashes in `scripts/suites.sha256` let anyone confirm they have the same ROMs; the hash list contains no ROM data.
- Regression: golden framebuffer and audio hashes for the mini ROMs; every fixed bug adds a case. Fuzz target (cargo-fuzz) on cartridge parse and CPU step, run locally and for a short time in CI.
- CI: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `cargo doc` with warnings denied, wasm build, cargo-deny for licenses, the browser check for the demo.

## Demo plan
Static page in `site/`, wasm build of the core with a canvas, keyboard and touch controls. It has no ROM: it ships a tiny hand-assembled homebrew-style program written for this repo (a few hundred bytes, source in `demo/`, all rights reserved, bytes built by a script from text) showing sprites, scrolling, a palette cycle and a tone. A "load your ROM" button reads a file the user picks; it never leaves the browser (CSP limits connections to the Pages origin). Panels: registers, disassembly, tile viewer, frame time. Banner: "Demo program is original. Load only ROMs you own." Design tokens shared with other demos, labels on every control, keyboard operable, works on a phone. `tools/browser-check` must print RESULT: PASS at desktop and phone sizes. Two PNG screenshots of the demo program under docs/screenshots, cleaned with png_meta.py.

## PR split (one feature each, under about 800 lines)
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
14. Docs, THIRD_PARTY_NOTICES.md, results.md from a real run, release v0.1.0. (Mac app is a separate spec.)

## ADR list
1. Rust core as a library crate with no I/O; frontends are separate crates.
2. Bus-driven ticking at every memory access over catch-up stepping.
3. No boot ROM: set post-boot state directly; no logo data.
4. Scanline PPU timed by dots first; FIFO only if tests demand it.
5. Match-based opcode dispatch, benchmarked against a function table.
6. ROM-free repo: hand-written vectors and mini ROMs; suites run from a user folder with pinned hashes.
7. Typed errors for input, no panics on any input.
8. Deterministic core: no clock, no randomness, no threads inside it.
9. Snapshot format versioned and little-endian, plain bytes, no serde dependency in core.
10. Web frontend first; native Mac app deferred.

## License
All rights reserved by Mehmet Tuzunkan. LICENSE is an exact copy of prompts/LICENSE_TEMPLATE.txt with the creation year. Cargo metadata: `license-file = "LICENSE"`, no OSI license field, `publish = false` until Mehmet decides on crates.io. README License section with the standard text and the LinkedIn link. No GPL or other copyleft code copied or linked; reference only public documentation (Pan Docs and similar) and note it in THIRD_PARTY_NOTICES.md with each dependency's own license. cargo-deny blocks copyleft dependencies. Outside code contributions are not accepted; bug reports by issue are fine.

## Liability
README and demo footer: "Not affiliated with or endorsed by Nintendo. Trademarks belong to their owners. No ROMs, boot ROMs or firmware are included or downloaded; use only software you own or that is freely licensed. Provided as is, no warranty." Technical docs say "DMG and CGB hardware". No console names, logos, logo bitmaps or boot code in the name, icon, art or store text. Test ROM licenses recorded in THIRD_PARTY_NOTICES.md; unverified ones stay external. No App Store claim is made; Apple's guideline 4.7 reading is unconfirmed (see research file).

## Honest limits
Will not pass every Mooneye test; the results table shows each pass and fail with the reason. Not as accurate as SameBoy or Gambatte. Audio accuracy is approximate in v0.1. Speed numbers come from one machine. Hiring fit is for systems and performance roles, not BI or decision science (research score 60 of 100, conditional GO).

## Money path
Direct revenue is weak: free competitors are strong. Realistic paths: (a) portfolio value; (b) consulting on performance work and test-harness design; (c) a technical write-up. A paid Mac app at USD 2 to 5 is a possible later step, needing Mehmet's Apple Developer account (USD 99 a year) and a legal check on trademark wording. A commercial source license for teams, if asked: USD 500 to 3,000 flat per product. No demand is verified. Do not plan on revenue.
