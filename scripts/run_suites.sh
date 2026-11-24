#!/usr/bin/env bash
# Usage: scripts/run_suites.sh <folder> [frames]
set -euo pipefail

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
  echo "usage: scripts/run_suites.sh <folder> [frames]" >&2
  exit 2
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
if [ "$#" -eq 2 ]; then
  cargo run --release --quiet -p pocketcore-cli -- suite "$1" --frames "$2"
else
  cargo run --release --quiet -p pocketcore-cli -- suite "$1"
fi
