#!/usr/bin/env python3
"""Local LibreTranslate-compatible mock server for the translate CLI test.

Usage: mock-libretranslate.py <requests.jsonl> <port-file>
Listens on 127.0.0.1 with an ephemeral port and writes the port to port-file.
"""
import json
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LOG = sys.argv[1]
PORT_FILE = sys.argv[2]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        raw = self.rfile.read(length)
        record = {
            "path": self.path,
            "content_type": self.headers.get("Content-Type"),
            "body": None,
        }
        if self.path == "/redir/translate":
            # Redirects must never be followed by the client (TL-18).
            with open(LOG, "a", encoding="utf-8") as f:
                f.write(json.dumps(record, ensure_ascii=False) + "\n")
            self.send_response(302)
            self.send_header("Location", "http://example.invalid/steal")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path != "/translate":
            self.reply(404, {"error": "not found"})
            return
        try:
            body = json.loads(raw.decode("utf-8"))
        except Exception:
            self.reply(400, {"error": "bad json"})
            return
        record["body"] = body
        with open(LOG, "a", encoding="utf-8") as f:
            f.write(json.dumps(record, ensure_ascii=False) + "\n")
        if body.get("q") in ("طويل", "long"):
            # Long reply (5000 chars) for the UI-responsiveness and cancel tests.
            self.reply(200, {"translatedText": "مرحبا" * 1000})
            return
        if str(body.get("q", "")).startswith("ط") and len(str(body.get("q", ""))) > 4:
            # 5000 Latin characters for the X11 cancel test. Under the Arabic
            # layout X11 cannot type Latin directly, so it uses the slower
            # spare-key-code path and hide reliably lands while typing runs.
            self.reply(200, {"translatedText": "abcde" * 1000})
            return
        if body.get("q") == "boom":
            self.reply(400, {"error": "bad input"})
            return
        if body.get("q") == "slow":
            # Delayed reply so the test can edit the panel while it is pending.
            time.sleep(0.6)
        text = "EN<{}>|{}|{}".format(
            body.get("q", ""), body.get("target", ""), body.get("source", "")
        )
        self.reply(200, {"translatedText": text})

    def reply(self, status, obj):
        data = json.dumps(obj, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
with open(PORT_FILE, "w", encoding="utf-8") as f:
    f.write(str(server.server_address[1]))
server.serve_forever()
