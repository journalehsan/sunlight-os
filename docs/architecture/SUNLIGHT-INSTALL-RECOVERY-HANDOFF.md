# SUNLIGHT-INSTALL-RECOVERY-01 continuation handoff

Updated 2026-12-29. **The requested disposable installation and catalog gates passed.**
See the [qualification report](SUNLIGHT-INSTALL-RECOVERY-01.md) and
[results JSON](SUNLIGHT-INSTALL-RECOVERY-01-results.json) for the boot
sequence, failed intermediate attempts, exact payload hashes and limits.

The existing disposable guest was advanced from generation 94 to 100 and
left stopped after a verified cold reboot. Reuse its private directory.
The protected installation shares its VM and installation UUIDs. Check the
directory, generation and payload before any operation.

```sh
export SUNLIGHT_VM_DIR=/tmp/sunlight-install-recovery-vm-20261228
./tools/vm/dev.sh status
./tools/vm/dev.sh version
```

Keep `dev/applications.raw` and `dev/applications.partuuid` with this guest.
The official repository Git package and the native RecoveryCheck fixture
remain installed there. The Git test repository is in
`/home/user/Documents/recovery96`. The local evidence directories under
the disposable root are temporary. The committed results preserve their
key observations. Protected generation 60 and its recovery images were
left untouched. Do not copy, reinstall or update the protected guest.
