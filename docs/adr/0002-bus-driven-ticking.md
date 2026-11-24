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
Speed is lower than catch-up. The benchmark (PR 8) measures the cost against a naive baseline. The PR 0 spike uses a flat memory and does not tick anything yet.
