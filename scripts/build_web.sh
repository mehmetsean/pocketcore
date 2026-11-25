#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -n "${WASM_TOOLCHAIN_BIN:-}" ]; then
  export PATH="$WASM_TOOLCHAIN_BIN:$PATH"
fi
target_dir="${CARGO_TARGET_DIR:-target}"
cargo build --release --target wasm32-unknown-unknown -p pocketcore-web
cp "$target_dir/wasm32-unknown-unknown/release/pocketcore_web.wasm" site/pocketcore.wasm
ls -l site/pocketcore.wasm
