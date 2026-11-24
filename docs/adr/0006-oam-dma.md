# ADR 6: OAM DMA in the system bus

Status: accepted

## Context
Item 6 in docs/spec.md includes OAM DMA (FF46). Sprites that use OAM come in item 7, but programs copy sprite data with DMA, so the copy and the bus blocking come first.

## Decision
`SysBus` owns the DMA state. A write to FF46 stores the value, sets the source to value x 256 (values 0xE0 and up use 0xC000 to 0xDFFF, so 0xFE and 0xFF read WRAM) and starts a copy. The copy has one delay M-cycle after the write, then moves one byte per M-cycle for 160 M-cycles into 0xFE00 to 0xFE9F. While it copies, reads outside 0xFF80 to 0xFFFE return 0xFF and writes there are dropped. Blocking is HRAM-only, so I/O registers and IE are also blocked while DMA runs (a simplification). FF46 itself stays readable and writable, so a new write restarts the copy from byte 0. The source is read from the cartridge for 0x0000 to 0x7FFF and 0xA000 to 0xBFFF when one is attached (ADR 12), otherwise from the flat memory array.

## Consequences
Cost is O(1) per M-cycle. OAM and VRAM access blocking by PPU mode, and the exact bus conflict cases of real hardware (for example reads from the source bus returning DMA bytes), are not modeled yet.
