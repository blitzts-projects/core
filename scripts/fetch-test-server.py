#!/usr/bin/env python3
"""Tiny local HTTP server for fetch() end-to-end verification."""

import json
import os
import sys
import time
from http.server import BaseHTTPRequestHandler, HTTPServer

FORM_LOG = os.environ.get("BLITZ_FORM_LOG", "/tmp/blitz-form-requests.jsonl")


class Handler(BaseHTTPRequestHandler):
    def log_message(self, _format, *_args):
        return

    def _record_form(self, body):
        record = {
            "method": self.command,
            "path": self.path,
            "contentType": self.headers.get("Content-Type", ""),
            "body": body.decode("utf-8", errors="replace"),
        }
        with open(FORM_LOG, "a", encoding="utf-8") as log:
            log.write(json.dumps(record) + "\n")
        payload = json.dumps({"ok": True, "length": len(body)}).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def _echo_json(self, payload_obj):
        payload = json.dumps(payload_obj).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        if self.path == "/hello":
            body = b"hello from http"
            self.send_response(200)
            self.send_header("Content-Type", "text/plain")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif self.path == "/slow":
            time.sleep(1.2)
            body = b"slow response"
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif self.path.startswith("/form"):
            self._record_form(b"")
        else:
            body = b"not found"
            self.send_response(404)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(length)
        if self.path == "/echo":
            self._echo_json({"received": body.decode("utf-8")})
        elif self.path == "/upload":
            self._echo_json({
                "contentType": self.headers.get("Content-Type", ""),
                "body": body.decode("utf-8", errors="replace"),
            })
        elif self.path.startswith("/form"):
            self._record_form(body)
        else:
            self.send_response(404)
            self.end_headers()


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 18765
    server = HTTPServer(("127.0.0.1", port), Handler)
    server.serve_forever()


if __name__ == "__main__":
    main()
