# ADR 16: CGB mode with banks, palettes and double speed

Status: accepted

## Context
Item 10 in docs/spec.md adds CGB features to a core that runs DMG code (ADR 4, 5, 7). DMG output must not change, and the PPU and APU stay at the normal rate while the CPU and timer double.

## Options
- Memory banks: (a) store every bank in its own array and map all of 0x8000 to 0x9FFF and 0xC000 to 0xDFFF; (b) keep bank 0 of VRAM and WRAM banks 0 and 1 in the flat memory and add arrays only for VRAM bank 1 and WRAM banks 2 to 7. Option (b) leaves DMG code and OAM DMA untouched.
- Double speed: (a) tick everything twice per M-cycle in normal mode and once in double; (b) tick DMA and the timer every M-cycle and the PPU and APU every second M-cycle in double speed. Option (b) changes nothing in the PPU and APU.
- CGB rendering: (a) one renderer with a CGB switch; (b) a separate line renderer with its own color buffer. Option (b) leaves the DMG renderer and its tests as they are, at the cost of repeating the background position code.
- Mode flag: header byte 0x143 equal to 0x80 or 0xC0 turns CGB mode on, as Pan Docs describes (https://gbdev.io/pandocs/The_Cartridge_Header.html). Other values leave DMG mode.

## Decision
- Option (b) in all three choices.
- CGB registers (KEY1, VBK, BCPS, BCPD, OCPS, OCPD, SVBK) exist only in CGB mode. In DMG mode they are plain memory.
- KEY1 bit 0 arms a switch. STOP with the bit set toggles the speed, clears the bit and does not halt. The pause of a real speed switch is not modeled.
- The APU frame sequencer reads timer counter bit 13 at double speed, so it keeps its rate in real time.
- SVBK value 0 selects bank 1. Reads of the unused bits return 1, as Pan Docs describes.
- Color RAM index registers keep bits 0 to 5 and bit 7; bit 6 reads 1, as Pan Docs describes. A data write moves the index only when bit 7 is set, wrapping from 63 to 0. Reads never move it.
- Colors are RGB555, red in bits 0 to 4. Each 5 bit value v becomes `v << 3 | v >> 2`, so 31 maps to 255 and 16 maps to 132. This is a plain expansion, not a color-correction curve.
- BG attributes: bits 0 to 2 palette, bit 3 tile bank, bit 5 X flip, bit 6 Y flip, bit 7 priority over sprites. LCDC bit 0 clear makes sprites win over every priority bit and does not blank the background.
- CGB sprites use the OBJ palette and tile bank from the OAM flags and are ordered by OAM index. Other CGB sprite rules are left to the next CGB item.

## Consequences
DMG tests pass unchanged. Unit tests hold values derived by hand from the register rules and from the double speed arithmetic: a VBlank takes 144 x 456 / 4 M-cycles at normal speed and twice that at double speed, and the timer counts the same per CPU cycle. Property tests check palette auto-increment against a plain model and WRAM bank mapping against a per-bank model. They do not prove hardware accuracy, and no public CGB test ROM has been run.

Not modeled: echo RAM at 0xE000 to 0xFDFF is not mirrored to banked WRAM in CGB mode, palette and VRAM access limits in mode 3 (not tested either), the speed switch pause and DIV reset, an APU frame sequencer re-sync at the switch (the next tick reads the new DIV bit instead), HDMA, post-boot register values for CGB, and the CGB sprite rules beyond palette, bank and index order.
