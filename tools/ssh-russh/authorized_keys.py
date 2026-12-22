#!/usr/bin/env python3
"""Build a complete SSH-2B authorization slot from public keys only."""

import argparse
import base64
import hashlib
from pathlib import Path
import re
import struct

MAGIC = b"SSH2B001"
ED25519 = b"\x00\x00\x00\x0bssh-ed25519\x00\x00\x00\x20"


def key(path):
    fields = path.read_bytes().strip().split(maxsplit=2)
    if len(fields) < 2 or fields[0] != b"ssh-ed25519":
        raise ValueError(f"{path}: expected one OpenSSH Ed25519 public key")
    blob = base64.b64decode(fields[1], validate=True)
    if not blob.startswith(ED25519) or len(blob) != len(ED25519) + 32:
        raise ValueError(f"{path}: invalid Ed25519 public key")
    return blob[len(ED25519):], fingerprint(blob)


def fingerprint(blob):
    digest = base64.b64encode(hashlib.sha256(blob).digest()).decode().rstrip("=")
    return "SHA256:" + digest


def encode(entries):
    rows = set()
    identities = {}
    for login, uid, gid, path in entries:
        if (not re.fullmatch(r"[A-Za-z0-9_-]{1,19}", login) or login == "root"
                or not 0 < uid < 2**32 or not 0 < gid < 2**32):
            raise ValueError("invalid or administrative account identity")
        if identities.setdefault(login, (uid, gid)) != (uid, gid):
            raise ValueError("conflicting account IDs")
        data, pin = key(path)
        row = struct.pack("<II20s32s", uid, gid, login.encode(), data)
        if row in rows or data == bytes(32):
            raise ValueError("duplicate or invalid key")
        rows.add(row)
        print(f"{login} uid={uid} gid={gid} {pin}", flush=True)
    if len(rows) > 8:
        raise ValueError("at most eight keys across all accounts")
    return (MAGIC + b"".join(sorted(rows))).ljust(512, b"\0")


def display(data):
    if len(data) != 512 or data[:8] != MAGIC or any(data[488:]):
        raise ValueError("invalid authorization slot")
    for offset in range(8, 488, 60):
        row = data[offset:offset + 60]
        if not any(row):
            continue
        uid, gid, padded_login, public = struct.unpack("<II20s32s", row)
        login, terminator, padding = padded_login.partition(b"\0")
        if (not terminator or any(padding)
                or not re.fullmatch(rb"[A-Za-z0-9_-]{1,19}", login)
                or login == b"root" or not uid or not gid or not any(public)):
            raise ValueError("invalid authorization row")
        print(f"{login.decode()} uid={uid} gid={gid} {fingerprint(ED25519 + public)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("slot", type=Path)
    parser.add_argument("--list", action="store_true", help="display public fingerprints from a slot")
    parser.add_argument("--allow", action="append", default=[], nargs=4,
                        metavar=("LOGIN", "UID", "GID", "PUBLIC_KEY"))
    opts = parser.parse_args()
    if opts.list:
        if opts.allow:
            parser.error("--list and --allow cannot be combined")
        display(opts.slot.read_bytes())
        return
    data = encode((login, int(uid), int(gid), Path(public))
                  for login, uid, gid, public in opts.allow)
    with opts.slot.open("xb") as output:
        output.write(data)


if __name__ == "__main__":
    main()
