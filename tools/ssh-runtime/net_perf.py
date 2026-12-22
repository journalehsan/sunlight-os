"""Replay disposable native release images, retaining host and guest measurements."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

ROW = re.compile(r"label=(\w+) ns=(\d+) counters=(\[.*?\]) net=(\[.*?\]) transfers=(\d+)")
FIELDS = ("busy", "probe", "net_server", "timer_irqs", "wakes", "ipc_wakes", "nic_bytes",
          "progress", "receive_timeouts", "wait_requests")


def parse(serial):
    rows = {}
    for label, ns, cpu, net, transferred in ROW.findall(serial):
        assert label not in rows and (label == "active" or int(ns) >= 60_000_000_000)
        raw = dict(zip(FIELDS, json.loads(cpu) + json.loads(net), strict=True))
        row = dict(ns=int(ns), raw=raw, bytes=int(transferred))
        for field, count in raw.items():
            if field in FIELDS[:3]:
                row[field + "_pct"] = round(count * 100 / int(ns), 5)
            else:
                row[field + "_s"] = round(count * 1e9 / int(ns), 4)
        rows[label] = row
        row["delta_pp"] = round(row["busy_pct"] - rows["baseline"]["busy_pct"], 5)
    return rows


def replay(root, variant, index, accel, cpus, memory):
    source = root / variant
    out = root / f"{variant}-{accel}-{cpus}-{memory}-{index}"
    out.mkdir()
    iso = source / "guest.iso"
    with iso.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    assert digest == (source / "iso-sha256.log").read_text().strip()
    serial = out / "serial.log"
    command = ["qemu-system-x86_64", "-accel", accel, "-cpu", "host" if accel == "kvm" else "max",
               "-m", f"{memory}M", "-smp", str(cpus), "-cdrom", str(iso), "-boot", "d",
               "-display", "none", "-monitor", "none", "-serial", "file:" + str(serial),
               "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-no-reboot",
               "-device", "virtio-rng-pci,disable-modern=on", "-netdev", "user,id=net0",
               "-device", "virtio-net-pci,netdev=net0,disable-modern=on",
               "-object", f"filter-dump,id=dump,netdev=net0,file={out / 'network.pcap'}"]
    samples = {}
    ticks = os.sysconf("SC_CLK_TCK")
    with (out / "qemu.log").open("w") as log, subprocess.Popen(
            command, stdout=log, stderr=subprocess.STDOUT) as guest:
        start = time.monotonic()
        while guest.poll() is None:
            if time.monotonic() - start > 800:
                guest.kill()
                raise TimeoutError(out)
            try:
                stat = Path(f"/proc/{guest.pid}/stat").read_text().rsplit(")", 1)[1].split()
                now = time.monotonic()
                cpu = (int(stat[11]) + int(stat[12])) / ticks
                content = serial.read_text(errors="replace")
                markers = re.findall(r"\[SSH1B-CPU\] (phase|label)=(\w+)", content)
                if markers and markers[-1][0] == "phase":
                    phase = markers[-1][1]
                    entry = samples.setdefault(phase, {"start": now})
                    if now - entry["start"] >= (0 if phase == "active" else 3):
                        entry.setdefault("first", [now, cpu])
                        entry["last"] = [now, cpu]
            except (FileNotFoundError, ProcessLookupError):
                pass
            try:
                guest.wait(timeout=0.2)
            except subprocess.TimeoutExpired:
                pass
    content = serial.read_text(errors="replace")
    rows = parse(content)
    for phase, entry in samples.items():
        if phase in rows and "first" in entry:
            wall, cpu = [end - begin for end, begin in zip(entry["last"], entry["first"])]
            if wall > 0:
                rows[phase].update(host_seconds=wall, host_pct=round(100 * cpu / wall, 4))
    passed = (guest.returncode == 33 and "[SSH1B-CPU] PASS" in content
              and "exit=0" in content and "clean=1" in content
              and "[NATIVE-C-DONE] cases=1" in content and len(rows) == 6)
    (out / "report.json").write_text(json.dumps(dict(command=command, sha256=digest,
        exit=guest.returncode, passed=passed, rows=rows, host=samples), indent=2) + "\n")
    print(out, guest.returncode, passed, flush=True)
    if not passed:
        raise RuntimeError(out)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--accel", choices=("kvm", "tcg"), default="tcg")
    parser.add_argument("--cpus", type=int, choices=(1, 2, 4), default=2)
    parser.add_argument("--memory", type=int, choices=(512, 2048), default=2048)
    options = parser.parse_args()
    for number in range(1, 4):
        for image in (("before", "after") if number % 2 else ("after", "before")):
            replay(options.root, image, number, options.accel, options.cpus, options.memory)
