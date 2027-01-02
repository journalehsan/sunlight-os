#!/usr/bin/env python3
"""Check the desktop_records! declaration, resources and image, without booting."""
import argparse
import json
import re
import subprocess
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = "sunlight-libc/src/desktop_records.rs"
SHELL = "services/sunlight-vortex-shell/src/"
CATEGORIES = set("Compatibility Development Games Multimedia Network Productivity System Utilities".split())


def read(path):
    return (ROOT / path).read_text()


def parse(source):
    rows = []
    for block in re.findall(r"AppRecord\s*\{(.*?)\},", source, re.S):
        def field(pattern):
            match = re.search(pattern, block, re.S)
            if not match:
                raise ValueError(f"unrecognized declaration near {block[:60]} ({pattern})")
            return match[1]

        row = dict(re.findall(r'(canonical|name|category|path|trace):\s*"([^"]+)"', block))
        row.update(slot=field(r"app_id:\s*AppId::(\w+)"),
                   manifest=next(iter(re.findall(r'manifest:\s*Some\("([^"]+)"', block)), None),
                   command=field(r'command:\s*b"([^"]+)"'),
                   icon=field(r'icon:\s*asset!\("([^"]+)"\)'),
                   visible=field(r"visible:\s*(true|false)") == "true")
        for key in ("aliases", "keywords"):
            row[key] = re.findall(r'"([^"]+)"', field(key + r":\s*&\[(.*?)\]"))
        rows.append(row)
    if not rows or len(rows) != source.count("AppRecord {"):
        raise ValueError("unparsed or empty registry")
    return rows


