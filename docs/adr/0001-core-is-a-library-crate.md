# ADR 1: Rust core as a library crate with no I/O

Status: accepted

## Context
The same core must serve tests, a command line runner, a web build and later a Mac app. I/O, threads or clocks inside the core would make each of those harder and tests flaky.

## Options
- One binary crate with everything inside. Simple, but frontends cannot reuse it.
- Core library plus separate frontend crates. A bit more structure.

## Decision
`pocketcore-core` is a library crate. It reads and writes only byte slices and buffers. Frontends (`pocketcore-cli`, later web) are separate crates that own files, windows and audio devices.

## Consequences
Tests run headless with no setup. `#![deny(missing_docs)]` keeps the public API documented. The core has to expose buffers (framebuffer, audio) instead of drawing.
