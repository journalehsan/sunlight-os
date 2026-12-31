"""Stage an artifacts-only Alpha build for an isolated, networkless MINIX guest."""
import argparse
import json
import os
from pathlib import Path
import sys
import subprocess
import tempfile
import tomllib

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import vm_install as vm


def clean_revision(repo):
    revision = vm.run("git", "rev-parse", "HEAD", cwd=repo).decode().strip()
    if vm.run("git", "status", "--porcelain", "--untracked-files=all", cwd=repo):
        raise ValueError("clean build requires a clean working tree")
    return revision


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("source", nargs="?", type=Path)
    mode.add_argument("--clean-build", action="store_true",
                      help="build fresh artifacts from a checked clean revision")
    args = parser.parse_args()
    repo = vm.TARGET.parent
    guest = Path(os.environ["SUNLIGHT_VM_DIR"])
    if (not guest.is_absolute() or guest.resolve() == repo.resolve()
            or guest.resolve().is_relative_to((repo / "vm").resolve())
            or guest.resolve().is_relative_to(vm.TARGET.resolve())):
        raise ValueError("select a separate qualification guest")
    if (guest / "dev").is_symlink():
        raise ValueError("unexpected guest symlink")
    # Resolve caller-relative staging paths before switching to the installed VM.
    source = args.source.resolve() if args.source else vm.TARGET / "minix03a/staging"
    os.chdir(guest / "dev")
    installed = json.loads(Path("installation.json").read_text())
    config = json.loads(Path("vm.json").read_text())
    if (config["network"] != "none" or installed["installation_uuid"]
            != os.environ["SUNLIGHT_MINIX_INSTALLATION"]):
        raise ValueError("wrong installation")
    if args.clean_build:
        revision = clean_revision(repo)
        print("Building clean revision", revision, flush=True)
        with tempfile.TemporaryDirectory(dir=vm.TARGET) as work:
            source = Path(work) / "staging"
            subprocess.run(["bash", "tools/alpha-release.sh", source], cwd=repo,
                           env=dict(os.environ, SUNLIGHT_ARTIFACTS_ONLY="1",
                                    SUNLIGHT_PROFILE="alpha", CARGO_NET_OFFLINE="true"),
                           check=True)
            if clean_revision(repo) != revision:
                raise ValueError("source revision changed while building")
            stage(repo, source, revision, dirty=False)
    else:
        stage(repo, source, os.environ["SUNLIGHT_MINIX_REVISION"], dirty=True)


def stage(repo, source, revision, *, dirty):
    hashes = {}
    for name, path in vm.STAGED.items():
        # Prior qualification staging paths may be symlinks to historical evidence.
        data = source.with_suffix(path.suffix).read_bytes()
        vm.publish(path, data)
        hashes[name] = vm.digest(path)
    version = tomllib.loads((repo / "kernel/Cargo.toml").read_text())["package"]["version"]
    record = vm.identity(version, revision, dirty, hashes,
                         profile="alpha-minix")
    vm.publish(vm.BUILD, json.dumps(record, indent=2).encode())
    print(json.dumps(vm.staged(), indent=2))


if __name__ == "__main__":
    main()
