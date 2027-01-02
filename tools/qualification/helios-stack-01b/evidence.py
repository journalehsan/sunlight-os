"""Strict installed-guest receipts. All input is local recorded output."""

import re
from collections import Counter
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools/helios-dynamic-elf/gnu"))
from observations import lifecycle

VM = "027e2ea7-2a55-44ae-a3a2-34141f9a19cc"
INSTALL = "8e5d2848-c29e-48b4-85e2-861406ec1b15"
HOME = "966353ea-2dde-4302-8dd8-046ffbbc8b2c"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def identity(status):
    cfg = status["config"]
    inst = status["installation"]
    require(
        status["state"] == "stopped"
        and cfg["uuid"] == VM
        and cfg["ssh_port"] == 22953
        and cfg["profile"] == "alpha"
        and cfg["network"] == "user"
        and inst["installation_uuid"] == INSTALL
        and inst["build"]["home"] == HOME,
        "wrong or running VM",
    )
    return cfg["memory"]


def payload(version, revision, level):
    expected = version["expected"]
    require(
        expected
        and expected["dirty"] is False
        and expected["revision"] == revision
        and expected["home"] == HOME
        and expected["profile"] == "alpha-ssh"
        and all(
            re.fullmatch("[0-9a-f]{64}", expected["sha256"][name])
            for name in ("boot/sunlight-kernel.elf", "boot/sunlight-resources.bin")
        ),
        "stale or dirty staging",
    )
    if level != "expected":
        require(version["installed"] == expected, "deployment mismatch")
    if level == "running":
        require(version["running"] == expected, "running payload mismatch")


def receipt(text, expected, timed=0):
    # The echoed command and terminal redraws are never full receipt lines.
    lines = text.replace("\r", "").splitlines()
    actual = Counter(lines)
    for line, count in expected.items():
        require(actual[line] == count, f"{line!r}: wanted {count}, got {actual[line]}")
    codes = [s for s in lines if s.isdecimal()]
    require(
        len(codes) == sum(n for s, n in expected.items() if s.isdecimal()),
        "unexpected exit code",
    )
    times = [s for s in lines if s.startswith("workers=")]
    require(
        len(times) == timed
        and all(
            re.fullmatch(r"workers=8 error=0 create_ns=\d+ work_ns=\d+ join_ns=\d+", s)
            for s in times
        ),
        "incomplete timed batches",
    )


def workers(rows, plan):
    require(len(rows) == len(plan), "missing or extra launch")
    seen = set()
    for row, (name, n) in zip(rows, plan):
        require(
            row["name"] == name
            and row["leader"]
            and row["leader"] not in seen
            and row["exit"] == 0
            and row["frames"]
            and row["workers"] == row["returned"] == n,
            f"unsettled launch {row}",
        )
        seen.add(row["leader"])
        if name in ("threads", "syncgnu"):
            require(row["clears"] == n, "missing GNU completion")
        else:
            require(row["stacks"] == row["tls"] == n, "native mappings outstanding")


def storage(log):
    steps = [
        r"service settlement complete",
        r"storage_reply at_ms=\d+ errno=0\b",
        r"pre-S5 descriptions=0 refs=0\b",
        r"settlement confirmed before ACPI S5",
        r"acpi_s5 at_ms=\d+",
    ]
    parents = re.findall(
        r"pre-S5 parent=(\d+) status=Vacant .*active_lease=false pending_blocks=0 transport_pending=false mapping_users=Some\(0\) flush_pending=false retained_data=0 unresolved=false",
        log,
    )
    require({"1", "2"} <= set(parents), "unsettled backing storage")
    pos = 0
    for step in steps:
        match = re.compile(step).search(log, pos)
        require(match, "missing shutdown evidence " + step)
        pos = match.end()


