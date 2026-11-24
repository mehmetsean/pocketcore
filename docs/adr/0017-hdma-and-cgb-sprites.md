# ADR 17: HDMA and CGB sprite rules

Status: accepted

## Context
ADR 16 left HDMA and the remaining CGB sprite rules open. The bus already routes the CGB registers, and the PPU already draws a line when mode 3 ends.

## Options
- HDMA state: (a) inside `Cgb`; (b) a small `Hdma` type that only holds registers and counters and hands out block addresses, while `SysBus` does the copying. Option (b) keeps the register rules testable without a bus.
- General transfer timing: (a) copy at once and charge no time; (b) copy at once, then tick the bus 8 M-cycles per block (16 CPU M-cycles at double speed, the same time as 8 at normal speed). Option (b) keeps the PPU and timer in step with the stall.
- HBlank block: (a) copy when mode 3 ends, in the same step as the line draw; (b) model the 8 M-cycle CPU stall too. Option (a) is used, so the stall of an HBlank block is not modeled.

## Decision
- Registers FF51 to FF55 exist only in CGB mode. In DMG mode they are plain memory.
- Source is `FF51:FF52 & 0xFFF0`. Destination is `0x8000 | (FF53:FF54 & 0x1FF0)`. Both advance by 16 per block. The destination wraps inside 0x8000 to 0x9FFF and the source wraps at 0xFFFF.
- A write to FF55 with bit 7 clear starts a general transfer of `(value & 0x7F) + 1` blocks. Option (b) of the timing choice applies.
- A write with bit 7 set starts an HBlank transfer. One block is copied each time mode 3 ends on a visible line. Nothing is copied with the LCD off or in VBlank, and a block is not copied at the start of the transfer even if the PPU is already in HBlank.
- Writing bit 7 clear while an HBlank transfer runs cancels it. FF55 then reads `0x80 | blocks left - 1`. While it runs FF55 reads `blocks left - 1`. When idle or finished it reads 0xFF.
- Copies read through the same path as OAM DMA, so the WRAM bank in use applies to the source. A source in VRAM follows VBK too (a test checks bank 1), but real hardware does not define that case. The destination is VRAM bank 0 or 1 as VBK selects. VRAM is written before the stall of a general transfer elapses: all blocks are copied first, then the bus ticks. FF51 to FF54 read 0xFF. VBK and SVBK are read again for every HBlank block, so a change between blocks moves the next block to the new destination bank and source bank (a bus test checks this).
- CGB sprites: OAM flag bit 3 picks the tile bank, bits 0 to 2 pick the OBJ palette, and the lowest OAM index wins where sprites overlap, whatever the X value. A sprite pixel that loses to the BG priority rules still blocks sprites with a higher index. LCDC bit 0 clear puts every sprite over the background and over the BG attribute priority bit. These rules were already in `render_line_cgb` after ADR 16 and are now covered by tests.

## Consequences
Unit tests check block addresses and counts by hand-derived values and with a property test over source, destination and length. Bus tests check the copy against a plain model, the stall length in M-cycles, the exact dot where an HBlank block lands (252, the end of mode 3 in ADR 4), cancel and the FF55 read values. A mini-ROM runs a CGB sprite scene through the CLI and its picture hash is compared with a picture built by hand and with a value computed outside the Rust code by `scripts/cgb_sprite_hash.py` (run it with python3). The picture is one row of two sprites, so the hash pins that row only. No public CGB test ROM has been run, so none of this proves hardware accuracy.

Not modeled: the CPU stall of an HBlank block, a transfer stopping at the end of VRAM, HDMA while the CPU is halted or in STOP, and the first block when a transfer starts inside HBlank. Sources at 0xE000 and above and sources in VRAM (0x8000 to 0x9FFF) are undefined on hardware, which rejects them; this core accepts any source address and reads it like OAM DMA does.
