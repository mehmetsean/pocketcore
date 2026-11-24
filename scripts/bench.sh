#!/usr/bin/env bash
# Usage: scripts/bench.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if [ "$(uname -s)" = "Darwin" ]; then
  cpu="$(sysctl -n machdep.cpu.brand_string)"
else
  cpu="$(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ *//')"
fi

echo "cpu: $cpu"
echo "rustc: $(rustc --version)"
echo "command: cargo bench -p pocketcore-cli --bench core"
cargo bench --quiet -p pocketcore-cli --bench core 2>/dev/null
