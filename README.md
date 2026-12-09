# pocketcore

[![ci](https://github.com/mehmetsean/pocketcore/actions/workflows/ci.yml/badge.svg)](https://github.com/mehmetsean/pocketcore/actions/workflows/ci.yml)

A from-scratch Game Boy and Game Boy Color emulator core in Rust, with a command line runner and a web demo.

**Problem.** An emulator core has to match the timing of a 1989 handheld, and the usual proof, public test ROMs, cannot ship in the repo. The question was whether a core can keep M-cycle timing, stay readable and still be checked by anyone without ROMs.

**What was measured.** Speed of the full system and of the CPU alone against a deliberately naive interpreter, and the size and time of a snapshot. The numbers are one recorded run in [docs/benchmark.md](docs/benchmark.md): the median of 5 runs of `scripts/bench.sh` on one Apple M4 with other work running, so they vary 20 to 30 percent between runs. `scripts/bench.sh` prints them again.

**Result.**
- The full system (timer, PPU and DMA ticked on every memory access) ran 2763 frames per second in the recorded run, dozens of times the 59.7 frames per second of the real handheld (the derivation is in [docs/benchmark.md](docs/benchmark.md)).
- The core CPU alone is slower than the naive interpreter (198.6 against 390.8 million instructions per second in the recorded run). Only that ordering is the claim; counting M-cycles and setting every flag is the likely reason, not measured on its own.
- A snapshot of a DMG machine with no cartridge is 121,713 bytes and takes 1.8 microseconds. The web demo keeps 60 snapshots for rewind, so at least about 7.3 MB (a snapshot with a cartridge is larger, see [docs/benchmark.md](docs/benchmark.md)). A CGB snapshot was not measured.

**Status.**
- Built: CPU, timers, DMG and CGB drawing, sound channels, cartridges, snapshots and rewind, a CLI and a WebAssembly demo.
- Tested: hand-written instruction vectors, property tests and hand-made mini ROMs. No ROM is in the repo. Check: `cargo test`.
- Not done: no public test ROM has been run. Check: `docs/results.md` says so, and `bash scripts/selftest_suite.sh` runs the runner on five self-made ROMs only.

Details:

A from-scratch emulator core for the 1989 DMG handheld and its CGB successor, written in Rust. Status: manifest version 0.1.0. Spec items 0 to 13 are built; items marked planned in `docs/spec.md` and the limits under [Honest limits](#honest-limits) are not. CGB mode (see [Honest limits](#honest-limits)) has double speed, VRAM and WRAM banking, color palettes and BG attributes (ADR 16), HDMA and CGB sprite rules (ADR 17). The CPU, interrupts, timers, PPU timing and DMG drawing (background, window, sprites) exist; a cartridge module covers header parse, ROM only, MBC1, MBC3 with a clock, MBC5 and battery RAM as plain bytes. A command line runner (`pocketcore-cli`) runs one ROM headless or a folder of test ROMs, and a benchmark compares the core with a naive baseline. The APU has four channels, a frame sequencer and a sample buffer; the core has no audio device and the CLI does not play sound. The core can snapshot and restore the whole machine as versioned little-endian bytes, keep a rewind ring buffer and run frames at a speed multiplier (ADR 18); the CLI does not use them yet. A static web demo in `site/` runs the core as WebAssembly with an original demo program (see [Web demo](#web-demo)).

## Why
Public test ROMs give a pass or fail that anyone can run. That makes an emulator a good way to show timing, memory map and test discipline. This project aims to be readable, typed, tested without ROMs in the repo, and measured. Plan: `docs/spec.md`.

## Check it
```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo bench -p pocketcore-cli --bench core
shellcheck scripts/*.sh
bash scripts/selftest_suite.sh
(cd fuzz && cargo check)
WASM_TOOLCHAIN_BIN=/path/to/rust/bin bash scripts/build_web.sh
npm ci --prefix scripts/browser
node scripts/browser/node_modules/playwright/cli.js install chromium
node scripts/web_check.mjs
```

Run these commands before a push. The web lines are the wasm build and the browser check. The browser check needs Node.js and npm; its packages are pinned in `scripts/browser/package.json` and `scripts/browser/package-lock.json`, which also name the lowest Node.js version. The `cli.js install` line downloads the browser. To install the packages in another folder, copy those two files there, run `npm ci` and `node node_modules/playwright/cli.js install chromium` in it, and set `BROWSER_CHECK_DIR` to that folder. The check stops if a locked package is missing from the `node_modules` of that folder or has another version. `scripts/selftest_suite.sh` makes five tiny ROMs, runs the suite runner on them and fails if the real output differs from the table it reads from `docs/results.md`. CI runs fmt, clippy, test and that script, and builds the bench (`cargo bench --no-run`). It also runs the wasm build (`scripts/build_web.sh`): on the public runner after installing the target, and on the private self-hosted runner only when `WASM_TOOLCHAIN_BIN` there names a folder with an executable `cargo` (otherwise the step prints a skip line and the local wasm step above is the check; a named toolchain without the wasm target fails the step). A change that touches only `CHANGELOG.md`, `SECURITY.md` or `LICENSE` starts no CI run. The browser check does not run in CI.

## Command line
```
cargo run --release -p pocketcore-cli -- run game.gb --frames 120 --save game.sav
cargo run --release -p pocketcore-cli -- suite /path/to/your/test-roms
scripts/run_suites.sh --skip-missing /path/to/your/test-roms
scripts/run_suites.sh /path/to/your/test-roms
scripts/bench.sh
```

`run` starts from the documented post-boot registers, runs the given number of frames (default 60) and prints the title, the M-cycles run, an FNV-1a 64 bit hash of the 160x144 shade buffer (the RGB buffer for a CGB cartridge) and the serial output. With `--save` it loads the file if it exists and writes the battery RAM after the run, as plain bytes. A cartridge without a battery skips the save. `suite` runs every `.gb` file in a folder you supply (Blargg serial text or the Mooneye register signature) and prints a markdown table. A missing folder returns exit code 3; with `--skip-missing` it prints a skip line and returns 0. `suite` has no total time cap: it runs up to the frame cap for every ROM, so a large folder takes a long time. Limits: `--frames` is at most 1,000,000, a ROM is at most 8 MiB, a save is at most 128 KiB, and serial output is kept up to 64 KiB. `--save` must not be the ROM file or a symlink, and the save is written to a temporary file and renamed. `suite` skips symlinks and folders. Exit codes: 0 ok, 2 usage, 3 file, 4 bad ROM, 5 bad save. `suite` reports a bad ROM as a row in the table and still exits 0, so read the table, not only the exit code. See `docs/results.md` and `docs/benchmark.md`; both say what was run.

The cartridge fuzz target needs nightly Rust and cargo-fuzz: `cargo fuzz run cartridge_parse` from the repo root. It is not run in CI. To check that it builds: `cd fuzz && cargo check`.

`crates/pocketcore-core/tests/vectors.rs` holds hand-written instruction vectors (start state, bytes, expected registers, memory writes, cycles). `tests/program.rs` runs a 9 byte program.

## Web demo
`site/` is a static page: `index.html`, `app.js`, `style.css` and `pocketcore.wasm`, which is built by `scripts/build_web.sh` and not committed. It needs the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`, or put a toolchain that has it first on PATH with `WASM_TOOLCHAIN_BIN`). To try it, run the build script and serve the folder with any static server, for example `python3 -m http.server -d site`.

The page starts an original demo program from `demo/demo.txt` (hex bytes with notes; `crates/pocketcore-web/src/demo.rs` turns it into a ROM). It scrolls a background, moves two sprites, rotates the palette, and the second sprite follows the d-pad. The file picker loads a ROM you own; the file is read in the browser and never sent anywhere. Controls: pause, rewind and fast forward toggles, on-screen buttons, and keys while the screen has focus (arrow keys, Z, X, C, V). Panels: registers, tile viewer and frame time.

How to check it: `cargo test -p pocketcore-web` builds the demo ROM and runs it for 40 and 260 frames: sprite pixels, OAM bytes, scroll and palette values worked out by hand (including counter wrap past 255), a hash pin, the status codes, the exported pointers and button effects, a rewind and frames cycle, and a check that every relative link in the README and docs exists. `node scripts/web_check.mjs` (install steps under [Check it](#check-it)) starts a local server and drives the page at 1366x900 and 390x844: axe accessibility rules, horizontal overflow, the Tab order by control name, Enter and Space on each button, the demo button and the file input, keys, Tab and Escape on the screen (a held key reaches a register of the machine and is released when focus leaves), the on-screen buttons, pause, fast forward, rewind, touch target size, a long file name, a file over 8 MiB, and a record of every request through the whole flow (all must be GET requests to the local server). It also loads the page with the wasm file answering 404, not being a module, never answering (the 10 second limit) and trapping inside a frame run or a rewind, and checks that each ends in a visible message. It prints `RESULT: PASS` when all hold. The page has a Content-Security-Policy meta tag that limits connections to its own origin; the check reads it.

Web limits: the core has no joypad register, so the web crate rewrites address 0xFF00 after every instruction (ADR 19); there is no joypad interrupt. There is no audio output and the demo program makes no sound. There is no disassembly panel and no memory view. Cartridge RAM is not saved and the MBC3 clock gets no time. The tile viewer shows VRAM bank 0 shaded with BGP. Rewind keeps one snapshot every 6 frames and 60 snapshots. The page rewinds one snapshot per tick (about 60 per second), so holding Rewind goes back about 6 frames per tick and runs through a full buffer of 360 frames (about 6 seconds of play) in about 1 second; the browser check measures this. Asking for 0 frames runs 1 frame, and one call runs at most 16 frames (`MAX_SPEED`). The page runs at most 4 ticks per animation frame with 4 frames each in fast forward, so fast forward tops out at 16 frames per animation frame, and time owed beyond that is dropped silently. Status codes are listed in ADR 19. The frame counter counts frames the PPU finished, so it stops while a program has the LCD switched off. The frame counter shown is the low 32 bits, so it wraps to 0 after 4,294,967,296 frames, about 2.3 years of play. The tests cover random ROM bytes, random header fields, ROM only, MBC1, MBC3 and MBC5 types, random buttons and a rewind cycle for a few thousand frames in total; the wasm build is not proven free of traps for other input, and the page stops with a message if one happens. A ROM is at most 8 MiB. The screen colors are four fixed shades chosen for this page.

![Demo page on a desktop screen](docs/screenshots/demo-desktop.png)

![Demo page on a phone screen](docs/screenshots/demo-phone.png)

## Honest limits
- Interrupt dispatch does not re-read IE and IF after the first push, so the rare cancel and redirect cases are missing. The HALT bug is a simple model: the byte after HALT is read twice.
- STOP is a plain halt that wakes on any enabled interrupt. There is no joypad wake and no DIV reset. In CGB mode STOP with KEY1 armed switches speed at once and does not halt; the long pause of a real switch is not modeled.
- The 11 unused opcodes lock the CPU (`Cpu::locked`) without an error.
- The timer models the falling edge, the one cycle TIMA reload delay and a TIMA write that cancels the reload, and the reload cycle that ignores TIMA writes. Other edge cases are not modeled.
- `SysBus` is flat memory plus timer, PPU timing, the APU, IE and IF. OAM DMA exists. A cartridge is optional: without one, 0x0000 to 0x7FFF and 0xA000 to 0xBFFF are flat memory. There is no joypad register in the core; the web crate sets one (ADR 19).
- Echo RAM at 0xE000 to 0xFDFF is not mirrored to banked WRAM in CGB mode.
- The PPU draws each line once, when mode 3 ends, from the register values at that dot. Mid-line register writes, sprite fetch penalties and the WX 0 to 6 glitches are not modeled, and mode 3 is fixed at 172 dots. The sprite drawing is the sprite half of spec item 7; one mini-ROM golden hash covers a CGB sprite scene, which is one picture row of two sprites, built by hand and recomputed by `scripts/cgb_sprite_hash.py`. Sprite rules are checked by hand-made vectors only, not by a public test ROM. CGB mode (header byte 0x143 is 0x80 or 0xC0) draws RGB color with BG map attributes and palettes, with HDMA and the CGB sprite rules (ADR 17), but CGB post-boot register values (A is not set to 0x11) are not built yet and the CPU stall of an HBlank block is not modeled, and the CLI hash covers the RGB buffer in CGB mode and the shade buffer otherwise. Only header values 0x80 and 0xC0 select CGB mode, a simplification. Post-boot A is not 0x11, so a CGB-only cartridge may take its DMG path in its own init code. Palette RAM and VRAM access limits in mode 3 are not modeled and not tested. The first line after LCD on and the STAT quirks at line 144 are simplified.
- It does not pass every public timing test, and it has not been compared with other free emulators for accuracy yet. `docs/results.md` records only a self-test of the runner on five ROMs written for this repo, because no public test ROM has been run yet.
- HALT wake adds no extra cycle. IF is cleared before the push. STOP wakes on any enabled interrupt whatever IME is.
- Cartridges: ROM only, MBC1 (types 0x00 to 0x03), MBC3 with a clock (0x0F to 0x13) and MBC5 (0x19 to 0x1B) are supported. The frontend gives the clock its time with `Cartridge::set_time`. Rumble types (0x1C to 0x1E) and the other types return `CartError::Unsupported`. The clock bytes are appended to the save in this project's own layout (ADR 13). MBC1 multicart wiring is not modeled. RAM size code 0x01 (2 KB) returns `CartError::BadRamSize`. Echo RAM and the unused 0xFEA0 range are plain memory, and a test checks that echo RAM is not mirrored.
- The CLI reads serial output by checking 0xFF01 and 0xFF02 after each step. There is no serial interrupt, and the MBC3 clock gets no time from the CLI. `scripts/suites.sha256` holds no hashes yet, so ROM integrity is not pinned.
- The benchmark uses one 15 byte program on one machine. The core CPU-only row runs below the naive baseline: 0.51 in the recorded run (198.6 against 390.8 million instructions per second, median of 5 runs of `scripts/bench.sh`). Absolute numbers and the ratio vary 20 to 30 percent or more between runs, so only the ordering (the core is slower than the naive baseline) is the claim.
- Audio accuracy is approximate (ADR 15). The APU starts powered off with no post-boot register values, so a program has to write NR52 first. Sample output is off until `Apu::set_sample_rate` is called. The mixer output is not centered, has no filter and can alias, and the buffer drops frames beyond 65,536 and counts them. The extra length clock, the sweep negate rule, the wave start delay and wave RAM access limits while playing are not modeled. The checks are hand-derived unit tests, property tests and bus tests; no public sound test ROM has been run.
- Snapshots (ADR 18): ROM identity is weak. A snapshot stores the ROM length and the bytes at 0x14D to 0x14F, not the ROM, so two ROMs that share them are not told apart. Restore is not atomic: after an error other than a wrong magic, version or ROM, the machine is partly changed and the caller should rebuild it. A failed rewind keeps every entry, but the machine may be partly changed, so the caller rebuilds it. There is no compression: a DMG snapshot with no cartridge is 121,713 bytes, and `scripts/bench.sh` prints it in the line `snapshot: 1.8 us, restore: 1.5 us, 121713 bytes each (DMG, no cartridge)` (the times are the median of 5 runs on one machine, see `docs/benchmark.md`). The size grows with the cartridge RAM and the audio sample buffer, and a CGB snapshot was not measured, so 121,713 bytes is not an upper bound. The CLI has no save state or fast forward option. `cargo test -p pocketcore-core --test snapshot` runs the checks.
- Not published to crates.io.

## Legal
Not affiliated with or endorsed by Nintendo. Trademarks belong to their owners. No ROMs, boot ROMs or firmware are included or downloaded; use only software you own or that is freely licensed. Provided as is, no warranty.

## Contributions
Outside code contributions are not accepted. Bug reports by issue are fine.

## License
All rights reserved. You may view the code and run it to evaluate it. Commercial use needs a paid license from Mehmet Tuzunkan: https://www.linkedin.com/in/mstuzunkan
