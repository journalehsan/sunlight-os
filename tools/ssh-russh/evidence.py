#!/usr/bin/env python3
"""Extract SSH qualification markers and runner accounting from native serial."""

import argparse
import re
from collections import defaultdict
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial", type=Path)
    args = parser.parse_args()
    serial = args.serial.read_text(errors="replace")
    streams = defaultdict(bytearray)
    for case, fd, chunk in re.findall(
        r"^\[NATIVE-C-STREAM\] case=(\d+) fd=([12]) hex=([a-f0-9]+)$",
        serial,
        re.M,
    ):
        streams[case, fd].extend(bytes.fromhex(chunk))
    for (case, fd), data in streams.items():
        for line in data.decode(errors="replace").splitlines():
            if re.match(r"^\[SSH1(?:F|G|E)\]", line) or (
                fd == "2" and re.search(r"panicked at src/|locked mapping quota did not settle", line)
            ):
                print(f"case={case} fd={fd} {line}")
    for line in serial.splitlines():
        if re.match(r"^\[(?:NATIVE-C-(?:RESULT|DONE|REAP-END)|SSH1[DG])\]", line) or re.match(
            r"^\[SSH1B\] (?:getrandom workers=|rand_service requests,bytes=|service unavailable)", line
        ):
            print(line)


if __name__ == "__main__":
    main()
