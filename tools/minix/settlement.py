"""Join opt-in SYNC retirement receipts to their exact child and terminal reply.

Read one installed boot's serial log. Missing, duplicate or uncorrelated events
never earn a cancellation. A dispatched SYNC can complete after the caller
dies, even before its parent observes exit. Do not infer a media rollback.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re


RETIRE = re.compile(
    r"\[MINIX-SYNC\] retire pid=(\d+) incarnation=(\d+) id=(\d+) dispatched=(true|false) replied=(true|false)"
)
REPLY = re.compile(
    r"\[MINIX-SYNC\] settled pid=(\d+) incarnation=(\d+) id=(\d+) errno=(\d+)"
)
EXIT = re.compile(
    r"\[NATIVE-GROUP\] terminal pid=(\d+) incarnation=(\d+) vm=\d+ code=137 reason=signal\(SIGKILL\)"
)
VERIFIED = re.compile(r"\[MINIX\] interrupted child=(\d+) status=137 data_verified")


def summarize(lines):
    pending = {}
    exits = {}
    checks = {}
    settled = {}
    for number, line in enumerate(lines, 1):
        if event := RETIRE.fullmatch(line):
            pid, incarnation, request, sent, replied = event.groups()
            key = (pid, incarnation)
            if key in pending or key in checks:
                raise ValueError(f"duplicate retirement at line {number}")
            pending[key] = (request, sent, replied, number)
        elif event := REPLY.fullmatch(line):
            pid, incarnation, request, errno = event.groups()
            key = (pid, incarnation)
            if key in settled or pending.get(key, ())[:3] != (request, "true", "false"):
                raise ValueError(f"unmatched or repeated detached reply at line {number}")
            settled[key] = (int(errno), number)
        elif event := EXIT.fullmatch(line):
            pid, incarnation = event.groups()
            if pid in exits or (pid, incarnation) in checks:
                raise ValueError(f"ambiguous child identity at line {number}")
            exits[pid] = incarnation, number
        elif event := VERIFIED.fullmatch(line):
            pid = event[1]
            if pid not in exits:
                raise ValueError(f"missing terminal receipt at line {number}")
            incarnation, terminal = exits.pop(pid)
            checks[pid, incarnation] = terminal, number
        elif line.startswith("[MINIX-SYNC]"):
            raise ValueError(f"incomplete SYNC receipt at line {number}")

    ids = set()
    rows = []
    for key, (terminal, verified) in checks.items():
        request, sent, replied, retirement = pending.pop(key, (None,) * 4)
        errno, reply = settled.get(key, (None, None))
        if request is None:
            phase = "no_sync_at_exit"
        elif request in ids or retirement >= terminal:
            raise ValueError(f"invalid retirement identity or order at line {terminal}")
        elif replied == "true":
            phase = "already_terminal"
        elif sent == "false":
            phase = "cancelled_before_dispatch"
        elif errno is None:
            phase = "unsettled"
        elif errno == 0:
            phase = "detached_then_completed"
        else:
            phase = "detached_error"
        if request is not None:
            ids.add(request)
        rows.append([*map(int, key), int(request) if request else None, phase, errno,
                     retirement, terminal, reply, verified])
    counts = Counter(row[3] for row in rows)
    return {
        "verified_child_exits": len(rows),
        "phases": dict(counts),
        "unverified_retirements": len(pending),
        "unverified_signal_exits": len(exits),
        "columns": ["pid", "incarnation", "request", "phase", "detached_errno",
                    "retire_line", "terminal_line", "reply_line", "verification_line"],
        "rows": rows,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial", type=Path)
    parser.add_argument("version", type=Path, help="installed dev.sh version JSON")
    args = parser.parse_args()
    version = json.loads(args.version.read_text())
    payload = version["installed"]
    if not payload or version["running"] != payload or version["expected"] != payload:
        raise ValueError("unverified installed build")
    data = args.serial.read_bytes()
    lines = data.decode(errors="replace").splitlines()
    markers = [line for line in lines if line.startswith(("[DEV-BUILD]", "[DEV-RESOURCES]"))]
    if len(markers) != 2 or not all(
        any(digest in marker.split() for marker in markers) for digest in payload["sha256"].values()
    ):
        raise ValueError("mixed or mismatched serial boot")
    result = summarize(lines)
    result.update(generation=version["generation"], build=payload["id"],
                  serial_sha256=hashlib.sha256(data).hexdigest())
    print(json.dumps(result))


if __name__ == "__main__":
    main()
