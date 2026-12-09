# pocketcore in two minutes

## What it is

A Game Boy (DMG) and Game Boy Color (CGB) emulator core written from scratch in Rust. It comes with a command line runner and a small web page that runs the core as WebAssembly with an original demo program. No ROM is in the repo or downloaded by it.

## Why it matters

An emulator core has to match the timing of a 1989 handheld down to the machine cycle. The usual proof, public test ROMs, cannot be shipped in a repo, so the project shows how far a core can be checked with hand-written vectors, property tests and self-made mini ROMs, and says plainly what is not checked.

## What is in it

- `crates/pocketcore-core`: the CPU, timers, PPU (background, window, sprites, CGB color), APU, cartridges (ROM only, MBC1, MBC3 with a clock, MBC5), snapshots and a rewind buffer. Library only, no I/O.
- `crates/pocketcore-cli`: runs one ROM headless or a folder of test ROMs and prints a markdown table.
- `crates/pocketcore-web` and `site/`: the browser build, with pause, rewind, fast forward and register and tile panels.
- `docs/adr/`: one short record per design decision.
- `fuzz/`: a cargo-fuzz target for cartridge parsing.

## How to run it

```
cargo test
bash scripts/selftest_suite.sh
cargo run --release -p pocketcore-cli -- run game.gb --frames 120
bash scripts/build_web.sh && python3 -m http.server -d site
```

`game.gb` is a ROM you own. The web build needs the `wasm32-unknown-unknown` target.

## What was checked

- CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, clippy with warnings as errors, `cargo test`, the bench build, `scripts/selftest_suite.sh` and the wasm build on every pull request and push to `main`.
- The tests are hand-written instruction vectors with expected registers, memory writes and cycles, property tests, hand-made mini ROMs, snapshot round trips, a run of the demo ROM with hand-worked pixel and register values, and a check that every relative link in the docs exists.
- `scripts/selftest_suite.sh` checks the suite runner on five self-made ROMs and compares its output with the table in [results.md](results.md).
- The speed numbers in [benchmark.md](benchmark.md) are one recorded run on one machine and vary 20 to 30 percent between runs.

## Limits

- No public test ROM has been run, so there is no accuracy claim against the usual suites.
- The PPU draws each line once at the end of mode 3; mid-line register writes and several timing quirks are not modeled.
- There is no audio output in the CLI or the web page, and no joypad register in the core (the web crate fakes one).
- The CPU-only path is slower than a deliberately naive interpreter in the recorded benchmark.
- The full list is under "Honest limits" in the README.
