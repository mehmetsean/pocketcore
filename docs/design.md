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

PR 0 contains a spike: a `Cpu` with six opcodes (NOP, LD B,n, LD A,n, ADD A,B, LD (nn),A, HALT) on a flat 64 KB memory. A test runs a 9 byte program written in the test file and checks register A and memory at 0xC000. It confirms the plan: bytes in, headless run, checkable result. The spike is replaced by the real CPU in PR 1.

## Complexity
Spike step is O(1). Real costs are in the spec.

## PR 1 (CPU base)
`Bus` trait with `read`, `write` and `idle`, each one M-cycle. `Cpu::step(&mut bus)` returns M-cycles used. `RamBus` is flat memory for tests. Vectors in `tests/vectors.rs` check registers, memory writes and cycles per opcode. Control flow, stack, CB and DAA come next.
