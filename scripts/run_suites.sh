#!/usr/bin/env bash
# Usage: scripts/run_suites.sh [--skip-missing] <folder> [frames]
set -euo pipefail

skip=()
if [ "${1:-}" = "--skip-missing" ]; then
  skip=(--skip-missing)
  shift
fi

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
  echo "usage: scripts/run_suites.sh [--skip-missing] <folder> [frames]" >&2
  exit 2
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
frames=()
if [ "$#" -eq 2 ]; then
  frames=(--frames "$2")
fi
cargo run --release --quiet -p pocketcore-cli -- suite "$1" ${frames[@]+"${frames[@]}"} ${skip[@]+"${skip[@]}"}
