# ADR 2: Bus-driven ticking over catch-up stepping

Status: accepted

## Context
Timers, PPU and DMA must see the exact cycle of each CPU memory access. Public timing tests check this.

## Options
- Catch-up: run the CPU for one instruction, then advance other units by the cycles it used. Fast and simple, but wrong for reads and writes in the middle of an instruction.
- Bus-driven: each memory access advances the timers, PPU and DMA by one M-cycle. Exact, but slower.

## Decision
Bus-driven. Every read and write on the bus ticks the other units.

## Consequences
Speed cost is measured against a naive baseline in `docs/benchmark.md`; no catch-up design was built to compare. The first spike used a flat memory and did not tick anything.
