"""Verify SSH-1B release runs and extract one-vCPU CPU and activity deltas."""
import argparse
import hashlib
import json
from pathlib import Path
import re


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read_guest(path, cases):
    serial = (path / "serial.log").read_text()
    results = json.loads((path / "results.json").read_text())
    require(set(results) == set(cases) and all(row["pass_"] for row in results.values()), path)
    require("exit=33" in (path / "qemu.log").read_text() and
            not (path / "faults.log").read_bytes(), "guest exit or faults")
    require(f"[NATIVE-C-DONE] cases={len(cases)}" in serial, "missing completion")
    identities = json.loads((path / "build-identities.json").read_text())
    for name, identity in identities.items():
        with Path(identity["path"]).open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        require(identity["sha256"] == digest, name)
    for index, name in enumerate(cases):
        require(f"case={index} name={name} " in serial, name)
        require(re.search(rf"NATIVE-C-REAP-END\] case={index} exit=0 .* owned_frames=0 fds=0 stack=0", serial),
                f"unsettled process {name}")
        require(re.search(rf"NATIVE-C-RESULT\] case={index} exit=0 .* clean=1 .*rows=0:0 refs=0:0", serial),
                f"resource mismatch {name}")
    require(serial.count("[NATIVE-C-INET] before=0 after=0") == len(cases), "inet references")
    return serial, identities


def measure(serial):
    rows = {}
    for label, period, values, activity, transfers in re.findall(
            r"SSH1B-CPU\] label=(\w+) ns=(\d+) counters=(\[.*?\]) net=(\[.*?\]) transfers=(\d+)", serial):
        require(label not in rows, "duplicate measurement")
        seconds = int(period) / 1e9
        require(seconds >= (5 if label == "active" else 60), label)
        busy, probe, service, timer, wakes, ipc, traffic = json.loads(values)
        loops, timeouts, waits = json.loads(activity)
        require(timer and loops and service, "missing telemetry")
        rows[label] = dict(wall_ns=int(period), busy_ns=busy, probe_ns=probe, net_server_ns=service,
                           timer_irqs=timer, wakeups=wakes, ipc_wakeups=ipc, nic_bytes=traffic,
                           progress=loops, receive_timeouts=timeouts, wait_requests=waits,
                           transferred_bytes=int(transfers))
        for key, value in (("busy", busy), ("probe", probe), ("net_server", service)):
            rows[label][key + "_pct"] = round(value * 100 / int(period), 5)
    require(list(rows) == ["baseline", "runtime", "listener", "established", "active", "settled"],
            "incomplete phase sequence")
    require(rows["active"]["transferred_bytes"] > 0, "no active traffic")
    for label, row in rows.items():
        row["incremental_pct"] = round(row["busy_pct"] - rows["baseline"]["busy_pct"], 5)
        if label in ("listener", "established"):
            require(row["wait_requests"] > 0, "missing pending I/O")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("negative", type=Path)
    args = parser.parse_args()
    serial, identities = read_guest(args.run, ["extended", "measure-cpu"])
    negative, control = read_guest(args.negative, ["elf"])
    require("rand_service" not in control and "service unavailable error and wipe PASS" in negative,
            "missing negative control")
    require(identities["case:extended"]["sha256"] == identities["case:measure-cpu"]["sha256"]
            == control["case:elf"]["sha256"], "probe mismatch")
    for marker in ("sequential=100 ", "listener restarted; cancelled read preserved stream",
                   "inventory_initial=" + str([0] * 13),
                   "inventory_final=" + str([0] * 7 + [216, 216, 2, 2, 214, 214]),
                   "rand_service requests,bytes=[0, 0]->[513, 8480]", "[SSH1B-CPU] PASS"):
        require(marker in serial, marker)
    require(serial.count("duplex partial eof") == 3, "concurrent transfers")
    print(json.dumps(measure(serial), indent=2))


if __name__ == "__main__":
    main()
