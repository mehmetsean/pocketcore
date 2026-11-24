# pocketcore

A from-scratch emulator core for the 1989 DMG handheld and its CGB successor, written in Rust. Status: scaffold (v0.0.1). The CPU, interrupts, timers, PPU timing and DMG drawing (background, window, sprites) exist; a cartridge module covers header parse, ROM only, MBC1, MBC3 with a clock, MBC5 and battery RAM as plain bytes. There is no audio yet.

## Why
Public test ROMs give a pass or fail that anyone can run. That makes an emulator a good way to show timing, memory map and test discipline. Other free emulators already exist for players, so this project aims to be readable, typed, tested without ROMs in the repo, and measured. Plan: `docs/spec.md`.

## Check it
```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -p pocketcore-cli
(cd fuzz && cargo check)
```

The cartridge fuzz target needs nightly Rust and cargo-fuzz: `cargo fuzz run cartridge_parse` from the repo root. It is not run in CI. To check that it builds: `cd fuzz && cargo check`.

`crates/pocketcore-core/tests/vectors.rs` holds hand-written instruction vectors (start state, bytes, expected registers, memory writes, cycles). `tests/program.rs` runs a 9 byte program.

## Honest limits
- Interrupt dispatch does not re-read IE and IF after the first push, so the rare cancel and redirect cases are missing. The HALT bug is a simple model: the byte after HALT is read twice.
- STOP is a plain halt that wakes on any enabled interrupt. There is no joypad wake, no speed switch and no DIV reset.
- The 11 unused opcodes lock the CPU (`Cpu::locked`) without an error.
- The timer models the falling edge, the one cycle TIMA reload delay and a TIMA write that cancels the reload, and the reload cycle that ignores TIMA writes. Other edge cases are not modeled.
- `SysBus` is flat memory plus timer, PPU timing, IE and IF. OAM DMA exists. A cartridge is optional: without one, 0x0000 to 0x7FFF and 0xA000 to 0xBFFF are flat memory. There is no joypad yet.
- The PPU draws each line once, when mode 3 ends, from the register values at that dot. Mid-line register writes, sprite fetch penalties and the WX 0 to 6 glitches are not modeled, and mode 3 is fixed at 172 dots. The sprite drawing is the sprite half of spec item 7; mini-ROM golden hashes are not done yet. Sprite rules are checked by hand-made vectors only, not by a public test ROM. DMG only, no CGB colors. The first line after LCD on and the STAT quirks at line 144 are simplified.
- It does not pass every public timing test, and it has not been compared with other free emulators for accuracy yet. Results are planned to be listed per test in `docs/results.md`.
- HALT wake adds no extra cycle. IF is cleared before the push. STOP wakes on any enabled interrupt whatever IME is.
- Cartridges: ROM only, MBC1 (types 0x00 to 0x03), MBC3 with a clock (0x0F to 0x13) and MBC5 (0x19 to 0x1B) are supported. The frontend gives the clock its time with `Cartridge::set_time`. Rumble types (0x1C to 0x1E) and the other types return `CartError::Unsupported`. The clock bytes are appended to the save in this project's own layout (ADR 13). MBC1 multicart wiring is not modeled. RAM size code 0x01 (2 KB) returns `CartError::BadRamSize`. Echo RAM and the unused 0xFEA0 range are plain memory, and a test checks that echo RAM is not mirrored.
- Not published to crates.io.

## Legal
Not affiliated with or endorsed by Nintendo. Trademarks belong to their owners. No ROMs, boot ROMs or firmware are included or downloaded; use only software you own or that is freely licensed. Provided as is, no warranty.

## Contributions
Outside code contributions are not accepted. Bug reports by issue are fine.

## License
All rights reserved. You may view the code and run it to evaluate it. Commercial use needs a paid license from Mehmet Tuzunkan: https://www.linkedin.com/in/mstuzunkan
