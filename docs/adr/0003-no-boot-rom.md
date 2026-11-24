# ADR 3: No boot ROM, set the post-boot state directly

Status: accepted

## Context
A boot ROM is third-party firmware and contains a logo bitmap. It must not be in the repo or downloaded.

## Options
- Require the user to supply a boot ROM. Adds a setup step and a legal gray area.
- Start from the documented register and memory state after boot.

## Decision
Set the registers and I/O values directly to the documented post-boot state. No boot code and no logo data exist in the repo.

## Consequences
Boot timing effects are not modeled. Cartridge header checks do not rely on a boot logo comparison. `pocketcore-cli` sets the documented register values itself before it runs a ROM. Limits are listed in `docs/results.md`.
