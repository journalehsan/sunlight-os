# SUNLIGHT-INST-1 — installed Alpha development VM

**System servicing relationship:** This host-built installation establishes a
bootable immutable payload and manifest readback, not a production guest
installer or signed update lifecycle. The future installer, feature manager,
image generation upgrades and patch transactions follow the
[system servicing policy](sunlight-system-servicing.md) and
[roadmap](sunlight-system-update-roadmap.md). Preserve Home, State, identities
and independent SunApps under their own storage owners when that lifecycle is
implemented.

**Disk boot PASS; overall PARTIAL.** A host tool installs the immutable
Alpha payload. Firmware reads the same managed disk on each boot. The
runtime namespace, account state, root and home have no new persistence.
This is neither a guest installer nor a SunFS implementation. See
[measurements and boot evidence](sunlight-inst-1-results.json).

## Reproduce

For persistent hardware configuration, freshness checks and shutdown
behavior on newer images, see [INST-1A](sunlight-inst-1a.md).

Use an unprivileged Linux checkout, Python 3.11+, the ordinary Alpha
build prerequisites, util-linux sfdisk, dosfstools, mtools, xorriso,
QEMU x86_64 with qemu-img and OVMF code/variables. Build profiles serially.

```sh
./tools/build.sh --release
tools/vm.sh create workstation --size 16G --profile alpha
tools/vm.sh install workstation
tools/vm.sh start workstation --memory 1G --cpu 1 --firmware uefi
tools/vm.sh status workstation
tools/vm.sh info workstation
```

Wait for the kernel before requesting live info. Select the VGA console
for login and the VirtIO console for the desktop. Use the normal Alpha
login, then Super+R and terminal, /bin/sunlight-files or wiseowl. Close
applications with Alt+F4. Run shutdown in Terminal or select Shutdown
on the login screen. Verify stopped before changing the disk.

```sh
tools/vm.sh snapshot workstation
tools/vm.sh start workstation --memory 4096 --cpu 4 --gpu virtio --network none
tools/vm.sh stop workstation
tools/vm.sh restart workstation --memory 1024 --cpu 1 --firmware bios
```

Stop and running restart send QMP system_powerdown and wait 15 seconds
for the lifetime lock to clear. Alpha did not respond to the emulated
button in the login test. On timeout the command fails, leaves the guest
running and never starts a duplicate. Use guest shutdown before restarting.
Stopped restart starts immediately. Use --headless for automation, with
the private qmp.sock for input. Other options: --gpu std, --network user
(no forwarding), --accel kvm or tcg. Successful starts save hardware
options; headless is per launch. CPU counts are vCPUs. Size is whole GiB
at creation. For the separate embedded profile build
`SUNLIGHT_PROFILE=compatibility ./tools/build.sh --release target/previous`
and select --profile compatibility at installation (not qualified here).

```sh
tools/vm.sh restore workstation --yes
tools/vm.sh snapshot workstation --yes
tools/vm.sh reinstall workstation --yes
```

These are separate offline examples. Restore replaces disk state and
firmware variables; snapshot replacement discards the single previous
internal snapshot. Reinstall replaces the entire image, snapshot, UUID
and firmware state. It is **not** an upgrade. No disk copies accumulate.
A VM lives in target/vms/NAME; cleaning target deletes it. Serial and
QEMU logs rotate by replacement. Keep evidence separately.

## Installation and safety

Phase 6 host copying and the unregistered guest success simulation are
retired. The historical wizard and original script remain in Git history.
The new CLI takes names only. It rejects root, symlinked target or VM
directories, foreign/public VM directories, links, special files and
non-standalone images. Use a trusted checkout and private workspace;
these controls do not defend against concurrent malicious same-UID edits.
A control flock serializes commands. QEMU inherits a second flock via
-add-fd for its lifetime. Status and stop verify QMP UUID; no PID signals.
Do not run external writers. A leftover staging directory blocks admission
after interruption: inspect it offline, never silently retry.

The release packager removes its temporary module tree. Instead of using
a possibly stale iso_root, extract only the named payload files from the
finished ISO. Compare with the release ELF, SUNRES01, project configuration
and local Limine binaries. The ISO SHA-256 identifies the exact build.
The host and ESP installation.json record schema, layout, UTC time, disk
UUID, profile, hashes and loader version. These are integrity evidence,
not signatures or an authorization input.

