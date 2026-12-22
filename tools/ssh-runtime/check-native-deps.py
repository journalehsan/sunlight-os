#!/usr/bin/env python3
"""Reproduce each SSH dependency build without unrelated workspace features."""
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[2]
LOCK = ROOT / "tools/ssh-runtime/Cargo.lock"
TARGET = ROOT / "tools/targets/x86_64-sunlightos.json"
OUT = ROOT / "target/ssh-1a/dependencies"
CASES = {
    "mio": ("mio", "1.2.6", ["net", "os-poll", "os-ext"]),
    "socket2": ("socket2", "0.6.7", ["all"]),
    "getrandom02": ("getrandom", "0.2.17", []),
    "getrandom04": ("getrandom", "0.4.4", ["std", "sys_rng", "wasm_js"]),
    "cryptovec": ("russh-cryptovec", "0.66.2", ["ssh-encoding"]),
    "ring": ("ring", "0.17.14", ["alloc", "dev_urandom_fallback"]),
    "aws": ("aws-lc-rs", "1.20.0", ["alloc", "aws-lc-sys"]),
    "russh-ring": ("russh", "0.66.2", ["ring"]),
    "russh-aws": ("russh", "0.66.2", ["default"]),
    "tokio-net": ("tokio", "1.55.0", ["rt", "net", "io-util", "sync", "time"]),
}


def run(args, log, env=None):
    with log.open("w") as stream:
        try:
            return subprocess.run(args, cwd=ROOT, env=env, stdout=stream,
                                  stderr=subprocess.STDOUT, timeout=180).returncode
        except subprocess.TimeoutExpired:
            stream.write("\nTimeout after 180 seconds\n")
            return 124


def main():
    pins = {(p["name"], p["version"], p.get("checksum"))
            for p in tomllib.loads(LOCK.read_text())["package"]}
    for case, (package, version, features) in CASES.items():
        directory = OUT / case
        directory.mkdir(parents=True, exist_ok=True)
        manifest = directory / "Cargo.toml"
        manifest.write_text(f"""[workspace]
[package]
name = "probe-{case}"
version = "0.0.0"
edition = "2021"
[lib]
path = "probe.rs"
[dependencies]
dependency = {{ package = "{package}", version = "={version}", default-features = false, features = {features!r} }}
""")
        (directory / "probe.rs").write_text("pub use dependency as upstream;\n")
        lock = directory / "Cargo.lock"
        shutil.copyfile(LOCK, lock)
        args = ["--offline", "--manifest-path", str(manifest)]
        tree = ["cargo", "tree", *args, "-Zjson-target-spec", "--target",
                str(TARGET), "-f", "{p} {f}"]
        if run(tree, directory / "resolve.log"):
            print(f"{case}: resolution failed", flush=True)
            continue
        added = [(p["name"], p["version"]) for p in tomllib.loads(lock.read_text())["package"]
                 if p.get("source") and (p["name"], p["version"], p.get("checksum")) not in pins]
        if added:
            print(f"{case}: dependency lock drift {added}", flush=True)
            continue
        env = {**os.environ, "CARGO_TARGET_DIR": str(OUT / "build")}
        status = run(["bash", "tools/build_native_std.sh", "check", *args,
                      "--locked", "--keep-going"], directory / "native.log", env)
        print(f"{case}: {status}", flush=True)


if __name__ == "__main__":
    main()
