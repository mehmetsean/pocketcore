# Changelog

## Unreleased
- CLI: a repeated `--frames` flag is a usage error.
- Web: the frame counter stops while the LCD is off, now documented and tested.

## 0.1.0
- Core library: SM83 CPU with interrupts, HALT and timers, DMG drawing (background, window, sprites), a four channel APU with a sample buffer, CGB mode (double speed, banking, color palettes, HDMA), cartridges ROM only, MBC1, MBC3 with a clock and MBC5, battery RAM as plain bytes.
- Snapshot and restore, a rewind buffer, `run_frames` and `fast_forward` (ADR 18).
- Command line runner `pocketcore-cli` (run, suite) and a benchmark against a naive baseline.
- Web demo in `site/`: an original demo program, pause, rewind and fast forward, on-screen buttons and keys, a file picker for your own ROM, register and tile panels, frame time, and visible messages when the core fails to load or stops (ADR 19).
- Docs: results from a self-test run of the suite runner on five self-made ROMs (`scripts/selftest_suite.sh`), third party notices with the Pan Docs license.
- No public test ROM has been run, so no accuracy claim is made.