def valid_icon(path):
    try:
        if path.suffix == ".svg":
            return ET.parse(path).getroot().tag.split("}")[-1] == "svg"
        data = path.read_bytes()
        width = int.from_bytes(data[12:14], "little")
        height = int.from_bytes(data[14:16], "little")
        return (path.suffix == ".tga" and len(data) >= 18 and data[2] == 2
                and data[16] in (24, 32) and min(width, height) > 0
                and len(data) >= 18 + data[0] + width * height * (data[16] // 8))
    except (OSError, ET.ParseError):
        return False


def bundles():
    result = []
    files = subprocess.check_output(["git", "ls-files", "*/Manifest.toml"], cwd=ROOT, text=True)
    for name in files.splitlines():
        data = tomllib.loads(read(name))
        app = data.get("application", {})
        icon = app.get("icon")
        path = Path(name).parent
        fixture = len(path.parts) > 1 or path.name.startswith(("Startup", "ChronosFile", "ChronosMz"))
        result.append(dict(source=name, id=app.get("id"), name=app.get("name"),
                           kind=app.get("kind"), runtime=data.get("runtime", {}).get("type"),
                           target=data.get("entry", {}).get("executable"), version=app.get("version"),
                           desktop=app.get("desktop_shortcut", False), session=data.get("session"),
                           fixture=fixture, icon=icon,
                           valid_icon=valid_icon(ROOT / path / icon) if icon else None))
    return result


def check(rows, manifests):
    errors, warnings, exceptions = [], [], []
    ramfs = read("sunlight-fs/src/ramfs.rs")
    slots = dict(re.findall(r"^    (\w+) = (\d+),", read("sunlight-shell-appstate/src/lib.rs")
                            .split("pub enum AppId {")[1].split("}")[0], re.M))
    registry = read("sunlight-libc/src/sun_exec.rs")
    seen, keys, paths = set(), {}, set()
    commands = {}
    for block in re.findall(r"ApplicationRegistryEntry \{(.*?)\n    \},", registry.split("static APPLICATION_REGISTRY:")[1], re.S):
        match = re.search(r"canonical_id: desktop_apps::(\w+).canonical", block)
        if match:
            commands[match[1]] = re.findall(r'\("[^"]+", "([^"]+)"\)', block)
    allowed_paths = {r["path"] for r in rows}
    for path in re.findall(r'executable: b"(/bin/[^"]+)"', registry):
        if path not in allowed_paths and path not in ("/bin/eyes", "/bin/light-lens", "/bin/emoji-picker", "/bin/sun-open"):
            warnings.append(f"{path}: review SunExec-only visibility")

    for i, row in enumerate(rows):
        key, slot, path = row["canonical"], row["slot"], row["path"]
        if slots.get(slot) != str(i):
            errors.append(f"{key}: slot order disagrees with AppId")
        if key in seen or path in paths:
            errors.append(f"{key}: duplicate canonical ID or launch destination")
        seen.add(key)
        paths.add(path)
        for token in [key, row["manifest"], *row["aliases"]]:
            if token and keys.setdefault(token.casefold(), key) != key:
                errors.append(f"{key}: conflicting alias {token}")
        if row["category"] not in CATEGORIES:
            errors.append(f"{key}: invalid category")
        resource = (ROOT / row["icon"]).resolve()
        if not resource.is_relative_to(ROOT) or not valid_icon(resource):
            errors.append(f"{key}: missing or invalid icon")
        if row["visible"] and ("applications-system.svg" in row["icon"]
                               or slot in ("Mines", "DosNavigator")):
            errors.append(f"{key}: generic artwork or hidden component exposed")
        if not path.startswith(("/Applications/", "/bin/")) or ".." in path:
            errors.append(f"{key}: invalid path")
        if path not in ramfs:
            if row["visible"]:
                errors.append(f"{key}: missing image staging for {path}")
            else:
                exceptions.append(f"{key}: hidden legacy compatibility target")
        if row["visible"] and row["manifest"]:
            matches = [b for b in manifests if b["id"] == row["manifest"] and not b["fixture"]]
            if len(matches) != 1:
                errors.append(f"{key}: expected one bundle manifest")
            else:
                b = matches[0]
                if not b["valid_icon"]:
                    errors.append(f"{key}: missing or invalid bundle icon")
                if path.endswith(".sunapp") and Path(path).name != Path(b["source"]).parent.name:
                    errors.append(f"{key}: bundle path mismatch")
        if not row["command"].startswith("/") and (
                slot not in commands or row["command"] not in [key, *commands[slot]]):
            errors.append(f"{key}: unregistered launch command")
        if row["visible"] and (path.endswith(("d.service", "_server")) or
                               path in ("/bin/init", "/bin/sun-exec", "/bin/sun-open")):
            errors.append(f"{key}: internal component exposed")
        if row["command"].startswith("/") and row["command"] != path:
            errors.append(f"{key}: command mismatch")
    if len(slots) != len(rows):
        errors.append("unregistered AppId slot")
    for surface, marker in [("start_menu", "catalog::visible()"), ("search_palette", "catalog::APPS"),
                            ("main", "catalog::APPS.map")]:
        if marker not in read(SHELL + surface + ".rs"):
            errors.append(f"{surface}: missing shared projection")
    for b in manifests:
        if b["fixture"]:
            continue
        if b["id"] not in keys:
            warnings.append(f'{b["id"]}: discovery depends on image profile and installed payload')
    return dict(errors=errors, warnings=warnings, exceptions=exceptions)


def workspace(rows):
    apps = {Path(r["path"]).name for r in rows}
    result = []
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--offline", "--format-version", "1", "--no-deps"], cwd=ROOT))
    for data in sorted(metadata["packages"], key=lambda d: d["name"]):
        member = str(Path(data["manifest_path"]).parent.relative_to(ROOT))
        name = data["name"]
        bins = [t["name"] for t in data["targets"] if "bin" in t["kind"]]
        def role(binary):
            if binary in apps:
                return "application"
            if "fixture" in binary or "probe" in binary or "test" in binary or "gallery" in binary:
                return "diagnostic"
            if binary in ("light-lens", "eyes", "sunlight-runner", "emoji-picker", "sunlight-pulse"):
                return "unlisted GUI or helper"
            if binary in ("sunlight-chronos", "sunlight-windows", "chronos"):
                return "compatibility runtime"
            if binary in ("sun-exec", "sun-open", "sunlight-uac", "sunlight-vortex-shell"):
                return "desktop helper or shell"
            if binary.endswith(("d", "_server", "_service")) and member.startswith("services/"):
                return "service or daemon"
            if member.startswith("services/") and not binary.endswith("ctl"):
                return "service or helper (review)"
            return "CLI or other executable (review)"
        result.append(dict(crate=name, member=member, library=any("lib" in t["kind"] for t in data["targets"]),
                           targets={b: role(b) for b in bins}))
    return result


def inventory(rows, manifests, report):
    main = read(SHELL + "main.rs")
    pins = re.findall(r"AppId::(\w+)", main.split("const DOCK_PINNED:")[1].split("];")[0])
    registry = read("sunlight-libc/src/sun_exec.rs")
    for i, row in enumerate(rows):
        slot = row["slot"]
        terms = re.search(rf"canonical_id: desktop_apps::{slot}\.canonical,(.*?)executable:", registry, re.S)
        row["registered_aliases"] = re.findall(r'\("([^"]+)", "([^"]+)"\)', terms[1]) if terms else []
        row.update(legacy=i, registration=SOURCE, pinned=slot in pins,
                   launch="Terminal --profile=chronos" if slot == "Chronos" else
                   "SunApp" if row["path"].endswith(".sunapp") else "native",
                   consumers=["Dock", "System Monitor"] +
                   (["Start", "Search", "Recent"] if row["visible"] else []) +
                   (["Wise Owl via SunExec"] if f"desktop_apps::{slot}.canonical" in registry else []) +
                   (["MIME"] if f"desktop_apps::{slot}.path" in read("sunlight-libc/src/sun_open.rs") else []) +
                   (["Desktop"] if any(b["id"] == row["manifest"] and b["desktop"] for b in manifests) else []),
                   overlap=[b["source"] for b in manifests if b["id"] == row["manifest"]],
                   staged=row["path"] in read("sunlight-fs/src/ramfs.rs"))
    return dict(default_pins=pins, applications=rows, bundles=manifests, workspace=workspace(rows),
                actions=re.findall(r'SearchAction::Preferences\("([^"]+)"', read(SHELL+"search_palette.rs")),
                sunexec_only=re.findall(r'canonical_id: "([^"]+)"', registry.split("static SETTINGS_PAGE_REGISTRY")[0]),
                audit=report)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", type=Path)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    rows, manifests = parse(read(SOURCE)), bundles()
    report = check(rows, manifests)
    if args.self_test:
        for changes, expected in [({"icon": "missing.svg"}, "missing or invalid icon"),
                                  ({"canonical": rows[1]["canonical"]}, "duplicate canonical"),
                                  ({"aliases": [rows[1]["canonical"]]}, "conflicting alias"),
                                  ({"command": "no-such-command"}, "unregistered launch"),
                                  ({"path": "/bin/init"}, "internal component"),
                                  ({"category": "wrong"}, "invalid category")]:
            bad = [dict(rows[0], **changes), *rows[1:]]
            assert any(expected in e for e in check(bad, manifests)["errors"]), changes
        print("6 negative fixtures passed")
    print(f'{len(rows)} slots, {sum(a["visible"] for a in rows)} visible, {len(manifests)} manifests')
    for level, messages in report.items():
        for message in messages:
            print(f"{level}: {message}")
    if args.json:
        args.json.write_text(json.dumps(inventory(rows, manifests, report), indent=2, ensure_ascii=False)+"\n")
    raise SystemExit(bool(report["errors"]))


if __name__ == "__main__":
    main()
