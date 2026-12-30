"""Stage an artifacts-only Alpha build for an isolated, networkless MINIX guest."""
import json
import os
from pathlib import Path
import sys
import tomllib

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import vm_install as vm


def main():
    repo = vm.TARGET.parent
    guest = Path(os.environ["SUNLIGHT_VM_DIR"])
    if (not guest.is_absolute() or guest.resolve() == repo.resolve()
            or guest.resolve().is_relative_to((repo / "vm").resolve())
            or guest.resolve().is_relative_to(vm.TARGET.resolve())):
        raise ValueError("select a separate qualification guest")
    if (guest / "dev").is_symlink():
        raise ValueError("unexpected guest symlink")
    # Resolve caller-relative staging paths before switching to the installed VM.
    source = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else vm.TARGET / "minix03a/staging"
    os.chdir(guest / "dev")
    installed = json.loads(Path("installation.json").read_text())
    config = json.loads(Path("vm.json").read_text())
    if (config["network"] != "none" or installed["installation_uuid"]
            != os.environ["SUNLIGHT_MINIX_INSTALLATION"]):
        raise ValueError("wrong installation")
    hashes = {}
    for name, path in vm.STAGED.items():
        # Prior qualification staging paths may be symlinks to historical evidence.
        data = source.with_suffix(path.suffix).read_bytes()
        vm.publish(path, data)
        hashes[name] = vm.digest(path)
    version = tomllib.loads((repo / "kernel/Cargo.toml").read_text())["package"]["version"]
    record = vm.identity(version, os.environ["SUNLIGHT_MINIX_REVISION"], True, hashes,
                         profile="alpha-minix")
    vm.publish(vm.BUILD, json.dumps(record, indent=2).encode())
    print(json.dumps(vm.staged(), indent=2))


if __name__ == "__main__":
    main()
