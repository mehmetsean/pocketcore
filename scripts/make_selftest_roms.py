"""Write five tiny self-made test ROMs into a folder.

Usage: python3 scripts/make_selftest_roms.py <empty folder>
The ROMs are written from scratch here, no third party code or data.
"""
import sys
from pathlib import Path

SPIN = [0x18, 0xFE]


def rom(code):
    r = bytearray(0x8000)
    r[0x100:0x103] = bytes([0xC3, 0x50, 0x01])
    r[0x150:0x150 + len(code)] = bytes(code)
    r[0x14D] = 0xE7  # header sum
    return bytes(r)


def serial(text):
    code = []
    for b in text.encode():
        code += [0x3E, b, 0xE0, 0x01, 0x3E, 0x81, 0xE0, 0x02]
    return rom(code + SPIN)


def signature(values):
    code = []
    for opcode, v in zip([0x06, 0x0E, 0x16, 0x1E, 0x26, 0x2E], values):
        code += [opcode, v]
    return rom(code + [0x40] + SPIN)


def main():
    if len(sys.argv) != 2:
        print("usage: make_selftest_roms.py <folder>", file=sys.stderr)
        return 2
    folder = Path(sys.argv[1])
    if folder.is_symlink():
        print("folder is a link", file=sys.stderr)
        return 2
    if folder.exists() and not folder.is_dir():
        print("path is not a folder", file=sys.stderr)
        return 2
    folder.mkdir(parents=True, exist_ok=True)
    if any(folder.iterdir()):
        print("folder is not empty", file=sys.stderr)
        return 2
    (folder / "a_serial_pass.gb").write_bytes(serial("Passed"))
    (folder / "b_serial_fail.gb").write_bytes(serial("Failed"))
    (folder / "c_regs_pass.gb").write_bytes(signature([3, 5, 8, 13, 21, 34]))
    (folder / "d_regs_fail.gb").write_bytes(signature([0x42] * 6))
    (folder / "e_spin_timeout.gb").write_bytes(rom(SPIN))
    return 0


if __name__ == "__main__":
    sys.exit(main())
