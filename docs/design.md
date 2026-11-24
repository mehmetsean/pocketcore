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
Workspace with two crates:
- `pocketcore-core`: library, `#![deny(missing_docs)]`.
- `pocketcore-cli`: thin runner.

PR 0 contained a spike: a six opcode `Cpu` on a flat 64 KB memory, with a test that ran a 9 byte program. PR 1 replaced it with the register based CPU described below.

## Spike complexity
Spike step is O(1). Real costs are in the spec.

## PR 1 (CPU base)
`Bus` trait with `read`, `write` and `idle`, each one M-cycle. `Cpu::step(&mut bus)` returns M-cycles used. `RamBus` is flat memory for tests. Vectors in `tests/vectors.rs` check registers, memory writes and cycles for chosen opcodes. A sweep covers all LD r,r opcodes. Control flow, stack, CB and DAA come next.

## PR 2 (control flow, CB, DAA)
Vectors in `tests/control.rs`, `tests/accum.rs` and `tests/cb.rs` check registers, memory writes and cycles for jumps, calls, stack operations, rotates, DAA and CB opcodes. `tests/common` holds the shared vector harness. Sweeps: all 256 CB opcodes run without halting (`tests/coverage.rs`), shifts and rotates match a bit model for all 256 values, and DAA matches `daa_reference`, a second model in `tests/accum.rs`, for all 256 A values and 8 flag combinations. `tests/coverage.rs` lists the opcodes still missing: the 11 unused bytes. Interrupts come in PR 3.

## PR 3 (interrupts, HALT, timers)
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

## Complexity
Step is O(1) per instruction. Run is O(max steps).
