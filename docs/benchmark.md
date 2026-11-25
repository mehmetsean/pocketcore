# Benchmark

Command: `scripts/bench.sh`. It prints the CPU model, the rustc version and the median of 5 runs. Numbers come from one machine and one program, so they show a ratio on that machine, not a general speed. Absolute numbers vary 20 to 30 percent from run to run (the same command gave 292.8 to 350.5 million instructions per second for N1 on this machine). The claim is the ordering and the ratios, not the absolute values.

Program: 15 hand-assembled bytes, no ROM. It adds, increments and stores in a loop with `DEC C` and `JR NZ`, and an outer `JR`. The bench checks that the naive baseline and the core agree on A, C, PC and one memory byte after 100,000 instructions before it times anything.

Machine: Apple M4, rustc 1.99.1 (58cf8f9c3 2026-10-13)

| Executor | Instructions per second (millions) | Frames per second |
| --- | --- | --- |
| N1 naive, CPU only | 344.6 | n/a |
| core, CPU only (RamBus) | 190.4 | n/a |
| core, full system (SysBus, LCD on) | 36.5 | 3326 |

Each cell is the median of 3 runs of `scripts/bench.sh` (each run is itself a median of 5), taken with other work running on the machine (load average about 6.5). Ratios: the core with a flat bus runs at about 0.55 of N1, and the full system runs at about 0.11 of N1.

How to read it:
- N1 has one flat memory, no cycle counting, no flags beyond zero, and a table of boxed closures for 9 opcodes. The core counts M-cycles and sets every flag, so the CPU-only row is lower than N1 here.
- The full system row ticks the timer, the PPU and DMA on every memory access (ADR 2). A frame is 17,556 M-cycles, and the frame rate is the cycles run divided by that.
- Snapshot and restore are timed on a machine with no cartridge after 30 frames of the same program. A snapshot is 121,713 bytes. At one snapshot every 6 frames (10 a second), 10 seconds of rewind hold 100 snapshots, which is 12,171,300 bytes (100 times the snapshot size).

| Step | Time per call (microseconds), range over 5 runs |
| --- | --- |
| snapshot | 1.7 to 3.0 |
| restore | 1.4 to 2.0 |

Each run of `scripts/bench.sh` prints the median of 5 timings of 200 calls. The range is over 5 runs of the bench command, measured with other work running on the machine (load average 8 to 9, so the upper values are noisy). A CGB machine with a drawn picture is larger and was not timed.
