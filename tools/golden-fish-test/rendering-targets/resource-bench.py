#!/usr/bin/env python3
"""Measure Rapid Rabbit presentation with a deterministic loopback workload."""
import argparse
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from math import ceil
import os
from pathlib import Path
import re
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from threading import Lock, Thread
from time import monotonic, sleep


ROUTES = {
    "/": (0.03, "text/html", b"""<!doctype html><title>Resource timing</title>
<link rel=stylesheet href=/a.css><link rel=stylesheet href=/b.css>
<link rel=stylesheet href=/c.css><link rel=stylesheet href=/d.css>
<link rel=stylesheet href=/d.css><main><h1>Resource timing</h1>
<input aria-label="Test control"><img src=/image.svg width=64 height=32></main>"""),
    "/a.css": (0.22, "text/css", b"main{background:#985240}"),
    "/b.css": (0.08, "text/css", b"main{background:#426399}"),
    "/c.css": (0.20, "text/css", b"main{background:#985240}"),
    "/d.css": (0.07, "text/css", b"main{background:#126459}"),
    "/image.svg": (0.10, "image/svg+xml",
                   b'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"><rect width="64" height="32" fill="#065"/></svg>'),
}


class Workload(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path not in ROUTES:
            self.send_error(404)
            return
        delay, mime, body = ROUTES[self.path]
        with self.server.lock:
            self.server.active += 1
            self.server.maximum = max(self.server.maximum, self.server.active)
            row = {"path": self.path, "start_ms": (monotonic() - self.server.started) * 1000}
            self.server.requests.append(row)
        try:
            sleep(delay)
            self.send_response(200)
            self.send_header("Content-Type", mime)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)
        finally:
            with self.server.lock:
                row["end_ms"] = (monotonic() - self.server.started) * 1000
                self.server.active -= 1

    def log_message(self, *_):
        pass


def usage(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    memory = Path(f"/proc/{pid}/status").read_text()
    process = {key: int(re.search(rf"^{key}:\s+(\d+)", memory, re.M)[1]) * 1024
               for key in ("VmHWM", "VmRSS")}
    process["cpu_ms"] = (int(fields[11]) + int(fields[12])) * 1000 / os.sysconf("SC_CLK_TCK")
    process["threads"] = int(fields[17])
    process["open_fds"] = len(list(Path(f"/proc/{pid}/fd").iterdir()))
    return process


def sample(binary, output, index):
    with TemporaryDirectory() as config, ThreadingHTTPServer(("127.0.0.1", 0), Workload) as server:
        server.lock, server.active, server.maximum, server.requests = Lock(), 0, 0, []
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        logfile = output / f"sample-{index:02}.log"
        env = dict(os.environ, XDG_CONFIG_HOME=config)
        env.pop("DISPLAY", None)
        with logfile.open("wb") as log:
            server.started = monotonic()
            child = subprocess.Popen([binary, f"http://127.0.0.1:{server.server_port}/"],
                                     stdout=log, stderr=log, env=env)
        try:
            for _ in range(600):
                trace = logfile.read_text(errors="replace")
                if "milestone=page-ready" in trace and "milestone=visible-images-complete" in trace:
                    break
                if child.poll() is not None:
                    raise RuntimeError(f"Rabbit exited. See {logfile}")
                sleep(0.01)
            else:
                raise RuntimeError(f"Rabbit did not settle. See {logfile}")
            presented = usage(child.pid)
            sleep(0.25)
            settled = usage(child.pid)
            metrics = {}
            for match in re.finditer(r"milestone=(\S+) (.*)", trace):
                metrics[match[1]] = {
                    key: int(wrapped or bare)
                    for key, wrapped, bare in re.findall(r"(\w+)=(?:Some\((\d+)\)|(\d+))", match[2])
                }
            with server.lock:
                requests = list(server.requests)
                if server.active or len(requests) != len(ROUTES):
                    raise RuntimeError(f"Unexpected requests or unresolved work. See {logfile}")
            timing = {row["path"]: row["end_ms"] - row["start_ms"] for row in requests}
            if set(timing) != set(ROUTES):
                raise RuntimeError(f"Missing resource. See {logfile}")
            sheets = [row for row in requests if row["path"].endswith(".css")]
            layout = re.search(r"style_ms=(\d+) layout_ms=(\d+) worker=yes", trace)
            return {"style_ms": int(layout[1]), "layout_ms": int(layout[2]),
                    "requests": requests, "resource_ms": timing,
                    "max_in_flight": server.maximum, "presentation": metrics,
                    "stylesheet_window_ms": max(row["end_ms"] for row in sheets) -
                    min(row["start_ms"] for row in sheets),
                    "at_presentation": presented, "settled": settled}
        finally:
            child.terminate()
            child.wait(timeout=5)
            server.shutdown()
            thread.join()


def summarize(samples):
    ordered = sorted(samples)
    return {"median": median(ordered), "p95": ordered[ceil(len(ordered) * 0.95) - 1]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--repeat", type=int, default=10)
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error("--repeat must be positive")
    args.output.mkdir()
    binary = args.binary.resolve()
    runs = [sample(binary, args.output, index) for index in range(1, args.repeat + 1)]
    measures = {
        "document_ms": lambda row: row["resource_ms"]["/"],
        "image_ms": lambda row: row["resource_ms"]["/image.svg"],
        "stylesheet_window_ms": lambda row: row["stylesheet_window_ms"],
        "first_document_ms": lambda row: row["presentation"]["initial-document"]["initial_us"] / 1000,
        "visible_images_complete_ms": lambda row: row["presentation"]["visible-images-complete"]["visible_complete_us"] / 1000,
        "ready_ms": lambda row: row["presentation"]["page-ready"]["page_ready_us"] / 1000,
        "peak_rss_bytes": lambda row: row["at_presentation"]["VmHWM"],
        "settled_rss_bytes": lambda row: row["settled"]["VmRSS"],
        "cpu_ms_at_presentation": lambda row: row["at_presentation"]["cpu_ms"],
        "cpu_ms_settlement_delta": lambda row: row["settled"]["cpu_ms"] - row["at_presentation"]["cpu_ms"],
        "max_in_flight": lambda row: row["max_in_flight"],
        "style_ms": lambda row: row["style_ms"],
        "layout_ms": lambda row: row["layout_ms"],
    }
    result = {"sha256": sha256(binary.read_bytes()).hexdigest(), "sample_count": len(runs),
              "cache": "cold process per sample, HTTP no-store, repeated sheet URL within document",
              "summary": {name: summarize([measure(row) for row in runs])
                          for name, measure in measures.items()}, "samples": runs}
    (args.output / "results.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
