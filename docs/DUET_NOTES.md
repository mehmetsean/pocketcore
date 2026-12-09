# Duet notes

One dated line per judgment call made while working on this repo.

- 2026-12-09: Coverage could not be measured here. The llvm-profdata on this machine (LLVM 18) cannot read profiles from rustc 1.97, and llvm-tools was not installed. The new tests in crates/pocketcore-core/tests/duet_extra.rs go to the parts with no direct test of their own: the register pair and flag helpers in regs.rs, RamBus in bus.rs and the text of every CartError.
- 2026-12-09: No speed change. In a local release build the full system run spends its time across the PPU dot loop (about 29 percent of instructions under callgrind), the APU (14), line drawing (12), the CPU (11) and bus reads (9), so no one spot dominates. A tried early return in the PPU STAT line check ran slower, so it was dropped.
