# Changelog

## Unreleased
- Workspace, CPU spike with a hand-written program, CI, ADRs 1 to 3 and 11.
- Registers, flags, bus trait, load, store and ALU opcodes, vector test harness.
- Jumps, calls, returns, RST, PUSH, POP, CB-prefixed opcodes, accumulator rotates, DAA, with vectors and a coverage test.
- Interrupts (IME, DI, EI delay, RETI, dispatch, IE and IF), HALT with the HALT bug, STOP as a halt, timers with the falling-edge model, bus-driven ticking in `SysBus`, more DAA vectors.
- MBC3 with a clock that the frontend feeds with the time, MBC5, clock bytes saved with battery RAM, a cargo-fuzz target for cartridge parse.
- CGB mode flag, KEY1 speed switch with double speed for CPU and timer, VRAM and WRAM banks, BG and OBJ color palettes, BG map attributes (ADR 16).
- HDMA (general and HBlank), CGB sprite order and priority tests, a CGB sprite mini-ROM hash (ADR 17).
- Snapshot and restore of the whole machine, a rewind ring buffer, `run_frames` and `fast_forward`, snapshot timing in the benchmark (ADR 18). A failed rewind keeps its entry, the window line is checked on restore and stops at 255.
- Web demo: `pocketcore-web` crate with plain exports, an original demo program built from text, a static page with run controls, pad, registers, tile viewer and frame time, a browser check script, two screenshots (ADR 19).
- Headless CLI (run, suite), benchmark with a naive baseline, size and frame caps, atomic save writes, `--skip-missing`.
