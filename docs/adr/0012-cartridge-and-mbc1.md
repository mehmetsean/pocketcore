# ADR 12: Cartridge module and MBC1

Status: accepted

## Context
Item 2 in docs/spec.md needs a header parse, mappers and battery RAM. The core has no I/O, so the cartridge has to work on plain bytes. Input comes from outside, so no input may cause a panic.

## Options
- Parse and map in one struct with a mapper enum, or one trait object per mapper. The enum is smaller and keeps the type `Clone` and `Debug`; a trait object helps only once there are many mappers.
- Keep the cartridge inside `SysBus` always, or as an `Option`. An `Option` keeps the flat memory path that earlier tests use.
- Trust the header, or validate it. Validation costs a few lines and gives typed errors.

## Decision
`Cartridge::parse(&[u8]) -> Result<Cartridge, CartError>` checks, in order: length of at least 0x150, header checksum at 0x14D (x = x - byte - 1 over 0x134 to 0x14C), type, ROM size code (0 to 8, 32 KB shifted left by the code), RAM size code, and that the image length equals the declared ROM size. A header made only of zero bytes has checksum 0xE7, which a test uses as a hand-derived value. `CartError` is a plain enum with `Display` and `Error`, and has no panics: all indexing uses a bank number reduced with a modulo.

Types 0x00 (ROM only) and 0x01 to 0x03 (MBC1, with RAM, with battery) are accepted. Other types return `Unsupported`. The 2 KB RAM code is rejected. The RAM size code is checked for every type, but RAM is allocated only for types that have it.

MBC1 registers: 0x0000 to 0x1FFF enable RAM when the low nibble is 0xA; 0x2000 to 0x3FFF holds a 5 bit bank where 0 reads as 1; 0x4000 to 0x5FFF holds a 2 bit upper register; 0x6000 to 0x7FFF selects the mode. In mode 0 the low window is bank 0 and RAM bank 0. In mode 1 the upper register also selects the low window bank (upper x 32) and the RAM bank. The bank number is taken modulo the number of banks, which equals masking because every size is a power of two. A disabled or missing RAM reads 0xFF and ignores writes.

`save_ram()` returns a copy of the RAM and `load_ram(&[u8])` accepts only the exact RAM length, otherwise `SaveLength`. `has_battery()` tells the frontend whether to store it.

`SysBus` holds `Option<Cartridge>`. With one attached, 0x0000 to 0x7FFF and 0xA000 to 0xBFFF go to it, including as the OAM DMA source. `SysBus::new()` keeps flat memory there.

## Consequences
Cost is O(1) per access. Tests use ROM arrays built in test code. A property test checks bank wrap over random draws from the nine ROM sizes, and another checks that parse never panics on random bytes. MBC3 with RTC and MBC5 are planned to be added as new `Mapper` variants. MBC1 multicart wiring is not modeled.
