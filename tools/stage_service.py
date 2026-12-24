"""Validate Cargo's resolved binary features and stage exactly the measured bytes."""
import hashlib
import json
from pathlib import Path
import sys


def stage(source, directory, expected):
    data = source.read_bytes() if expected == "worker" else None
    provenance = {"source": str(source), "expected": expected}
    if expected == "worker":
        if source.name != "ssh-dev-worker" or b"[SSH2D-DEV] listening" not in data:
            raise SystemExit("missing development listener in staged worker")
        actual = "worker"
    else:
        messages = [json.loads(line) for line in sys.stdin]
        artifacts = [msg for msg in messages if msg["reason"] == "compiler-artifact"
                     and msg["executable"] == str(source) and msg["target"]["name"] == source.name]
        if len(artifacts) != 1 or not messages[-1].get("success"):
            raise SystemExit(f"missing successful Cargo artifact for {source}")
        artifact = artifacts[0]
        features = artifact["features"]
        selected = sorted(name for name in features if name.startswith("ssh-")
                          or name in ("remote-fixture", "socket-inventory"))
        actual = ",".join(selected) or "ordinary"
        if actual != expected:
            raise SystemExit(f"{source}: expected {expected}, got {actual}")
        provenance.update(features=features, package=artifact["package_id"],
                          profile=artifact["profile"], fresh=artifact["fresh"])
        data = source.read_bytes()
    if data[:5] != b"\x7fELF\x02" or not 0x400000 <= int.from_bytes(data[24:32], "little") < 2**47:
        raise SystemExit(f"invalid userspace ELF: {source}")
    markers = {
        "pty_server": b"[PTY-INV] capacity=",
        "net_server": b"[TCP-INV] capacity=",
        "sunlight-sessiond": b"[SSH2D] retired pid=",
        "sunlightd": b"ExecStart=/sbin/ssh-dev-worker",
        "uac_service": b"[SSH2B-UAC] authorization store unavailable",
    }
    marker = markers.get(source.name)
    if marker and (marker in data) != (expected != "ordinary"):
        raise SystemExit(f"{source}: ELF marker disagrees with {expected}")
    directory.mkdir(parents=True, exist_ok=True)
    destination = directory / source.name
    destination.write_bytes(data)
    provenance.update(actual=actual, sha256=hashlib.sha256(data).hexdigest())
    destination.with_suffix(".profile.json").write_text(json.dumps(provenance, indent=2) + "\n")


if __name__ == "__main__":
    stage(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
