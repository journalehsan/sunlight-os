"""Offline owner for a dedicated development SSH state volume."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import re
import stat
import tempfile
import uuid

from identity_vm import boot, provision


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def sync(directory):
    descriptor = os.open(directory, os.O_DIRECTORY)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


def manage(build, manifest, instance, directory, action, previous):
    require(action in ("initialize", "verify", "recover"), "invalid operation")
    require(not previous or action == "recover", "unexpected previous fingerprint")
    if action == "recover":
        require(previous == "UNCOMMITTED" or re.fullmatch(r"SHA256:[A-Za-z0-9+/]{43}", previous or ""),
                "previous fingerprint required")
    installation = uuid.UUID(json.loads(manifest.read_text())["installation_uuid"])
    binding = installation.hex + instance.hex
    require(installation.int and instance.int, "invalid binding")
    if action == "initialize":
        directory.mkdir(mode=0o700)
        sync(directory.parent)
    info = directory.lstat()
    require(stat.S_ISDIR(info.st_mode) and info.st_uid == os.geteuid()
            and not info.st_mode & 0o077, "private operator directory required")
    with (directory / "audit.jsonl").open("a") as audit:
        fcntl.flock(audit, fcntl.LOCK_EX | fcntl.LOCK_NB)
        def record(event, **fields):
            audit.write(json.dumps(dict(event=event, binding=binding, **fields)) + "\n")
            audit.flush()
            os.fsync(audit.fileno())
            sync(directory)

        current = directory / "current.json"
        old = json.loads(current.read_text()) if current.exists() else None
        if old:
            require(old["binding"] == binding, "installation or VM changed")
        if action == "verify":
            require(old, "no committed identity")
            pin = old["pin"]
            generation = uuid.UUID(old["generation"]).hex
        else:
            if action == "recover":
                require(previous == (old["pin"] if old else "UNCOMMITTED"),
                        "confirm previous fingerprint or UNCOMMITTED")
            else:
                require(not old, "already initialized")
            pin = "initialize"
            generation = uuid.uuid4().hex
        disk = directory / (generation + ".raw")
        record(action, generation=generation, previous=previous)
        if action != "verify":
            provision(disk)
        info = disk.lstat()
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1
                and info.st_uid == os.geteuid() and not info.st_mode & 0o077,
                "private regular state disk required")
        with tempfile.TemporaryDirectory(prefix="ssh-owner-") as temp:
            results = boot(build, Path(temp) / "guest", disk, binding, pin)
        require(len(results) == 3 and results[0] == "denied", "access control")
        if action == "verify":
            require(results[1:] == ["verified " + pin] * 2, "continuity failure")
        else:
            pin = results[1].removeprefix("verified ")
            require(results[2] == "refused Occupied" and re.fullmatch(r"SHA256:[A-Za-z0-9+/]{43}", pin)
                    and pin != previous, "publication failure")
            with disk.open("rb") as volume:
                os.fsync(volume.fileno())
            pending = directory / (generation + ".json")
            with pending.open("x") as output:
                json.dump(dict(binding=binding, generation=generation, pin=pin), output)
                output.flush()
                os.fsync(output.fileno())
            sync(directory)
            pending.replace(current)
            sync(directory)
        record("complete", generation=generation, pin=pin)


if __name__ == "__main__":
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["initialize", "verify", "recover"])
    parser.add_argument("build", type=Path)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("instance", type=uuid.UUID)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--previous")
    manage(**vars(parser.parse_args()))
