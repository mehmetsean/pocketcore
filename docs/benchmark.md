# Benchmark

Command: `scripts/bench.sh`. It prints the CPU model, the rustc version and the median of 5 runs. Numbers come from one machine and one program, so they show a ratio on that machine, not a general speed.

Program: 15 hand-assembled bytes, no ROM. It adds, increments and stores in a loop with `DEC C` and `JR NZ`, and an outer `JR`. The bench checks that the naive baseline and the core agree on A, C, PC and one memory byte after 100,000 instructions before it times anything.

Machine: Apple M4, rustc 1.99.1 (58cf8f9c3 2026-10-13)

| Executor | Instructions per second (millions) | Frames per second |
| --- | --- | --- |
| N1 naive, CPU only | 346.2 | n/a |
| core, CPU only (RamBus) | 188.3 | n/a |
| core, full system (SysBus, LCD on) | 39.5 | 3603 |

How to read it:
- N1 has one flat memory, no cycle counting, no flags beyond zero, and a table of boxed closures for 9 opcodes. The core counts M-cycles and sets every flag, so the CPU-only row is lower than N1 here.
- The full system row ticks the timer, the PPU and DMA on every memory access (ADR 2). A frame is 17,556 M-cycles, and the frame rate is the cycles run divided by that.
- Snapshot, restore and rewind numbers are not measured yet.
