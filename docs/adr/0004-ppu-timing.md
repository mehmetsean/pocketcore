# ADR 4: Scanline PPU timed by dots

Status: accepted

## Context
The PPU must raise VBlank and STAT interrupts and show modes and LY at the right dot. Pixel output comes later. This covers the timing half of the PPU part 1 item (item 6) in docs/spec.md; background and window drawing is the other half.

## Options
- Scanline renderer: keep a dot counter, derive the mode from it, draw a whole line at once. Simple, O(1) per dot.
- Dot-stepped pixel FIFO: exact, but much more code and state.

## Decision
Scanline model timed by dots. A line is 456 dots, a frame is 154 lines (70224 dots). Mode 2 is dots 0 to 79, mode 3 is dots 80 to 251 (fixed 172 dots), mode 0 is the rest, mode 1 is lines 144 to 153. The bus ticks the PPU 4 dots per M-cycle (ADR 2). The STAT line is the OR of the enabled sources, and the interrupt fires only on a 0 to 1 change. With the LCD off, LY is 0, the mode is 0 and the dot counter is reset; turning it on starts at line 0, dot 0.

Mode 3 stays fixed. It becomes variable (sprites, scroll, window) only if a timing test needs it. Moving to a FIFO is open under the same condition.

## Consequences
Cost is O(1) per dot, and a naive division model in the tests checks the mode and LY over 3 frames. Known gaps: the first line after LCD on, the mode 2 STAT quirk at line 144, and LY=LYC timing at the line edge are simplified. LY reads 153 for all of line 153 here. Hardware is believed to read 0 from about dot 4 of line 153, but no test ROM or cited source checks this yet. Turning the LCD on with STAT bit 5 or LYC=0 already enabled fires the interrupt at once, which is believed to differ from hardware, not yet checked on a test ROM. Drawing was added later (ADR 5, ADR 7).