def serial(path, plan, tight=False):
    log = path.read_text(errors="replace")
    storage(log)
    require(
        not re.search(
            r"kernel panicked|KERNEL PANIC|\[DEV-THREAD-MAP\].*ok=false", log
        ),
        "fault or mapping failure",
    )
    failures = re.findall(r"\[EXEC\] authenticated acquisition error=(\w+)", log)
    require(
        failures == (["Capacity"] * 2 if tight else []), "unexpected acquisition result"
    )
    staging = Counter()
    for action, size in re.findall(
        r"\[VFS-EXEC\] (allocated|unmapped) size=(\d+)", log
    ):
        staging[size] += 1 if action == "allocated" else -1
        require(staging[size] >= 0, "unpaired release")
    if plan or tight:
        require(staging and not any(staging.values()), "unsettled executable staging")
    if tight:
        require(
            "91643512" in staging and log.count("allocated size=91643512 ") == 2,
            "missing oversized attempts",
        )
    inventory = re.findall(r"\[PTY-INV\] (.*)", log)
    require(
        inventory
        and inventory[-1].strip() == "capacity=16 used=0 free=16 pending=0 closing=0",
        "PTY leak",
    )
    require(
        not re.search(r"\[DEV-REAP\].* open=[1-9]", log), "open descriptions at reap"
    )
    rows = lifecycle(path)["launches"]
    clean = set(map(int, re.findall(r"^\[DEV-REAP\] pid=(\d+) .* open=0\b", log, re.M)))
    require(
        all(row["leader"] in clean for row in rows),
        "missing descriptor receipt",
    )
    workers(rows, plan)
    for pid in re.findall(
        r"process_reaped pid=(\d+) name='(?:native|threads|syncgnu|overlap|syncnat)'",
        log,
    ):
        require(int(pid) in clean, "missing worker descriptor receipt")
    samples = snapshots(log)
    require(len(samples) >= 3, "missing diagnostic series")
    return dict(
        correlation=correlate(log, samples),
        launches=len(rows),
        workers=sum(n for _, n in plan),
        sync_attempts=log.count("[timed] scheduled NTP attempt"),
        sync_successes=log.count("[timed] NTP sync OK"),
        gaps=log.count("[DEV-GAP]"),
    )


FAMILIES = (
    "STAGING",
    "MEM",
    "RESOURCES",
    "BALANCE",
    "REGIONS",
    "CAPACITY",
    "POOL",
    "BROKER",
    "READY",
    "SIZES",
)


def snapshots(log):
    samples = {}
    for family, fields in re.findall(r"^\[DEV-([A-Z]+)\] (ticks=.+)$", log, re.M):
        if family not in FAMILIES:
            continue
        row = dict(re.findall(r"(\w+)=(\w+)", fields))
        tick = int(row.pop("ticks"))
        if family == "BALANCE":
            require(row.pop("invalid") == "false", "counter overflow or dropped event")
            require(
                int(row["alloc"]) - int(row["free"]) == int(row["blocks"])
                and int(row["seq"])
                == sum(int(row[k]) for k in ("alloc", "free", "fail")),
                "inconsistent accounting",
            )
        samples.setdefault(tick, {})[family] = {k: int(v) for k, v in row.items()}
    complete = {t: r for t, r in samples.items() if all(k in r for k in FAMILIES)}
    for sample in complete.values():
        for group, keys in {
            "MEM": "used private shared pt tasks heap reusable unknown",
            "RESOURCES": "fds pending replies deferred sessions receipts grants",
            "STAGING": "buffer window",
            "BALANCE": "requested occupied blocks",
            "REGIONS": "mappings bytes",
            "CAPACITY": "tasks call recv ipc deferred owned mapped caps args",
            "POOL": "ordinary service",
            "BROKER": "endpoints caps shared vfs account rows requests history",
            "READY": "bytes",
            "SIZES": "b16 b32 b64 b128 b256 b512 larger",
        }.items():
            require(set(keys.split()) <= sample[group].keys(), "truncated " + group)
    return complete


def settlement(before, after):
    require(after["BALANCE"]["seq"] > before["BALANCE"]["seq"], "stale checkpoint")
    changes = {}
    for group in FAMILIES:
        for key in before[group]:
            if group == "BALANCE" and key in ("seq", "alloc", "free"):
                continue
            delta = after[group][key] - before[group][key]
            if delta:
                changes[group + "." + key] = delta
    return dict(status="PARTIAL" if changes else "PASS", changes=changes)


def correlate(log, samples):
    """Bracket NTP attempts and equal-length controls. Keep every observed delta."""
    markers = []
    tick = None
    for line in log.splitlines():
        if line.startswith("[DEV-MEM] ticks="):
            tick = int(line.split("ticks=")[1].split()[0])
        if "[timed] scheduled NTP attempt" in line and tick is not None:
            markers.append(tick)
    ticks = sorted(samples)
    windows = []
    for mark in markers:
        left = [t for t in ticks if t <= mark]
        right = [t for t in ticks if t >= mark + 3000]
        if not left or not right:
            windows.append(dict(tick=mark, status="BLOCKED"))
            continue
        a, b = left[-1], right[0]
        row = dict(tick=mark, start=a, end=b, event=settlement(samples[a], samples[b]))
        controls = [t for t in left if t <= a - (b - a) - 100]
        if controls:
            c = controls[-1]
            d = min((t for t in left if t < a), key=lambda t: abs((t - c) - (b - a)))
            if c < d and not any(c <= m <= d for m in markers):
                row.update(
                    control_start=c,
                    control_end=d,
                    control=settlement(samples[c], samples[d]),
                )
        windows.append(row)
    return windows
