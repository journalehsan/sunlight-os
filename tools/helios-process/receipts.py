#!/usr/bin/env python3
"""Check guest serial receipts against the Linux reference, one or more passes."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import statistics


def check(serial, reference):
    output = serial.read_text(errors="replace")
    names = ["child", "launcher", "batch", "failure", "thread"]
    done = re.findall(r"^\[NATIVE-C-DONE\] cases=(\d+)$", output, re.M)
    if len(done) != 1 or not int(done[0]) or int(done[0]) % len(names):
        raise ValueError(f"{serial}: incomplete fixture group")
    passes = int(done[0]) // len(names)
    if re.search(r"KERNEL[ _]PANIC|KCRASH|\[EXCEPTION\]|\[FAULT\]|Unhandled syscall", output, re.I):
        raise ValueError(f"{serial}: guest fault")
    for number, name in enumerate(names * passes):
        ref = reference[name]
        for fd, stream in enumerate(("stdout", "stderr"), 1):
            chunks = re.findall(rf"^\[NATIVE-C-STREAM\] case={number} fd={fd} hex=([0-9a-f]+)$",
                                output, re.M)
            if bytes.fromhex("".join(chunks)) != ref[stream].encode():
                raise ValueError(f"{serial}: {name} {stream} mismatch")
        result = (rf"^\[NATIVE-C-RESULT\] case={number} exit=0 stdout={len(ref['stdout'])} "
                  rf"stderr=0 clean=1 file_before=(\d+) file_after=\1 private_before=(\d+) "
                  rf"private_after=\2 pt_before=(\d+) pt_after=\3 rows=0:0 refs=0:0 names=(\d+):\4$")
        if len(re.findall(result, output, re.M)) != 1 or not re.search(
                rf"^\[NATIVE-C-REAP-END\] case={number} exit=0 user_frames=[1-9]\d* "
                r"page_tables=[1-9]\d* owned_frames=0 fds=0 stack=0$", output, re.M):
            raise ValueError(f"{serial}: {name} exit or resource mismatch")
    heaps = re.findall(r"^\[PROCESS-CHECK\] case=\d+ slots=\d+ live=4 pending=0 cleanup=0 "
                       r"ipc=0 futex=0 heap=(\d+)$", output, re.M)
    if len(heaps) != 10 * passes or output.count("exec: success") != 50 * passes:
        raise ValueError(f"{serial}: checkpoints or replacement count mismatch")
    timing = {}
    for key in ("prepare_ns", "replace_ns"):
        samples = sorted(map(int, re.findall(rf"\[PROCESS-TIME\] {key}=(\d+)", output)))
        if samples:
            timing[key] = dict(n=len(samples), median=statistics.median(samples),
                               p95=samples[math.ceil(.95 * len(samples)) - 1], maximum=samples[-1])
    return dict(serial_sha256=hashlib.sha256(serial.read_bytes()).hexdigest(),
                passes=passes, children=201 * passes, successful_waits=200 * passes,
                consumed_efault=passes, replacements=50 * passes, two_child_batches=25 * passes,
                thread_joins=passes, reaped_including_actors=output.count("process_reaped pid="),
                refusal_log_lines=output.count("[PROCESS]"), heap=list(map(int, heaps)),
                guest_timing=timing)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("reference", type=Path)
    parser.add_argument("serial", type=Path, nargs="+")
    args = parser.parse_args()
    records = json.loads(args.reference.read_text())
    print(json.dumps({str(p): check(p, records) for p in args.serial}, indent=2))
