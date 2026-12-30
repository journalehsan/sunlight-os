# DEVVM-VMWARE-01 · Workstation development

See [qualification results](DEVVM-VMWARE-01-results.json) and
[native evidence](devvm-vmware-01-evidence/). Run from the repository root as the
desktop user. The managed backend is in `tools/vmware.py`, dispatched from the
shared `tools/runs.sh`. Plain `--vmware` and `--vmware-vm PATH` retain the
existing external VMX shortcut and UTC check. They bypass managed lifecycle
checks. QEMU still accepts `--disk PATH`.

## Quick start

```sh
./tools/run.sh --vmware --live --help
./tools/run.sh --vmware --live --build
# Use Shutdown from the guest. Live is a separate diskless VM.
./tools/run.sh --vmware --status --name sunlight-vmware-live
./tools/run.sh --vmware --create --name sunlight-vmware-dev
./tools/run.sh --vmware --install
# Shut down the ISO session and close its Workstation tab.
./tools/run.sh --vmware --status
./tools/run.sh --vmware --finalize
./tools/run.sh --vmware --disk
./tools/run.sh --vmware --verify
./tools/run.sh --vmware --stop
./tools/run.sh --vmware --disk --headless
./tools/run.sh --vmware --restart --headless
./tools/run.sh --vmware --list
```

Omit `--build` to reuse `target/sunlightos.iso`. Both Live and install preview
accept `--build` for the existing Alpha hybrid BIOS/UEFI release pipeline.
Use a consistent SUNLIGHT_PROFILE (default alpha). Live alone accepts
`--iso "/absolute path/to/release.iso"`. No separately qualified Server
installer was found in the release runner. This workflow targets Alpha Desktop.
Keep the matching ELF, resources and Limine files through finalization.

The retired Phase 6 installer points to the host DevVM installer. The ISO
boots SunlightOS with the blank VMDK attached for inspection. There is no
guest installer wizard. **Only --finalize writes the installation.** While
stopped it rechecks the ISO digest, extracts and verifies the release via
`vm_install.payload`, builds the existing GPT, BIOS partition and FAT32 ESP
with Limine, and reads back the files. A zero comparison guards the existing
VMDK. qemu-img writes the fresh raw image into that same VMDK with
`convert -n --target-is-zero` and compares its virtual bytes. No QCOW2 is
opened. The VMX then loses its ISO attachment. Installation state advances
from created to pending on preview selection, completed on verified write
(generation 0), and verified on a running disk boot with the matching Limine
media and installation UUID in that launch's serial log. Recheck each boot.
A failed write leaves a nonblank disk protected from retry. Preserve it for
inspection. No reset, automatic reinstall, MINIX formatting or cleanup exists.

## Hardware and ownership

```sh
./tools/run.sh --vmware --create --name lab --cpu 4 --ram 2048 --size 8G \
    --firmware efi --nic vmxnet3 --resolution 1920x1080
./tools/run.sh --vmware --add-disk --disk-name minix-test --size 2G
./tools/run.sh --vmware --detach-disk --disk-name minix-test
./tools/run.sh --vmware --attach-disk --disk-name minix-test
./tools/run.sh --vmware --snapshot clean
./tools/run.sh --vmware --restore clean --confirm VM-UUID
./tools/run.sh --vmware --stop --name sunlight-vmware-live --force
```

Use `--name NAME` on each action except list. Live defaults to
sunlight-vmware-live. Other operations default to sunlight-vmware-dev.
Hardware choices apply at creation including first Live launch, with size
reserved for persistent disks. The example shows defaults. BIOS, e1000,
none (network off), and host 3D (`--3d`) are optional. e1000 has no
qualified guest path. Resolution bounds SVGA modes. The kernel probes
15ad:0405 for SVGA II 2D and retains Limine framebuffer fallback. There is
no guest SVGA3D support. VMXNET3 has prior [NAT evidence](../vmware/VMWARE_SERIAL_DEBUGGING.md).

Workstation SATA slot 0 carries the system disk, 1 the optional ISO and
2 onward independent test disks. Virtual Disk Manager uses its documented
lsilogic descriptor hint for other adapters and type 0 monolithic sparse.
SATA is for firmware loading. Kernel `init_boot_block` looks for VirtIO
block. No qualified native VMware AHCI, NVMe or SCSI backend was found.
Firmware access to the ESP does not establish a writable guest volume.
A storage driver requires separate authorization.

The private root defaults to ignored `vm/vmware`. Override with an absolute,
private, non-symlink SUNLIGHT_VMWARE_DIR. Each directory binds its canonical
VMX, inode, BIOS UUID, static MAC, VMDK UUIDs, inodes, capacities, slots and
snapshot paths in vm-identity.json. Keep it together and avoid manual moves.
Managed keys include virtual hardware version, CPU, memory, firmware, display,
UTC RTC, guest type, network, boot order, SATA media, serial and identity.
The runner preserves extra VMX lines and rejects conflicting managed values.
Close Workstation tabs before edits. Per-name locks serialize runner calls.
Workstation inventory, lock files and suspended state guard offline changes.
Do not race manual power operations with the runner. Private metadata assumes
a trusted local owner. Logs are per VM and serial paths are per launch.

Install qemu-img, xorriso, sfdisk, FAT utilities, mtools and the usual release
prerequisites. No privileged mounts are needed. vmrun uses the ws target with
gui or nogui. Start success only establishes running inventory. Soft stop can
fail without guest tools. Use Shutdown in the guest and verify it stopped.
Only a diskless Live VM accepts explicit forced stop. Restart waits for stop
and reuses the selected media. Snapshots require a stopped installed machine.
Shut down cleanly first. Restore discards subsequent changes to attached
disks and requires the full VM UUID from status. Disk inventory is frozen
after a snapshot. Detachment keeps files. No snapshot deletion is offered.

