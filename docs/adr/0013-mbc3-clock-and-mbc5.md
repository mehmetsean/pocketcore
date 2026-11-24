# ADR 13: MBC3 clock and MBC5

Status: accepted

## Context
Item 2 in docs/spec.md lists MBC3 with a real time clock and MBC5. The core has no I/O and ADR 1 and docs/design.md say it holds no clock, so it cannot read the system time. A save must stay plain bytes.

## Options
- Clock source: (a) a `Clock` trait object inside the cartridge; (b) the frontend pushes the current Unix seconds with `set_time`. Option (a) makes `Cartridge` harder to keep `Clone` and `Debug`. Option (b) keeps the type plain and makes tests exact, because a test passes any number it wants.
- Counter model: (a) tick the counter once per emulated second; (b) store a total in seconds and add the difference between two pushed times when a register is latched or written. Option (b) also covers the time the emulator was closed.
- Save layout: (a) a second file for the clock; (b) append the clock bytes to the RAM bytes. Option (b) keeps one blob per game.
- MBC5 rumble types (0x1C to 0x1E): not added, because they need a rumble output that the core does not have.

## Decision
`Cartridge::set_time(unix_seconds)` stores the time; it does nothing on a cartridge without a clock. `has_rtc()` tells the frontend whether to call it. Time that goes backwards adds nothing. The first `set_time` on a clock that was not loaded from a save only sets the starting point and adds nothing, so passing the current Unix time to a new cartridge does not add the whole epoch. The first `set_time` after `load_ram` adds the time since the saved update; if the saved time is later than the given time, it is reduced to the given time. A time above 253402300799 (the year 9999) is ignored, so `set_time(u64::MAX)` cannot freeze the clock. Before the first `set_time`, a latch adds nothing.

Types accepted besides ADR 12: 0x0F to 0x13 (MBC3, with a clock for 0x0F and 0x10) and 0x19 to 0x1B (MBC5). Everything else, including 0x1C to 0x1E, returns `Unsupported`.

MBC3: 0x2000 to 0x3FFF selects a 7 bit ROM bank where 0 reads as 1; 0x4000 to 0x5FFF selects RAM bank 0 to 3 or clock register 0x08 to 0x0C; writing 0 then 1 to 0x6000 to 0x7FFF latches the clock. RAM banks 4 to 7 and clock registers read 0xFF when no clock is selected. The clock registers are seconds, minutes, hours, day low, and a high byte with day bit 8 (bit 0), halt (bit 6) and day carry (bit 7). The day counter has 9 bits, so it wraps after 512 days and sets the carry, which stays set until a write clears it. Halt stops the counter. Reads return the latched copy; writes change the live counter. A write to a field outside its range is reduced with a modulo instead of kept as raw bits, which real hardware may do differently.

MBC5: 0x2000 to 0x2FFF holds the low 8 bits of the ROM bank and 0x3000 to 0x3FFF holds bit 8. Bank 0 is selectable. 0x4000 to 0x5FFF holds a 4 bit RAM bank, giving up to 16 banks. As in ADR 12, bank numbers are reduced with a modulo.

Save: `save_ram()` returns the RAM bytes followed, on clock types only, by 18 bytes: 5 live registers, 5 latched registers and the Unix seconds of the last update as 8 little-endian bytes. `load_ram` takes exactly that length, otherwise `SaveLength`, and reduces out of range live clock values instead of failing. After a load, `set_time` with the current time adds the time that passed since the save, unless the clock is halted. The layout is this project's own and is not claimed to match the files of other emulators.

## Consequences
Cost is O(1) per access. Tests derive the clock values by hand from seconds, minutes, hours and days, check the latch sequence, the halt and carry bits, the 9 bit MBC5 bank and 16 RAM banks, and run proptest over bank selection and random write sequences. A fuzz target for cartridge parse is in `fuzz/`; it is outside the default workspace and needs nightly Rust and cargo-fuzz. The fuzz target has not been run in CI.
