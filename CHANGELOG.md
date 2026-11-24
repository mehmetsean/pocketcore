# Changelog

## Unreleased
- Workspace, CPU spike with a hand-written program, CI, ADRs 1 to 3 and 11.
- Registers, flags, bus trait, load, store and ALU opcodes, vector test harness.
- Jumps, calls, returns, RST, PUSH, POP, CB-prefixed opcodes, accumulator rotates, DAA, with vectors and a coverage test.
- Interrupts (IME, DI, EI delay, RETI, dispatch, IE and IF), HALT with the HALT bug, STOP as a halt, timers with the falling-edge model, bus-driven ticking in `SysBus`, more DAA vectors.
- MBC3 with a clock that the frontend feeds with the time, MBC5, clock bytes saved with battery RAM, a cargo-fuzz target for cartridge parse.
- Headless CLI (run, suite), benchmark with a naive baseline, size and frame caps, atomic save writes, `--skip-missing`.
