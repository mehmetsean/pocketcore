"""Recompute the CGB sprite scene hash without any Rust code.

Usage: python3 scripts/cgb_sprite_hash.py
Picture: 160 x 144 RGB. Row 0 has 4 green pixels, then 8 red pixels.
Everything else is black. Hash: FNV-1a 64 over the RGB bytes.
"""

WIDTH = 160
HEIGHT = 144
EXPECTED = 0x8C27979C453FE4A1

picture = bytearray(WIDTH * HEIGHT * 3)
for x in range(0, 4):
    picture[x * 3 + 1] = 255
for x in range(4, 12):
    picture[x * 3] = 255

h = 0xCBF29CE484222325
for byte in picture:
    h ^= byte
    h = (h * 0x100000001B3) % (1 << 64)

print(hex(h))
if h != EXPECTED:
    raise SystemExit("hash differs from the pinned value")
