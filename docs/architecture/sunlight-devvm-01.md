# SUNLIGHT-DEVVM-01 — PARTIAL · 2026-12-24

See [DEVVM-VMWARE-01](DEVVM-VMWARE-01.md) for the independent Workstation runner and its qualification limits.

**Servicing boundary:** This is a developer host workflow, not the production
System Updater. Its stopped-VM QCOW2 snapshot protects one prior boot payload
but excludes SUNSTATE and firmware; it supplies no signed release admission,
production boot health selector or general transactional patching. See the
[system servicing policy](sunlight-system-servicing.md) and
[roadmap](sunlight-system-update-roadmap.md).

The existing VM is stopped on verified Alpha SSH generation 2. [Results](sunlight-devvm-01-results.json)
include SHA-256, identities, timings, allocation categories and both top twenties.

```sh
./tools/vm/dev.sh build
./tools/vm/dev.sh stop
./tools/vm/dev.sh deploy
./tools/vm/dev.sh start --headless
./tools/vm/dev.sh version
./tools/vm/dev.sh verify
./tools/vm/dev.sh info
./tools/vm/dev.sh ssh
./tools/vm/dev.sh stop
./tools/vm/dev.sh recover
./tools/vm/dev.sh update --headless
```

Use update for daily work. Recover is a separate rollback, only while stopped.
Verify requires host pexpect, pinned OpenSSH config and a sized PTY; it checks
QMP UUID/devices, guest media and installation, live Limine ELF and module
digests from serial, UAC 1000:1000, Session Manager launch, prompt, pwd and
retirement. Desktop login is separate. Version reports the last staged
build, installed receipt and live measurements; stopped means running=null.
Run build after edits. The input cache covers Git-visible inputs except
documentation/evidence exclusions, the local hello ELF, rustc and selected
environment; remove vm/staging.inputs after changing external tools or ignored
inputs. No timestamp bump. The pre-existing ISO is stale and unused.

**Layout.** Same standalone 16 GiB disk, GPT BIOS area 2048+2048 sectors,
FAT32 ESP 4096+1048576 (324562944 bytes initially free). OVMF → Limine
→ kernel with embedded services/apps plus SUNRES01, no separate initrd.
Manager leases and QEMU image locking protect stopped updates. Check GPT,
FAT, installed hashes, staging and space; modify temporary ESP with mtools,
verify before snapshot and after qemu-io writes. Pending flag blocks launch
until recovery. One internal dev-previous snapshot, no firmware or SUNSTATE
rollback. Generation numbers can repeat after rollback: compare hashes.
No physical disks, reinstallation, new ISO or new Python files.
Crash injection and component deployment remain unqualified; most app
changes still replace the kernel. Keep legacy snapshot operations separate.

**Compilation.** Archived outputs initially exposed stale IPC E0599; touching
ipc/src/lib.rs refreshed Cargo without cleaning. Native storage's exhaustive
Errno match lacked ReadOnly and NotEmpty (E0004); map to 30 and 39.
The following focused release build and 16 host tests passed. Recorder
rustfmt passed; kernel file checks show unrelated existing formatting drift.

```sh
RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C no-redzone" cargo build --package sunlight-voice-recorder --release
cargo test -p sunlight-voice-recorder --lib --target x86_64-unknown-linux-gnu
rustfmt --check --edition 2021 sunlight-voice-recorder/src/storage.rs
SUNLIGHT_ARTIFACTS_ONLY=1 SUNLIGHT_SSH_DEV_ISO="$PWD/vm/staging.iso" SUNLIGHT_SSH_DEV_DIR="$PWD/vm/ssh" bash tools/runs.sh --ssh --build-only --no-version-update
SUNLIGHT_ARTIFACTS_ONLY=1 bash tools/alpha-release.sh
qemu-img check vm/dev/disk.qcow2
du -ax -B1 .
df -B1 .
```

**A–E.** Baseline 0.3.11111-alpha.3 (98a5db948 lineage); DEVVM-00 removed
its marker. Used sunlight-kvctl get/put devvm01e44c (value alive), recovered
on first and final deployments. Same SSH key, user, working directory, machine
and installation. Home/root remain volatile; no claim of durable home files.
Generation 1 Terminal pwd returned /root, Recorder visible and ready, both
detached and reaped via Alt+F4. First Run input lost initial t; corrected.
Native captures vm/logs/{terminal,foreground}.ppm; no recording claim.
Busy rejection, empty JSON and invalid ELF rejected; stopped disk hash unchanged
across both malformed inputs. Identical redeploy did not grow disk. Changed
profile reporting and refreshed embedded apps produced a distinct generation.
Recovery restored generation 1 hashes and disk boot; SSH accept timed out on
that boot. Final SSH worker change was deployed from the recovered generation.

**F.** Same KVM q35, 4 CPUs, 2048 MiB, OVMF and VirtIO 1280×720.
DEVVM-00 failures were guest Tokio readiness timeouts after authentication
and shell creation, including one failed rebind. Reproduced status 129 during
DNS activity after pwd; correlation does not prove DNS causality. Separate
accept timeout exited the listener despite DHCP and host forwarding. Worker
now continues on transient accept errors; the deeper readiness panic remains.
Early TTY login also preceded sessiond registration. See vm/logs/ssh-failure.log,
recovery-timeout.log and cold-1..7.log. Five consecutive passes (3–7)
gated on Session Manager and listener, verified SSH before graphical login,
then F2, wallpaper and ACPI S5. Host observations from start invocation:
listener 5.29–5.43 s vs 4.5, shell about 5.84–5.98 s, desktop 6.85–7.00 s
vs 5.1 (includes serialized SSH), shutdown 0.46–0.57 s. Post-desktop SSH
reliability remains PARTIAL. Changed update preceded the no-change cache.

**Storage.** Initial du counts allocated blocks once per inode; directory
rankings overlap. Categories use first-match paths (media/logs before
historical trees, then incremental, SDK, vendor, app binaries, cross and
other Cargo); source includes residual files. Btrfs shared extents are not
exclusive. Removed 47 untracked single-link iso_root kernel copies after
cmp against adjacent retained kernel and checking replay ISO presence
(vm/run/redundant.json). du fell 12,709,093,376 bytes; df available rose
only 2,138,112 bytes immediately after sync. Exclusive gain unknown.
Kept archives, fixtures, caches, replay ISOs, logs and snapshots.

DEVVM-01 line deltas (+/−): AGENTS.md 11/0, kernel/{Cargo.toml 1/1,
build.rs 4/1, src/main.rs 9/0, src/boot_resources.rs 5/0},
sunlight-voice-recorder/src/storage.rs 2/0, tools/{alpha-release.sh 5/0,
runs.sh 8/5, ssh-russh/src/bin/ssh_auth/mod.rs 10/0, vm.py 137/1,
vm_install.py 138/0, vm/dev.sh 8/2}. Reports: Markdown 101 lines, JSON 300 lines.
