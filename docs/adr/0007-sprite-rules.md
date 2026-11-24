# ADR 7: Sprites drawn once per line

Status: accepted

## Context
Item 7 in docs/spec.md needs sprites (OBJ) in the framebuffer for DMG. ADR 5 draws the background and window once per line when mode 3 ends. Sprites follow the same timing.

## Options
- Draw sprites while the background is drawn, pixel by pixel, with a pixel FIFO.
- After the background pass, draw the chosen sprites over the line from the register and OAM values at that dot.

## Decision
`render_line` takes the VRAM slice and the 160 byte OAM slice. The bus passes both. After the background pass, if LCDC bit 1 is set, the PPU draws sprites for the line. Rules used:
- A sprite is on the line when LY is inside Y - 16 to Y - 16 + height. Height is 8, or 16 when LCDC bit 2 is set. OAM is scanned in order and the first 10 matches are kept. A sprite with X = 0 or X >= 168 is not visible but still takes a slot.
- Kept sprites are sorted by X, then by OAM index. The first sprite in that order that has a non-zero color at a pixel owns the pixel.
- Color 0 is transparent, so the next sprite shows through it.
- Flag bit 7 (BG priority): if the background color index at that pixel is 1 to 3, the sprite pixel is not drawn. The sprite still owns the pixel, so a sprite below it does not show there. With LCDC bit 0 off the background index is 0, so nothing is hidden.
- Flag bit 6 flips Y, bit 5 flips X, bit 4 picks OBP1 instead of OBP0. In 8x16 mode bit 0 of the tile index is ignored and Y flip swaps the two tiles.
- Sprites always use tile data at 0x8000, whatever LCDC bit 4 says.

## Consequences
Cost is O(40) to pick sprites plus O(80) pixels at most per visible line, so O(1) per line. Sprite fetch penalties on mode 3 length are not modeled; mode 3 stays fixed. Writes to OAM, OBP0 or OBP1 during mode 3 apply from the next line. The rules above are written from public hardware documentation and are checked only by hand-made vectors in `crates/pocketcore-core/src/ppu/sprite_tests.rs`, not yet by a public test ROM.
