#!/usr/bin/env bash
# Usage: scripts/selftest_suite.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
base="${TZ_SCRATCH:-${TMPDIR:-/tmp}}/tmp"
mkdir -p "$base"
work="$(mktemp -d "$base/XXXXXX")"
if [ -z "$work" ] || [ ! -d "$work" ]; then
  echo "selftest: no work folder" >&2
  exit 1
fi
trap 'rm -rf "${work:?}"' EXIT

python3 -I scripts/make_selftest_roms.py "$work/roms"
cargo run --release --quiet -p pocketcore-cli -- suite "$work/roms" --frames 300 > "$work/out.txt"
cat "$work/out.txt"

# table_of FILE: the self-test table and its Passed line
table_of() {
  sed -n '/^| ROM | Result | Detail |$/,/^Passed [0-9]* of [0-9]*\.$/p' "$1"
}

table_of docs/results.md > "$work/expected.txt"
if [ ! -s "$work/expected.txt" ]; then
  echo "selftest: no table found in docs/results.md" >&2
  exit 1
fi
if ! diff "$work/expected.txt" "$work/out.txt" > /dev/null; then
  echo "selftest: output differs from the table in docs/results.md" >&2
  exit 1
fi

# negative case: a changed table must be caught
sed 's/| a_serial_pass.gb | pass |/| a_serial_pass.gb | fail |/' "$work/expected.txt" > "$work/broken.txt"
if diff "$work/broken.txt" "$work/out.txt" > /dev/null; then
  echo "selftest: a broken table was not caught" >&2
  exit 1
fi

# the ROM maker must refuse bad folders
mkdir "$work/full"
touch "$work/full/x"
touch "$work/afile"
if python3 -I scripts/make_selftest_roms.py "$work/full" 2> /dev/null; then
  echo "selftest: maker accepted a non-empty folder" >&2
  exit 1
fi
if python3 -I scripts/make_selftest_roms.py "$work/afile" 2> /dev/null; then
  echo "selftest: maker accepted a file" >&2
  exit 1
fi
mkdir "$work/empty"
ln -s "$work/empty" "$work/link"
if python3 -I scripts/make_selftest_roms.py "$work/link" 2> /dev/null; then
  echo "selftest: maker accepted a link" >&2
  exit 1
fi
echo "selftest: ok"
