# ADR 18: Snapshot, restore, rewind and fast forward

Status: accepted

## Context
The spec lists save states, rewind and fast forward as extras. The core has no single machine type: `Cpu` and `SysBus` are separate public structs, and the CLI `Machine` wraps them with serial and verdict logic. ADR 1 keeps the core free of I/O, and the spec asks for a versioned little-endian format with no serde dependency.

## Options
- Machine type: (a) add a `GameBoy` struct to the core that owns `Cpu` and `SysBus` and moves the CLI `Machine` logic into it; (b) free functions `snapshot(&Cpu, &SysBus)` and `restore(&mut Cpu, &mut SysBus, &[u8])`. Option (a) gives one entry point but changes the CLI and needs API choices (buttons, audio, serial) that this feature does not need. Option (b) adds no type because both structs are already public. Option (b) is used. A `GameBoy` type is planned for the web frontend.
- Encoding: (a) serde with a binary format; (b) plain bytes written by hand. Option (a) adds a dependency tree to the core. Option (b) is used. Its cost is a `save` and `load` pair next to the fields of each struct, because most fields are private. A field left out of a pair is caught by the determinism test (see Consequences).
- ROM: (a) store the ROM; (b) store an identity. Option (b) is used: the ROM length and the bytes at 0x14D, 0x14E and 0x14F (header checksum and global checksum). Two different ROMs with the same length and the same three bytes are not told apart.
- Size: (a) delta or compression; (b) none. Option (b) is used. The size is measured in `docs/benchmark.md`.
- Failed restore: (a) restore into a copy and swap; (b) load in place. Option (a) copies the whole cartridge ROM on every restore. Option (b) is used, so after an error other than a ROM mismatch the machine state is unspecified and the caller should rebuild it. A magic, version or ROM mismatch is found before any field changes.
- Rewind: a `VecDeque` of snapshot byte vectors, one snapshot every N frames, at most B kept.

## Decision
- All integers are little-endian. Flags are one byte, 0 or 1.
- Header, 15 bytes: magic `PCSN`, version u16 (1), cartridge present u8, ROM identity u64 (length in the low 32 bits, then the three header bytes).
- CPU, 25 bytes: A F B C D E H L, SP, PC, IME, halted, locked, EI delay, HALT bug flag, M-cycle count u64.
- Bus: 64 KB flat memory, timer (7), PPU (shade buffer, RGB buffer length and bytes, line, dot, window line counter, frame count), APU (registers, four channels, sequencer, rate, sample buffer), CGB state (banks, palette RAM, VRAM bank 1, WRAM banks 2 to 7), HDMA (5), then IF, IE, the OAM DMA fields and the half-step flag of double speed (10).
- Cartridge, only when present: RAM length u32 and bytes, RAM enable, bank registers, mode, and the MBC3 clock (total, last, now, latched registers and flags, 34 bytes).
- `restore` rejects bad magic, other versions, short input, a different ROM, trailing bytes and any field that would index outside its array later (PPU line and dot, bank numbers, channel positions, DMA position and source, sample counts, counters near the u64 limit). Each rejection is a `SnapshotError`.
- `RewindBuffer::push` drops the oldest snapshot when full. `pop_back(n)` removes the n newest and returns the last one removed. `on_frame` takes a snapshot on every Nth call. `rewind` restores it.
- `run_frames` runs whole frames counted in M-cycles. `fast_forward(speed)` runs `speed` frames, clamped to 1 to 16, for one output frame.

## Consequences
Tests in `crates/pocketcore-core/tests/snapshot.rs` check the header, CPU and tail bytes and the total length against hand-derived values, every truncation length, each error kind, a round trip per component, an MBC3 clock round trip, OAM DMA in flight and the clamp of fast forward. Property tests check that snapshot, restore and two more frames equal two straight frames for random programs on DMG and CGB, that restore never panics on random bytes, and that a damaged snapshot that still loads can run a frame without a panic. `rewind/tests.rs` checks the ring wrap and the order of `pop_back`. Removing one field from a `load` makes the determinism test fail.

Not built: the CLI has no save state or fast forward option, the snapshot has no compression, and the CLI serial buffer and verdict are not part of a snapshot. The MBC3 clock keeps the last time the frontend gave it, so a frontend calls `Cartridge::set_time` again after a restore. The audio sample buffer is part of the snapshot, so a caller drains it each frame or the snapshot grows up to 262,144 bytes.
