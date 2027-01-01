#!/usr/bin/env bash
# Compile and run the scriptc DOM regression suite against the local C ABI.
# Usage: scripts/verify-dom.sh [extra-file.ts ...]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/blitz-capi/examples/scriptc-app"
SC="${SCRIPTC_BIN:-/root/.nvm/versions/node/v24.24.0/bin/scriptc}"
OUT="${VERIFY_OUT:-/tmp/blitzts-dom-verify}"
mkdir -p "$OUT"

DEFAULT=(main p0-verify p0-resource-verify p0-observers-verify p0-web-compat-verify p1-verify window-open-demo p2-file-verify p2-fetch-verify p3-openidea-p0-verify p3-openidea-p1-verify p3-openidea-boot-verify p3-svg-verify custom-elements-verify shadow-dom-verify message-channel-verify)
CASES=("$@")
if [ ${#CASES[@]} -eq 0 ]; then
  CASES=("${DEFAULT[@]}")
fi

cd "$APP"
for name in "${CASES[@]}"; do
  if [ "${name%.ts}" = "p2-fetch-verify" ]; then
    continue
  fi
  src="${name%.ts}.ts"
  bin="$OUT/${name%.ts}"
  echo "=== $src ==="
  "$SC" build "$src" --ffi ffi.json -o "$bin"
  "$bin"
done
if [ ${#CASES[@]} -eq 0 ] || [[ " ${CASES[*]} " == *" p2-fetch-verify "* ]]; then
  echo "=== p2-fetch-verify.ts ==="
  python3 "$ROOT/scripts/run-fetch-verify.py"
fi
echo "=== verify-dom: ${#CASES[@]} cases passed ==="
