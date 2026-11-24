# ADR 5: Background and window drawn once per line

Status: accepted

## Context
Item 6 in docs/spec.md needs the background and window in a 160x144 framebuffer. ADR 4 gives the line timing. Sprites are item 7 and are not drawn yet.

## Options
- Draw one pixel per dot while in mode 3. Sees every mid-line register write, but needs a pixel FIFO.
- Draw the whole line at one chosen dot from the register values at that dot.

## Decision
Draw the whole line when mode 3 ends (dot 252, the first dot of mode 0). The PPU raises a "line due" flag at that dot. The bus sees the flag after each M-cycle and calls `render_line` with the 8 KB VRAM slice, so the PPU does not own VRAM and needs no bus reference. 252 is a multiple of 4, so the bus never draws late.

The framebuffer holds shade indices 0 to 3, after BGP. Rules used:
- LCDC bit 0 off gives white for the whole line, window included.
- LCDC bit 4 picks unsigned tile data at 0x8000 or signed ids around 0x9000. Bits 3 and 6 pick the background and window maps.
- Scroll uses SCX and SCY with wrap at 256 pixels in both directions.
- The window shows when LCDC bit 5 is set, LY >= WY and WX <= 166, starting at x = WX - 7. It has its own line counter that only counts lines where the window drew a pixel, and resets at line 0 and when the LCD turns off.

## Consequences
Cost is O(160) per visible line, nothing else per dot. Writes to SCX, SCY, BGP or LCDC during mode 3 take effect for the next line, not mid-line, which differs from hardware. The WX 0 to 6 glitches and the WY check at line 0 only are not modeled. A pixel FIFO stays open if a test ROM needs it, as in ADR 4.