## SSH and follow-up checks

The QEMU SSH profile provisions a separate SUNSTATE volume, loopback forward
and pinned client files. Its deployment code patches QCOW2 offline. Never
reuse those files, addresses or keys here. Ordinary Alpha lacks that SSH
profile. Once a VMware development build can mount its own SUNSTATE, use
`tools/ssh-dev/provision.py` with a fresh private VM-local ssh directory and
port 22022, bind its independently generated known_hosts entry to
`[guest-IP]:22022`, and verify the host fingerprint out of band. Check
`networkctl status eth0` and the matching vmnet8 DHCP lease. Then use

```sh
SUNLIGHT_VMWARE_IP=172.16.215.130 ./tools/run.sh --vmware --ssh-check
```

Replace the example address with the actual lease. The check requires a
matching MAC and unexpired lease, installed boot evidence, strict pinned
OpenSSH authentication and a non-root PTY with /home/user. A successful
probe records the address for authenticated shutdown during this launch.
No network scan, guest Tools or automatic key adoption is used.

For persistence, first demonstrate an independent writable persistent mount.
Record the SHA-256 of a deterministic file there, shut down cleanly, boot
with --disk, check --verify, the unchanged VM and disk IDs and the file hash
on each of ten cold boots. Record benchmark payload hashes, guest generation
and workload settings alongside sunlight-bench results. Never infer filesystem
persistence from a firmware boot or RAM-backed file.

## Native run on 2026-12-30 · PARTIAL

Host discovery used vmware -v and --help, vmrun usage and -T ws list,
and vmware-vdiskmanager usage. Workstation 26.0.1 build 25688693,
vmrun 1.17.0.25688693 and Virtual Disk Manager build 25688693 were all
under /usr/bin. vmmon and vmnet were available on the host. No host
configuration change was needed. No tracked VMX template existed. The first
VMX lacked a PCIe slot for VMXNET3. Adding PCIe root ports resolved the
failure. The managed VMX retains the serial and UTC settings from the
existing VMware guide.

[Native media log](devvm-vmware-01-evidence/media.log) shows EFI CD boot
followed by two hard disk boots and both SATA VMDKs. The
[serial extracts](devvm-vmware-01-evidence/guest.log) cover Live, preview,
installed GUI and installed nogui in that order. Installation UUID
`fb4d00df-30fd-4604-8192-2bc32a76fc03` and media=0 matched across both
installed boots. The [identity record](devvm-vmware-01-evidence/identity.json)
contains generation 0 and exact build digests from the working tree.
The attached minix-test VMDK was left blank. Before installation, attachment,
detachment and reattachment preserved the system VMDK SHA-256
`7cf0cccdf0e1a0da435b76ac8968911630e83b8e1a764a026ae203246dfd6bbc`.
With diskless Live running, two stopped installed-disk hashes matched
`3dc9958bc0aff679ffdaacba7b96ea9ef826eaa3d5f0ded1097c5af071038c3d`.
No guest persistent file was tested. Both installed boots reported missing
VirtIO block. Applying the MINIX workload or adding a driver is out of scope.

Workstation screenshots show [Live](devvm-vmware-01-evidence/live.png),
[ISO preview](devvm-vmware-01-evidence/installer-preview.png),
[installed TTY login](devvm-vmware-01-evidence/installed-tty.png) and
[installed desktop](devvm-vmware-01-evidence/installed-desktop.png).
The headless guest was opened graphically after measuring login readiness.
vmrun captureScreen required guest authentication, so captures used only
the selected Workstation window. Network and disk evidence comes from logs.
The vmnet8 lease matched the installed MAC at 172.16.215.132. SSH preflight
stopped at missing private credentials. An IP lease alone proves no SSH
identity. vmrun soft stop timed out on Live. Both the ISO preview and first
installed session reached ACPI S5 via operator Shutdown. No hard stop was
used. Snapshot, restore, restart and SSH shutdown remain unqualified.

The headless launch timestamp was 20:22:09.051161 UTC. The first 100 ms
poll observing login input readiness was at
[20:22:19.103555 UTC](devvm-vmware-01-evidence/login-ready.log).
This single 10.052 s observation includes vmrun and firmware. The
[idle sample](devvm-vmware-01-evidence/idle.log) contains CLK_TCK, UTC
timestamps with PID, process name, user and system ticks, resident pages,
and finally page size. At login, 108 CPU ticks in 10.046 s consumed 10.75%
of one logical CPU. 170718 pages at 4096 bytes give 666.87 MiB resident
for vmware-vmx. These are host observations on an i7-1260P with another
Live VM open. No sunlight-bench guest scores or QEMU speed comparison are
available.

The [QEMU smoke run](devvm-vmware-01-evidence/qemu.log) used
`timeout 65 ./tools/run.sh --no-display --no-net --no-audio --no-disk --accel tcg`.
It reached login while Workstation Live was running. The bounded disposable
process exited by timeout. The VMware soft stop attempt did not stop QEMU.
A successful simultaneous stop and KVM coexistence remain unverified.
The protected QEMU DevVM was stopped at generation 63 before and after.
Tests passed with `python3 -B tools/tests/test_vmware.py` (10),
`python3 -B tools/tests/test_vm_install_recovery.py` (2),
`bash tools/tests/test_vm_display_policy.sh` and Bash syntax checks for
both runners. ShellCheck was unavailable.
