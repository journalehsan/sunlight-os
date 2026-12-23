"""Relay guest serial output and announce SSH only after listener startup."""
import os
import shlex
import sys

port, fingerprint, config = sys.argv[1:]
marker = b"[SSH2D-DEV] listening"
tail = b""
while data := os.read(0, 65536):
    sys.stdout.buffer.write(data)
    if marker in tail + data:
        print(f"\nDevelopment SSH: user@127.0.0.1:{port} (public key only)")
        print(f"Host key: {fingerprint}")
        print(f"Connect: ssh -F {shlex.quote(config)} sunlight-dev\n")
    tail = (tail + data)[1 - len(marker):]
