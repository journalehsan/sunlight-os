"""Serve the Release Viewer on loopback using only the standard library."""
import argparse
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import time


class Viewer(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/api/releases":
            time.sleep(options.delay)
            if options.missing:
                self.send_error(404)
                return
            body = json.dumps(["1.2  Search filters", "1.1  Dark theme", "1.0  First release"]).encode()
            mime = "application/json"
        elif self.path in ("/", "/releases.js", "/away"):
            name = {"/": "releases.html", "/releases.js": "releases.js", "/away": "away.html"}[self.path]
            body = Path(__file__).with_name(name).read_bytes()
            mime = "text/javascript" if name.endswith(".js") else "text/html"
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", mime + "; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--delay", type=float, default=2)
    parser.add_argument("--missing", action="store_true")
    options = parser.parse_args()
    ThreadingHTTPServer(("127.0.0.1", 8765), Viewer).serve_forever()
