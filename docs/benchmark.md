# Benchmark

Command: `scripts/bench.sh`. It prints the CPU model, the rustc version and the median of 5 runs. Numbers come from one machine and one program, so they show a ratio on that machine, not a general speed. Absolute numbers vary 20 to 30 percent from run to run (the same command gave 326.3 to 399.3 million instructions per second for N1 on this machine). The claim is the ordering and the ratios, not the absolute values.

Program: 15 hand-assembled bytes, no ROM. It adds, increments and stores in a loop with `DEC C` and `JR NZ`, and an outer `JR`. The bench checks that the naive baseline and the core agree on A, C, PC and one memory byte after 100,000 instructions before it times anything.

Machine: Apple M4, rustc 1.99.1 (58cf8f9c3 2026-10-13)

| Executor | Instructions per second (millions) | Frames per second |
| --- | --- | --- |
| N1 naive, CPU only | 390.8 | n/a |
| core, CPU only (RamBus) | 198.6 | n/a |
| core, full system (SysBus, LCD on) | 30.3 | 2763 |

Each cell is the median of 5 runs of `scripts/bench.sh` (each run is itself a median of 5), measured with other work running on the machine, so the upper values are noisy. Ratios in this record: the core with a flat bus runs at about 0.51 of N1, and the full system runs at about 0.08 of N1. The ratio changes from run to run on a busy machine, so read the ordering, not the ratio.

How to read it:
- N1 has one flat memory, no cycle counting, no flags beyond zero, and a table of boxed closures for 9 opcodes. The core counts M-cycles and sets every flag, which is the likely reason the CPU-only row is lower than N1 here; that cause is not measured on its own.
- The full system row ticks the timer, the PPU and DMA on every memory access (ADR 2). A frame is 17,556 M-cycles, and the frame rate is the cycles run divided by that.
- The real handheld runs 4,194,304 clocks a second (`CPU_HZ` in `crates/pocketcore-core/src/apu.rs`) and a frame is 70,224 clocks (`FRAME_DOTS` in `crates/pocketcore-core/src/run.rs`), which is 59.7 frames per second. The recorded 2763 frames per second is about 46 times that; with 20 to 30 percent noise read it as dozens of times, not as an exact ratio.
- Snapshot and restore are timed on a machine with no cartridge after 30 frames of the same program. A snapshot is 121,713 bytes. At one snapshot every 6 frames (10 a second), 10 seconds of rewind hold 100 snapshots, which is 12,171,300 bytes (100 times the snapshot size). The web demo keeps 60 snapshots, one every 6 frames (`REWIND_SLOTS` and `REWIND_EVERY` in `crates/pocketcore-web/src/web.rs`), which is 7,302,780 bytes at this size; the demo loads a cartridge, so its snapshots are larger and the real total is higher.

| Step | Median (microseconds per call) | Range over 5 runs |
| --- | --- | --- |
| snapshot | 1.8 | 1.8 to 2.0 |
| restore | 1.5 | 1.5 to 1.7 |

Command: `scripts/bench.sh`, run 5 times, the median and range of the printed `snapshot:` and `restore:` values. A run prints a line such as `snapshot: 1.8 us, restore: 1.5 us, 121713 bytes each (DMG, no cartridge)`.

What is timed: for snapshot, a full `snapshot(&cpu, &bus)` call that allocates and returns a `Vec<u8>` of 121,713 bytes, and the drop of that vector. For restore, a full `restore(&mut cpu, &mut bus, &bytes)` call from a byte slice of that size. Each run times 200 calls in a loop and divides the total by 200 (`COPIES` in `crates/pocketcore-cli/benches/core.rs`); the inputs and the result go through `black_box`, so the work is kept. The run reports the median of 5 such timings. Measured with other work running on the machine, so the upper values are noisy. A CGB machine with a drawn picture is larger and was not measured.
