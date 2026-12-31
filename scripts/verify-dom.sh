#!/usr/bin/env bash
# Compile and run the scriptc DOM regression suite against the local C ABI.
# Usage: scripts/verify-dom.sh [extra-file.ts ...]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/blitz-capi/examples/scriptc-app"
SC="${SCRIPTC_BIN:-/root/.nvm/versions/node/v24.24.0/bin/scriptc}"
OUT="${VERIFY_OUT:-/tmp/blitzts-dom-verify}"
mkdir -p "$OUT"

DEFAULT=(main p0-verify p0-resource-verify p0-observers-verify p1-verify window-open-demo)
CASES=("$@")
if [ ${#CASES[@]} -eq 0 ]; then
  CASES=("${DEFAULT[@]}")
fi

cd "$APP"
for name in "${CASES[@]}"; do
  src="${name%.ts}.ts"
  bin="$OUT/${name%.ts}"
  echo "=== $src ==="
  "$SC" build "$src" --ffi ffi.json -o "$bin"
  "$bin"
done
echo "=== verify-dom: ${#CASES[@]} cases passed ==="
