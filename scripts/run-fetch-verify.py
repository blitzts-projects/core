#!/usr/bin/env python3
"""Run the async fetch() end-to-end verification against a local HTTP server."""

import json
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
FORM_LOG = Path("/tmp/blitz-form-requests.jsonl")


def main():
    sc = os.environ.get("SCRIPTC_BIN") or shutil.which("scriptc") or "/root/.nvm/versions/node/v24.24.0/bin/scriptc"
    out = Path(os.environ.get("VERIFY_OUT", "/tmp/blitzts-dom-verify"))
    out.mkdir(parents=True, exist_ok=True)
    FORM_LOG.unlink(missing_ok=True)
    env = dict(os.environ, BLITZ_FORM_LOG=str(FORM_LOG))
    server = subprocess.Popen(
        [sys.executable, str(ROOT / "scripts" / "fetch-test-server.py"), str(PORT)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        env=env,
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
        for case in ["p2-fetch-verify", "p2-form-verify", "p2-fetch-abort-formdata-verify"]:
            binary = out / case
            subprocess.run([sc, "build", f"{case}.ts", "--ffi", "ffi.json", "-o", str(binary)], cwd=APP, check=True)
            subprocess.run([str(binary)], check=True)
        # Allow any in-flight background HTTP threads to finish posting.
        for _ in range(50):
            if FORM_LOG.exists() and len(FORM_LOG.read_text(encoding="utf-8").splitlines()) >= 2:
                break
            time.sleep(0.05)
        records = [json.loads(line) for line in FORM_LOG.read_text(encoding="utf-8").splitlines()]
        if len(records) != 2:
            raise RuntimeError(f"expected 2 form POSTs (preventDefault suppressed one), got {len(records)}")
        for rec in records:
            if rec["method"] != "POST" or "multipart/form-data" not in rec["contentType"]:
                raise RuntimeError(f"unexpected form submission: {rec}")
            for expected in ["title", "edited-title", 'filename="alpha.txt"', "alpha content", 'filename="beta.md"', "# beta"]:
                if expected not in rec["body"]:
                    raise RuntimeError(f"missing {expected!r} in multipart body")
        print("form POST verification: 2 multipart uploads OK")
    finally:
        server.terminate()
        try:
            server.wait(timeout=5)
        except subprocess.TimeoutExpired:
            server.kill()


if __name__ == "__main__":
    main()
