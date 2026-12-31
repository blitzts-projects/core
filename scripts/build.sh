#!/usr/bin/env bash
# Rebuild the C ABI and regenerate bindings against a pristine upstream clone.
# Override BLITZ_UPSTREAM if the upstream checkout is not at /workspace/blitz.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 scripts/sync_patches.py --upstream "${BLITZ_UPSTREAM:-/workspace/blitz}"
cargo build -p blitz-capi --release
cargo run -p blitz-capi --example gen_bindings
