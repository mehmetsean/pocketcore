# ADR 14: Plain timer benchmark and CLI serial polling

Status: accepted

## Context
`docs/spec.md` names criterion for the benchmark. The spec also asks for a naive baseline (N1) and for a headless runner that reads test ROM results from the serial port. The core has no serial unit: writes to 0xFF01 and 0xFF02 land in plain memory.

## Options
- Harness: (a) criterion; (b) a bench binary with `std::time::Instant` and `std::hint::black_box`. Option (a) adds a dev dependency tree that must be listed in `THIRD_PARTY_NOTICES.md`. Option (b) adds none, and the median of 5 runs is a few lines.
- Serial: (a) add a serial unit to the core; (b) the CLI checks 0xFF02 after each CPU step. Option (a) widens the core API before a link cable or interrupt is needed. Option (b) keeps the core unchanged.
- Verdict: Blargg ROMs print text, Mooneye ROMs set registers and run `LD B,B`. The runner checks both.

## Decision
Option (b) for both. `crates/pocketcore-cli/benches/core.rs` runs the same hand-assembled 15 byte program on the naive interpreter in `benches/naive.rs`, on the core with a flat bus, and on the core with the full system bus. It checks that the naive interpreter and the core agree on A, C, PC and one memory byte after 100,000 instructions before it times anything. It reports the median of 5 runs.

The CLI treats a write of 0x81 to 0xFF02 as a sent byte: it records the value at 0xFF01 and clears bit 7. A log that ends in `Passed` is a pass and one that ends in `Failed` is a fail. After an `LD B,B` (0x40), B, C, D, E, H, L equal to 3, 5, 8, 13, 21, 34 is a pass and all six equal to 0x42 is a fail. The first verdict is kept. A ROM with no verdict inside the frame cap is a timeout. There is no serial interrupt and no clock for the MBC3 timer in the CLI.

## Consequences
CI is planned to build the bench and not time it. Numbers in `docs/benchmark.md` come from one machine and are printed by `scripts/bench.sh`. If the serial unit moves into the core later, the polling in `machine.rs` is removed and its tests stay.
