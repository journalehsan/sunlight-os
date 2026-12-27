#!/usr/bin/env python3
"""Offline rendering target runner around the GF-HARNESS-01 production CLI."""

import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import hashlib
from html.parser import HTMLParser
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import mimetypes
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
from threading import Thread
from urllib.error import HTTPError
from urllib.parse import urljoin, urlsplit
from urllib.request import build_opener, ProxyHandler

from compare import (additional_checks, check_counts, differences, geometry, history,
                     markdown, reference_checks, timings, visual, write_json)
from firefox_capture import Firefox, PROFILE

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
MANIFEST = HERE / "manifest.json"
DEFAULT_GF = REPO / "target/x86_64-unknown-linux-gnu/release/golden-fish-test"
NETWORK_GUARD = "GF_RENDERING_TARGETS_PRIVATE_NET"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read_json(path):
    return json.loads(path.read_text())


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


class ReferenceLinks(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links = []

    def handle_starttag(self, tag, attributes):
        attributes = dict(attributes)
        if tag == "link" and attributes.get("rel") in ("match", "mismatch"):
            self.links.append((attributes["rel"], attributes["href"]))


def collection():
    manifest = read_json(MANIFEST)
    if manifest["schema_version"] != 1:
        raise ValueError("Unsupported target collection schema")
    files = {}
    root = HERE / "site"
    for path in sorted(root.rglob("*")):
        if path.is_symlink() or not (path.is_dir() or path.is_file()):
            raise ValueError(f"Unexpected fixture entry {path}")
        if path.is_file():
            files["/" + path.relative_to(root).as_posix()] = path.read_bytes()
    hashes = {path: digest(data) for path, data in files.items()}
    if hashes != manifest["files"]:
        raise ValueError("Fixture hashes differ from the manifest. Review the source update first.")
    for target in manifest["targets"]:
        parser = ReferenceLinks()
        parser.feed(files[target["path"]].decode())
        if any(path not in files for path in target.get("assets", [])):
            raise ValueError(f"Unknown asset in {target['id']}")
        actual = [(relation, urljoin(target["path"], reference))
                  for relation, reference in parser.links]
        reftest = target.get("reftest")
        expected = [(reftest["relation"], reftest["path"])] if reftest else []
        if actual != expected or any(path not in files for _, path in actual):
            raise ValueError(f"Unexpected reftest links in {target['id']}: {actual}")
    return manifest, files


def private_network():
    """Re-exec with no network interfaces except this run's dedicated loopback."""
    if not os.environ.get(NETWORK_GUARD):
        os.execvp("unshare", ["unshare", "-Urn", "sh", "-c",
                             'ip link set lo up && exec "$@"', "gf-offline",
                             "env", f"{NETWORK_GUARD}=1", sys.executable, *sys.argv])
    if {name for _, name in socket.if_nameindex()} != {"lo"}:
        raise RuntimeError("Qualification requires an isolated loopback-only network namespace")


@contextmanager
def serve(files, port, log):
    published = {p: data for p, data in files.items() if not p.endswith((".md", "LICENSE"))}

    class FixtureHandler(SimpleHTTPRequestHandler):
        def do_GET(self):
            url = urlsplit(self.path)
            data = published.get(url.path)
            static = url.query == "static=1" and url.path in (
                "/todo/index.html", "/controls/tasks.html",
            )
            if data is None or url.scheme or url.netloc or (url.query and not static):
                self.send_error(404)
                return
            scripts = "'self'" if not static and url.path in (
                "/todo/index.html", "/controls/tasks.html",
            ) else "'none'"
            media_type = mimetypes.guess_type(url.path)[0] or "application/octet-stream"
            self.send_response(200)
            self.send_header("Content-Type", media_type)
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Content-Security-Policy",
                             "default-src 'none'; base-uri 'none'; form-action 'none'; "
                             "style-src 'self' 'unsafe-inline'; img-src 'self' data:; "
                             f"script-src {scripts}; font-src 'self'")
            self.end_headers()
            self.wfile.write(data)

        def do_HEAD(self):
            self.send_error(405)

        def log_message(self, fmt, *values):
            print(fmt % values, file=log, flush=True)

    with ThreadingHTTPServer(("127.0.0.1", port), FixtureHandler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{port}"
        finally:
            server.shutdown()
            thread.join()


def command(argv, cwd=REPO):
    return subprocess.run(argv, cwd=cwd, text=True, capture_output=True, timeout=40)


def host_environment():
    def output(*argv):
        if not shutil.which(argv[0]):
            return None
        return command(argv).stdout.strip() or None

    return {
        "os_release": Path("/etc/os-release").read_text(),
        "manjaro_release": Path("/etc/manjaro-release").read_text().strip()
        if Path("/etc/manjaro-release").is_file() else None,
        "package_identity": output("pacman", "-Q", "manjaro-release", "firefox", "glibc"),
        "kernel": os.uname().release, "arch": os.uname().machine,
        "virtualization": output("systemd-detect-virt"),
        "fontconfig_defaults": {family: output("fc-match", "-f", "%{family} / %{style}\n", family)
                                for family in ("sans-serif", "serif", "monospace", "Helvetica Neue")},
        "fontconfig_version": (command(["fc-match", "-V"]).stderr.strip()
                               if shutil.which("fc-match") else None),
        "locale": "en-US", "timezone": "UTC", "network": "private Linux namespace, loopback only",
    }


def reference_identity(binary):
    if not binary:
        return {"outcome": "BLOCKED", "reason": "installed Firefox unavailable"}
    path = Path(binary).resolve()
    for directory in (path.parent, Path("/usr/lib/firefox"), Path("/usr/lib64/firefox")):
        if (directory / "platform.ini").is_file():
            platform = dict(line.split("=", 1) for line in
                            (directory / "platform.ini").read_text().splitlines() if "=" in line)
            break
    else:
        platform = {}
    result = command([binary, "--version"])
    return {"name": "Firefox", "version": result.stdout.strip(),
            "gecko_version": platform.get("Milestone"), "gecko_build": platform.get("BuildID"),
            "gecko_revision": platform.get("SourceStamp"),
            "automation": "headless Marionette protocol 3", "profile_preferences": PROFILE}


def gf_run(binary, port, directory, source, size, steps, assertions, inspect=True):
    directory.mkdir()
    fixture = {
        "id": directory.name, "document": {"loopback": source},
        "viewport": dict(zip(("width", "height"), size)), "steps": steps,
        "assertions": assertions, "render": {"capture_on_step_failure": True},
    }
    write_json(directory / "fixture.json", fixture)
    argv = [binary, "run", str(directory / "fixture.json"), "--loopback-port", str(port),
            "--artifacts", str(directory)]
    if inspect:
        argv += ["--inspect", "all"]
    if binary:
        process = command(argv)
        if process.stderr:
            (directory / "golden-fish.stderr").write_text(process.stderr)
        try:
            result = json.loads(process.stdout)
        except json.JSONDecodeError:
            result = {"outcome": "BLOCKED", "diagnostics": ["Harness produced no JSON"]}
        result["command_exit"] = process.returncode
    else:
        result = {"outcome": "BLOCKED", "diagnostics": ["Golden Fish executable unavailable"]}
    # Make the saved result relocatable. Executable identity is carried by the harness build record.
    if "fixture_path" in result:
        result["fixture_path"] = "fixture.json"
    if result.get("visual"):
        for key in ("actual", "reference", "diff"):
            if isinstance(result["visual"].get(key), str):
                result["visual"][key] = Path(result["visual"][key]).name
    write_json(directory / "golden-fish.json", result)
    return result


def translate(actions):
    for action in actions:
        step = dict(action)
        operation = step["op"]
        if operation in ("text", "key"):
            del step["selector"]
        elif operation == "reload":
            step = {"op": "navigate", "url": "reload requires a browser navigation lifecycle"}
        yield step


def firefox_stage(browser, directory, url, target, actions, size, navigate):
    if browser is None:
        return {"outcome": "BLOCKED", "error": "Firefox session unavailable"}
    try:
        if navigate:
            browser.viewport(*size)
            browser.navigate(url)
        for action in actions:
            if action["op"] != "run_scripts":
                browser.action(action)
        metadata = browser.capture(directory, target["selectors"], target["properties"])
        expected_url = urlsplit(url)
        actual_url = urlsplit(metadata["url"])
        expected_scroll = next((a["y"] for a in actions if a["op"] == "scroll"), None)
        actual_scroll = metadata["scroll"][1]
        matched = (metadata["viewport"] == metadata["layout_viewport"] == size
                   and metadata["scale"] == 1 and not metadata["dark"]
                   and metadata["reduced_motion"] and metadata["locale"] == "en-US"
                   and metadata["ready_state"] == "complete"
                   and actual_url[:4] == expected_url[:4]
                   and (actual_scroll == expected_scroll if expected_scroll is not None
                        else not navigate or actual_scroll == 0))
        return metadata | {"outcome": "PASS" if matched else "FAIL"}
    except (OSError, RuntimeError) as error:
        return {"outcome": "FAIL", "error": str(error)}


def stage_capture(root, parent, stage_id, options, target, size, origin, browser,
                  path, prefix, actions, assertions, extra, navigate):
    directory = parent / stage_id
    golden = gf_run(options.gf, target["port"], directory, path, size, prefix, assertions)
    firefox = firefox_stage(browser, directory, origin + path, target, actions, size, navigate)
    write_json(directory / "firefox.json", firefox)
    capture = directory / "firefox.png"
    preserved = options.references.get((parent.relative_to(root).as_posix(), stage_id))
    if preserved:
        filename, expected = preserved
        reference_bytes = filename.read_bytes()
        if digest(reference_bytes) != expected or not capture.is_file() or digest(capture.read_bytes()) != expected:
            raise RuntimeError(f"Firefox capture differs from the preserved baseline: {filename}")
        capture.write_bytes(reference_bytes)
    comparison = visual(directory / "actual.png", directory / "firefox.png", directory, size,
                        target.get("regions", {"upper": [0, 0, 1, 0.5], "lower": [0, 0.5, 1, 1]}))
    golden_checks = [entry for entry in golden.get("checks", []) if entry["phase"] != "visual"]
    notes = []
    gf_geometry = geometry(golden, target["selectors"], target["properties"])
    reference = []
    if golden.get("inspection") and extra:
        layout = golden["inspection"]["layout"]
        golden_checks += additional_checks(extra, gf_geometry, layout["max_scroll_y"] > 0, size[0])
    if firefox.get("elements") is not None:
        reference = reference_checks(assertions, firefox)
        reference += additional_checks(extra, firefox["elements"],
                                       firefox["scroll_size"][1] > size[1], size[0])
        write_json(directory / "geometry-differences.json", differences(gf_geometry, firefox["elements"]))
    semantic = target.get("semantic_geometry", []) if stage_id in ("initial", "reftest-reference") else []
    semantic_checks = {}
    if semantic and golden.get("inspection"):
        semantic_checks["golden_fish"] = additional_checks(semantic, gf_geometry, False, size[0])
    if semantic and firefox.get("elements") is not None:
        semantic_checks["firefox"] = additional_checks(semantic, firefox["elements"], False, size[0])
    if firefox["outcome"] != "PASS":
        notes.append(f"Firefox capture {firefox['outcome']}. {firefox.get('error', 'Rendering conditions differ.')}")
    notes.extend(golden.get("diagnostics", []))
    scrolls = [step["y"] for step in prefix if step["op"] == "scroll"]
    if scrolls:
        for report, checks, observed in (
            (golden, golden_checks, (golden.get("visual") or {}).get("scroll_y")),
            (firefox, reference, (firefox.get("scroll") or [None, None])[1]),
        ):
            checks.append({"request": {"type": "scroll_offset", "expected": scrolls[-1]},
                           "observed": observed,
                           "outcome": ("NOT_RUN" if observed is None else
                                       "PASS" if observed == scrolls[-1] else "FAIL")})
        if any(checks[-1]["outcome"] != "PASS" for checks in (golden_checks, reference)):
            comparison["outcome"] = "FAIL"
    artifacts = {}
    for label, name in (
        ("Golden Fish PNG", "actual.png"), ("Firefox PNG", "firefox.png"),
        ("Side by side (Golden Fish left)", "side-by-side.png"), ("Raw RGB difference", "diff.png"),
        ("Golden Fish diagnostics", "golden-fish.json"), ("Firefox diagnostics", "firefox.json"),
        ("Element differences", "geometry-differences.json"), ("Harness fixture", "fixture.json"),
    ):
        file = directory / name
        if file.is_file():
            artifacts[label] = file.relative_to(root).as_posix()
    return {
        "id": stage_id, "artifacts": artifacts,
        "artifact_sha256": {label: digest((root / path).read_bytes())
                            for label, path in artifacts.items()},
        "visual": comparison, "golden_fish_timings_us": golden.get("timings_us", {}),
        "golden_fish_peak_rss_bytes": (golden.get("measurements") or {}).get("peak_process_rss_bytes"),
        "golden_outcome": golden["outcome"], "reference_capture": firefox["outcome"],
        "golden_checks": golden_checks, "reference_checks": reference,
        "semantic_geometry": semantic_checks,
        "unsupported": golden.get("unsupported", []),
        "resource_status": check_counts([{"outcome": r["status"]} for r in golden.get("resources", [])]),
        "notes": notes,
    }, golden


def summarize_checks(checks):
    outcomes = {check["outcome"] for check in checks}
    if "FAIL" in outcomes:
        return "FAIL"
    if "BLOCKED" in outcomes or "TIMEOUT" in outcomes:
        return "BLOCKED"
    if outcomes - {"PASS"}:
        return "PARTIAL" if "PASS" in outcomes or "UNSUPPORTED" in outcomes else "NOT_RUN"
    return "PASS" if outcomes else "NOT_RUN"


def reftest_result(test, reference, output, size, relation, name):
    metrics = visual(test / name, reference / name, output, size, {})
    if metrics["outcome"] == "PASS":
        equal = metrics["differing_pixels"] == 0
        metrics["outcome"] = "PASS" if equal == (relation == "match") else "FAIL"
    return metrics


def initial_metrics(golden, firefox):
    gf_times = golden.get("timings_us", {}) if golden.get("visual") else {}
    measurements = golden.get("measurements") or {}
    gf_usage = {key: measurements[key] for key in (
        "peak_process_rss_bytes", "document_bytes", "resource_bytes", "connected_dom_nodes",
        "layout_boxes", "retained_scene_objects") if key in measurements}
    nav = (firefox.get("navigation_timing_ms") or {}) if firefox["outcome"] == "PASS" else {}
    keys = ("responseEnd", "domInteractive", "domContentLoadedEventEnd", "loadEventEnd")
    return gf_times, gf_usage, {key: nav[key] for key in keys if key in nav}


def run_case(root, options, target, viewport, origin, browser, hashes):
    size = target["viewports_config"][viewport]
    key = f"{target['id']}/{viewport}"
    parent = root / key
    parent.mkdir(parents=True)
    source = target["path"]
    static = source + "?static=1" if target.get("scripts") else source
    assertions = list(target.get("assertions", []))
    if viewport in target.get("layout_by_viewport", {}):
        assertions.append(target["layout_by_viewport"][viewport])
    capture = lambda stage, path, steps, actions, checks, extra, navigate: stage_capture(
        root, parent, stage, options, target, size, origin, browser, path, steps, actions,
        checks, extra, navigate)
    initial, golden = capture("initial", static, [], [], assertions,
                                       target.get("checks", []), True)
    stages = [initial]
    unsupported = set(target.get("unsupported", [])) | set(initial["unsupported"])
    samples = []
    for index in range(1, options.samples + 1):
        directory = parent / f"sample-{index}"
        g = gf_run(options.gf, target["port"], directory, static, size, [], [], False)
        f = firefox_stage(browser, directory, origin + static, target, [], size, True)
        write_json(directory / "firefox.json", f)
        samples.append(initial_metrics(g, f))
    write_json(parent / "samples.json", samples)

    prefix = []
    for index, stage in enumerate(target.get("stages", [])):
        actions = stage["actions"]
        prefix.extend(translate(actions))
        navigate = index == 0 and target.get("scripts", False)
        result, _ = capture(stage["id"], source, prefix, actions,
                               stage.get("assertions", []), [], navigate)
        stages.append(result)
        unsupported.update(result["unsupported"])
    reftest = None
    if "reftest" in target:
        spec = target["reftest"]
        result, _ = capture("reftest-reference", spec["path"], [], [], [], [], True)
        stages.append(result)
        reftest = {"relation": spec["relation"]}
        for engine, filename in (("golden-fish", "actual.png"), ("firefox", "firefox.png")):
            directory = parent / f"reftest-{engine}"
            directory.mkdir()
            reftest[engine] = reftest_result(parent / "initial", parent / "reftest-reference",
                                             directory, size, spec["relation"], filename)
            for name in ("diff.png", "side-by-side.png"):
                if (directory / name).is_file():
                    result["artifacts"][f"{engine} reftest {name}"] = (
                        directory / name).relative_to(root).as_posix()
                    result["artifact_sha256"][f"{engine} reftest {name}"] = digest(
                        (directory / name).read_bytes())
            result["notes"].append(f"{engine} {spec['relation']} **{reftest[engine]['outcome']}**")
    case_paths = [source, *target.get("assets", [])]
    if "reftest" in target:
        case_paths.append(target["reftest"]["path"])
    per_case = {path: hashes[path] for path in case_paths}
    contract = {k: v for k, v in target["spec"].items()
                if k not in {"viewports", "layout_by_viewport", "categories", "unsupported", "semantic_geometry"}}
    contract["layout_assertion"] = target.get("layout_by_viewport", {}).get(viewport)
    interaction = [check for stage in stages[1:] if stage["id"] != "reftest-reference"
                   for check in stage["golden_checks"]]
    ff_interaction = [check for stage in stages[1:] if stage["id"] != "reftest-reference"
                      for check in stage["reference_checks"]]
    summary = {
        "capture": (initial["visual"]["outcome"] if initial["reference_capture"] == "PASS"
                    else initial["reference_capture"]),
        "structure": summarize_checks(initial["golden_checks"]),
        "reference_structure": summarize_checks(initial["reference_checks"]),
        "interaction": summarize_checks(interaction),
        "reference_interaction": summarize_checks(ff_interaction),
        "reftest": reftest["golden-fish"]["outcome"] if reftest else "NOT_RUN",
        "initial_differing_percent": initial["visual"].get("differing_percent"),
        "unsupported_count": len(unsupported),
        "structural_checks": check_counts(initial["golden_checks"]),
        "interaction_checks": check_counts(interaction),
    }
    return {
        "key": key, "contract_sha256": digest(canonical([contract, per_case, size, target["properties"]])),
        "configuration": {"viewport": size, "device_scale": 1, "zoom": 1, "initial_scroll": 0,
                          "color_scheme": "light", "locale": "en-US",
                          "fonts": "Rabbit bundled metrics / Firefox system fontconfig",
                          "animation": "Firefox reduced motion, finite animations finish before capture",
                          "initial_script_state": "disabled", "origin": origin},
        "stages": stages, "summary": summary, "reftest": reftest,
        "resource_files": per_case, "unsupported": sorted(unsupported),
        "findings": [],
        "performance": {key: timings([row[i] for row in samples]) for i, key in enumerate(
            ("golden_fish_us", "golden_fish_usage_bytes_or_counts", "firefox_navigation_ms"))},
        "harness": golden.get("build"),
    }


def isolation_checks(origin):
    opener = build_opener(ProxyHandler({}))
    tests = ["/etc/passwd", "/%2e%2e/manifest.json", "/wpt/", "/wpt/LICENSE.md",
             "/zen/paper.html?unexpected=1"]
    result = []
    for path in tests:
        try:
            with opener.open(origin + path, timeout=3) as response:
                status = response.status
        except HTTPError as error:
            status = error.code
        result.append({"path": path, "http_status": status,
                       "outcome": "PASS" if status == 404 else "FAIL"})
    return result


def run(options):
    if not os.environ.get(NETWORK_GUARD):
        os.environ["GF_RENDERING_TARGETS_REVISION"] = command(["git", "rev-parse", "HEAD"]).stdout.strip()
        status = command(["git", "status", "--porcelain", "--untracked-files=normal"])
        if status.returncode:
            raise RuntimeError(status.stderr.strip())
        os.environ["GF_RENDERING_TARGETS_DIRTY"] = str(bool(status.stdout.strip()))
    private_network()
    manifest, files = collection()
    selected = [target for target in manifest["targets"]
                if not options.target or target["id"] == options.target]
    if not selected or (options.viewport and options.viewport not in manifest["viewports"]):
        raise ValueError("Unknown target or viewport")
    combinations = [(target, viewport) for target in selected
                    for viewport in target["viewports"]
                    if not options.viewport or options.viewport == viewport]
    if not combinations:
        raise ValueError("The target has no such configured viewport")
    root = options.output.resolve()
    root.mkdir(parents=True)
    options.gf = shutil.which(str(options.gf))
    options.firefox = shutil.which(options.firefox)
    identity = reference_identity(options.firefox)
    options.references = {}
    if options.reference_baseline:
        baseline = options.reference_baseline.resolve()
        for case in read_json(baseline)["cases"]:
            for stage in case["stages"]:
                label = "Firefox PNG"
                if label in stage["artifacts"]:
                    options.references[(case["key"], stage["id"])] = (
                        baseline.parent / stage["artifacts"][label], stage["artifact_sha256"][label],
                    )
    cases = []
    with (root / "http.log").open("w") as log, serve(files, manifest["port"], log) as origin:
        isolation = isolation_checks(origin)
        for spec, viewport in combinations:
            target = spec | {"spec": spec, "port": manifest["port"],
                             "viewports_config": manifest["viewports"],
                             "properties": manifest["properties"]}
            print(f"{target['id']} / {viewport}", flush=True)
            if options.firefox:
                try:
                    with Firefox(options.firefox, root / f"{target['id']}-{viewport}-firefox.log") as browser:
                        identity["session_build_id"] = browser.session["capabilities"]["moz:buildID"]
                        cases.append(run_case(root, options, target, viewport, origin, browser,
                                              manifest["files"]))
                    continue
                except (OSError, RuntimeError) as error:
                    if (root / target["id"] / viewport).exists():
                        raise
                    print(f"Firefox startup unavailable: {error}", file=sys.stderr)
            cases.append(run_case(root, options, target, viewport, origin, None, manifest["files"]))
    result = {
        "schema_version": 1, "run_id": options.run_id or root.name,
        "time_utc": datetime.now(timezone.utc).isoformat(), "repository_revision": os.environ.get("GF_RENDERING_TARGETS_REVISION"),
        "repository_dirty": os.environ.get("GF_RENDERING_TARGETS_DIRTY") == "True", "collection_revision": manifest["revision"],
        "manifest_sha256": digest(MANIFEST.read_bytes()),
        "runner_sha256": digest(b"".join((HERE / module).read_bytes() for module in
                                      ("targets.py", "compare.py", "firefox_capture.py"))),
        "reference": identity, "environment": host_environment(),
        "requested_samples_per_initial_case": options.samples,
        "isolation_checks": isolation, "cases": cases,
    }
    path = root / "results.json"
    write_json(path, result)
    markdown(result, path, root / "report.md")
    print(path)
    captures_ok = all(stage["visual"]["outcome"] == stage["reference_capture"] == "PASS"
                      for case in cases for stage in case["stages"])
    return 0 if captures_ok and all(check["outcome"] == "PASS" for check in isolation) else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    capture = sub.add_parser("run", help="capture into a new directory in a private loopback namespace")
    capture.add_argument("--target")
    capture.add_argument("--viewport")
    capture.add_argument("--output", type=Path, required=True)
    capture.add_argument("--run-id")
    capture.add_argument("--gf", type=Path, default=DEFAULT_GF)
    capture.add_argument("--firefox", default="firefox")
    capture.add_argument("--reference-baseline", type=Path,
                         help="require archived Firefox screenshot hashes for existing checkpoints")
    capture.add_argument("--samples", type=int, choices=range(1, 11), default=3)
    report = sub.add_parser("report", help="generate a Markdown report from an existing result")
    report.add_argument("results", type=Path)
    report.add_argument("--baseline", type=Path)
    report.add_argument("--output", type=Path, required=True)
    compare = sub.add_parser("compare", help="compare two result JSON files")
    compare.add_argument("baseline", type=Path)
    compare.add_argument("current", type=Path)
    sub.add_parser("verify", help="verify the frozen fixture bytes and declared reftest links")
    options = parser.parse_args()
    if options.command == "run":
        return run(options)
    if options.command == "verify":
        manifest, files = collection()
        print(f"{manifest['revision']}: {len(files)} verified files, {len(manifest['targets'])} targets")
    elif options.command == "compare":
        print(json.dumps(history(read_json(options.baseline), read_json(options.current)), indent=2))
    else:
        markdown(read_json(options.results), options.results, options.output,
                 read_json(options.baseline) if options.baseline else None)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        raise SystemExit(str(error)) from error
