#!/usr/bin/env bash
# Usage: scripts/selftest_suite.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
python3 -I scripts/make_selftest_roms.py "$work/roms"
cargo run --release --quiet -p pocketcore-cli -- suite "$work/roms" --frames 300 > "$work/out.txt"
cat "$work/out.txt"
expected="$(cat <<'TABLE'
| ROM | Result | Detail |
| --- | --- | --- |
| a_serial_pass.gb | pass | serial Passed |
| b_serial_fail.gb | fail | serial Failed |
| c_regs_pass.gb | pass | register signature 3 5 8 13 21 34 |
| d_regs_fail.gb | fail | register signature 0x42 |
| e_spin_timeout.gb | timeout | no verdict in 300 frames |

Passed 2 of 5.
TABLE
)"
if [ "$(cat "$work/out.txt")" != "$expected" ]; then
  echo "selftest: output differs from the expected table" >&2
  exit 1
fi
echo "selftest: ok"
