# pocketcore

A from-scratch emulator core for the 1989 DMG handheld and its CGB successor, written in Rust. Status: scaffold (v0.0.1). Only part of the CPU exists.

## Why
Public test ROMs give a pass or fail that anyone can run. That makes an emulator a good way to show timing, memory map and test discipline. Free emulators already serve players, so this project aims to be readable, typed, tested without ROMs in the repo, and measured. Plan: `docs/spec.md`.

## Check it
```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -p pocketcore-cli
```
`crates/pocketcore-core/tests/vectors.rs` holds 80 hand-written instruction vectors (start state, bytes, expected registers, memory writes, cycles). `tests/program.rs` runs a 9 byte program.

## Honest limits
- Only load, store, ALU and flag opcodes are implemented (no jumps, stack, CB prefix, DAA or rotates yet). Any other opcode byte halts the CPU without an error, so a wrong program looks like a clean HALT.
- It will not pass every public timing test, and it has not been compared with the best free emulators for accuracy yet. Results will be listed per test in `docs/results.md` once they exist.
- Not published to crates.io.

## Legal
Not affiliated with or endorsed by Nintendo. Trademarks belong to their owners. No ROMs, boot ROMs or firmware are included or downloaded; use only software you own or that is freely licensed. Provided as is, no warranty.

## Contributions
Outside code contributions are not accepted. Bug reports by issue are fine.

## License
All rights reserved. You may view the code and run it to evaluate it. Commercial use needs a paid license from Mehmet Tuzunkan: https://www.linkedin.com/in/mstuzunkan
