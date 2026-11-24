# Design (PR 0)

## Problem
Show low-level skill with a readable, typed, tested emulator core for DMG and CGB hardware, without any ROM in the repo. Full detail is in `docs/spec.md`.

## Constraints
- No ROMs, boot ROMs or firmware in the repo.
- Core has no I/O, no threads, no clock, no randomness.
- All rights reserved license, no copyleft code.

## Options
See `docs/spec.md`: timing model, PPU model and opcode dispatch each list options. ADRs 1 to 3 record the first decisions.

## Chosen design
Workspace with two crates:
- `pocketcore-core`: library, `#![deny(missing_docs)]`.
- `pocketcore-cli`: thin runner.

PR 0 contained a spike: a six opcode `Cpu` on a flat 64 KB memory, with a test that ran a 9 byte program. PR 1 replaced it with the register based CPU described below.

## Complexity
Spike step is O(1). Real costs are in the spec.

## PR 1 (CPU base)
`Bus` trait with `read`, `write` and `idle`, each one M-cycle. `Cpu::step(&mut bus)` returns M-cycles used. `RamBus` is flat memory for tests. Vectors in `tests/vectors.rs` check registers, memory writes and cycles for chosen opcodes. A sweep covers all LD r,r opcodes. Control flow, stack, CB and DAA come next.

## PR 2 (control flow, CB, DAA)
Vectors in `tests/control.rs`, `tests/accum.rs` and `tests/cb.rs` check registers, memory writes and cycles for jumps, calls, stack operations, rotates, DAA and CB opcodes. `tests/common` holds the shared vector harness. Sweeps: all 256 CB opcodes run without halting (`tests/coverage.rs`), shifts and rotates match a bit model for all 256 values, and DAA matches a reference function for all 256 A values and 8 flag combinations. `tests/coverage.rs` lists the opcodes still missing: HALT, STOP, DI, EI and the 11 unused bytes. Interrupts come in a later PR.

## Complexity
Step is O(1) per instruction. Run is O(max steps).