| 512-byte sectors | Purpose |
| --- | --- |
| 0–2047 | Protective MBR, GPT and alignment |
| 2048–4095 | BIOS boot GUID, dedicated 1 MiB Limine stage 2 |
| 4096–1052671 | 512 MiB FAT32 ESP, 4 KiB clusters |
| Remaining usable LBAs | Unallocated; trailing backup GPT reserved |

Bundled Limine v8 USAGE.md permits a numbered GPT partition of at least
32 KiB. Run bios-install on a fresh sparse regular raw staging file with
partition number 1. The ESP holds EFI/BOOT/BOOTX64.EFI, boot/limine/
configuration and BIOS system file, kernel and module. Formatting specifies
both offset and length (mkfs may report that the enclosing file is larger).
Check GPT, read every copied file back, convert to sparse QCOW2, check and
compare to raw before publishing. No mounting, loop devices or physical
disk arguments. The manifest is published last. The temporary raw image
is removed on normal completion or handled errors.

Q35 SATA boots this disk. A read-only VirtIO block trial triggered the
existing protected FAT admission path in init and stopped service startup.
The ESP is not a protected runtime storage fixture. SATA avoids presenting
it as that device; no storage checks were changed. Revisit explicit device
roles before extending guest AHCI or VirtIO discovery. An early diagnostic
also found the Rust Limine binding's partition fields differ from the
bundled header. Use the shared media field and a validated installation
argument, not those misaligned UUID fields. Live info compares running
argv, QMP images and the serial marker against the host manifest.

## Qualification

For each cold boot collect /proc/PID/cmdline, query-block, query-kvm,
serial.log and the VirtIO scene head 0. Require the same installation
UUID, Login success, Vortex readiness, a visible Terminal and guest S5
followed by process exit. Use the CPU/RAM sequence in the JSON. For the
matched comparison use SeaBIOS, Q35, host CPU, 1 vCPU, 1024 MiB, no NIC,
VirtIO RNG and GPU, xHCI mouse, headless. Replace the SATA disk with
-cdrom target/sunlightos.iso and boot order d for the live control.
The OVMF ISO attempt stalled at the firmware logo; OVMF disk boots passed.

Timings run from host launch to session readiness plus display metrics,
then Vortex session component ready after automated normal login. Disk
timings include manager startup. Four seconds after wallpaper readiness,
pause briefly and read TOTAL_FRAMES and FREE_FRAMES via QMP memsave at
the matching sunlightos.sym PMM symbols. Managed use excludes reserved
memory such as the module. Idle CPU is QEMU user + system ticks divided
by elapsed time over three seconds, 100% per host core. Disk allocation
is st_blocks × 512. The SeaBIOS disk/ISO pair took 4.463/4.993 s to desktop,
both used 60,239 managed frames and sampled 23.00/23.66% CPU. Single
observations under varying host load do not establish a speedup.
Local captures are under target/inst-evidence. The initial harness waited
for an optional Welcome window absent from this catalog; the five runs
accept the explicit absence marker. Wise Owl opened but a reply was not
verified: focused text entry worked, but hello remained in the composer
after Enter. Identity storage also reported unavailable. The separate
debug ISO gate (./tools/test.sh, Phase 3.0) exited 1 with missing serial
markers including native StatPath and namespace readiness. See
target/inst-regression.log. Cause is unresolved; the matched release ISO
was restored and its hash verified. Next gates:
guest power-button handling, OVMF optical diagnosis, embedded profile,
and explicit protected storage roles.

## Future upgrades (design only)

Detect installations by GPT type, disk/partition identities and compatible
manifest versions, validating payload hashes and refusing ambiguity. Separate
user volume identities and account metadata from replaceable system files.
Never repartition or format user volumes during updates. Require authenticated
exclusive storage authority and durable flush/readback before enabling writes.
Stage a versioned payload, verify it, then publish a generation record and
boot selection last. Retain the last verified payload and a recovery entry.
After interruption, validate both records, ignore incomplete generations,
and require explicit recovery on uncertain writes. Confirm health only after
namespace activation and successful session startup; roll back selection on
failure without reversing user data blindly. Version data migrations separately.
Choose the storage layout only after capacity and recovery tests; no A/B
partition commitment or writable filesystem ABI is introduced here.
