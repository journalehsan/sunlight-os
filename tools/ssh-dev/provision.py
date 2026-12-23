#!/usr/bin/env python3
"""Provision the development-only SSH desktop state.

Creates a host-side development client key pair (the private key never enters
the guest image), a dedicated raw FAT32 `SUNSTATE` volume mounted at `/state`
with a stable development host key and the read-only `SSHAUTH.BIN`
authorization slot for the existing non-root development account (`user`,
uid/gid 1000), and a dedicated local SSH config + known_hosts file.

This is development tooling only. It never touches a production image or an
existing developer VM snapshot.
"""
import argparse
import base64
import hashlib
import os
from pathlib import Path
import subprocess
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import (
    Encoding,
    NoEncryption,
    PrivateFormat,
    PublicFormat,
)

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/ssh-russh"))
from authorized_keys import ED25519, encode, key  # noqa: E402

# Must match tools/ssh-russh/src/bin/ssh-dev-worker.rs DEV_BINDING.
DEV_BINDING = "f98da4cf23a40214c7cabd8f3a5701e5d880111634b4940cb7ad287275ee8989"
HOST_MAGIC = b"SSH2A001"


def run(*args, **kwargs):
    subprocess.run(args, check=True, **kwargs)


def ensure_client_key(private: Path) -> Path:
    public = private.with_suffix(".pub")
    if not private.exists():
        private.parent.mkdir(parents=True, exist_ok=True)
        run("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "sunlight-ssh-dev",
            "-f", str(private))
        os.chmod(private, 0o600)
    if not public.exists():
        with public.open("wb") as stream:
            run("ssh-keygen", "-y", "-f", str(private), stdout=stream)
    return public


def ensure_state(state: Path) -> None:
    if not state.exists():
        state.parent.mkdir(parents=True, exist_ok=True)
        run("mkfs.fat", "-F", "32", "-n", "SUNSTATE", "-C", str(state), "65536",
            stdout=subprocess.DEVNULL)
        # Keep the data volume out of the BIOS boot order.
        with state.open("r+b") as image:
            image.seek(510)
            image.write(b"\x00\x00")


def mcopy(state: Path, data: bytes, target: str) -> None:
    subprocess.run(["mcopy", "-o", "-i", str(state), "-", f"::{target}"],
                   input=data, check=True)


def mcopy_out(state: Path, name: str) -> bytes:
    return subprocess.run(["mcopy", "-i", str(state), f"::{name}", "-"],
                          check=True, capture_output=True).stdout


def host_slot(seed: bytes, public: bytes) -> bytes:
    slot = bytearray(512)
    slot[0:8] = HOST_MAGIC
    slot[8:72] = DEV_BINDING.encode()
    slot[72:104] = seed
    slot[104:136] = public
    return bytes(slot)


def host_fingerprint(public: bytes) -> str:
    blob = ED25519 + public
    digest = base64.b64encode(hashlib.sha256(blob).digest()).decode().rstrip("=")
    return "SHA256:" + digest


def ensure_host_key(state: Path) -> bytes:
    """Return the 32-byte host public key, generating and persisting one once."""
    listing = subprocess.run(["mdir", "-b", "-i", str(state), "::/"], check=True, capture_output=True, text=True)
    if "::/SSHKEY.BIN" in listing.stdout.upper().splitlines():
        slot = mcopy_out(state, "SSHKEY.BIN")
        if len(slot) != 512:
            raise SystemExit("Invalid development SSH host slot; refusing to replace it")
        seed = slot[72:104]
        public = Ed25519PrivateKey.from_private_bytes(seed).public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
        if slot != host_slot(seed, public):
            raise SystemExit("Development host identity mismatch; refusing to replace it")
        return public
    if listing.stdout.strip():
        raise SystemExit("Missing development host identity on populated state volume")
    private = Ed25519PrivateKey.generate()
    seed = private.private_bytes(Encoding.Raw, PrivateFormat.Raw, NoEncryption())
    public = private.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
    mcopy(state, host_slot(seed, public), "SSHKEY.BIN")
    return public


def write_client_files(directory: Path, config: Path, port: int, public: bytes) -> None:
    host_blob = base64.b64encode(ED25519 + public).decode()
    address = "127.0.0.1" if port == 22 else f"[127.0.0.1]:{port}"
    (directory / "known_hosts").write_text(f"{address} ssh-ed25519 {host_blob}\n")
    config.write_text(
        "Host sunlight-dev\n"
        "    HostName 127.0.0.1\n"
        f"    Port {port}\n"
        "    User user\n"
        f'    IdentityFile "{directory / "id_ed25519"}"\n'
        f'    UserKnownHostsFile "{directory / "known_hosts"}"\n'
        "    GlobalKnownHostsFile none\n"
        "    UpdateHostKeys no\n"
        "    IdentitiesOnly yes\n"
        "    StrictHostKeyChecking yes\n"
        "    PreferredAuthentications publickey\n"
        "    PubkeyAuthentication yes\n"
        "    PasswordAuthentication no\n"
        "    ClearAllForwardings yes\n"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dir", type=Path, default=ROOT / "target/ssh-dev")
    parser.add_argument("--user", default="user")
    parser.add_argument("--uid", type=int, default=1000)
    parser.add_argument("--gid", type=int, default=1000)
    parser.add_argument("--port", type=int, default=2020)
    parser.add_argument("--ssh-config", type=Path, default=None)
    parser.add_argument("--quiet", action="store_true")
    opts = parser.parse_args()
    config = opts.ssh_config if opts.ssh_config is not None else opts.dir / "ssh_config"
    if config.resolve() == (Path.home() / ".ssh/config").resolve() or (
        config.exists() and not config.read_bytes().startswith(b"Host sunlight-dev\n")
    ):
        parser.error("choose a dedicated SSH config file; refusing to overwrite existing configuration")

    os.umask(0o077)
    opts.dir.mkdir(parents=True, exist_ok=True)
    os.chmod(opts.dir, 0o700)
    private = opts.dir / "id_ed25519"
    public = ensure_client_key(private)
    state = opts.dir / "state.raw"
    ensure_state(state)

    host_public = ensure_host_key(state)
    slot = encode([(opts.user, opts.uid, opts.gid, public)])
    mcopy(state, slot, "SSHAUTH.BIN")
    config.parent.mkdir(parents=True, exist_ok=True)
    write_client_files(opts.dir, config, opts.port, host_public)

    _, client_fingerprint = key(public)
    host_fingerprint_value = host_fingerprint(host_public)
    if not opts.quiet:
        print(f"dev_private_key={private}")
        print(f"dev_public_key={public}")
        print(f"dev_client_fingerprint={client_fingerprint}")
        print(f"dev_host_fingerprint={host_fingerprint_value}")
        print(f"dev_state_disk={state}")
        print(f"dev_ssh_config={config}")
        print(f"dev_known_hosts={opts.dir / 'known_hosts'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
