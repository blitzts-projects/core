#!/usr/bin/env python3
"""Run the async fetch() end-to-end verification against a local HTTP server."""

import os
import shutil
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "blitz-capi" / "examples" / "scriptc-app"
PORT = 18765


def main():
    sc = os.environ.get("SCRIPTC_BIN") or shutil.which("scriptc") or "/root/.nvm/versions/node/v24.24.0/bin/scriptc"
    out = Path(os.environ.get("VERIFY_OUT", "/tmp/blitzts-dom-verify"))
    out.mkdir(parents=True, exist_ok=True)
    binary = out / "p2-fetch-verify"
    server = subprocess.Popen(
        [sys.executable, str(ROOT / "scripts" / "fetch-test-server.py"), str(PORT)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        for _ in range(50):
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/hello", timeout=0.2) as resp:
                    if resp.status == 200:
                        break
            except Exception:
                time.sleep(0.05)
        else:
            raise RuntimeError("local fetch test server did not start")
        subprocess.run([sc, "build", "p2-fetch-verify.ts", "--ffi", "ffi.json", "-o", str(binary)], cwd=APP, check=True)
        subprocess.run([str(binary)], check=True)
    finally:
        server.terminate()
        try:
            server.wait(timeout=5)
        except subprocess.TimeoutExpired:
            server.kill()


if __name__ == "__main__":
    main()
